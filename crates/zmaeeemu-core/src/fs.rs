//! Guest file services mapped onto the applet directory and a save root.
//!
//! The applet sends backslash paths that were relative to its own directory
//! on the handset. Resolution order: save overlay, the applet directory, the
//! `app_list` subdirectory, then a shallow case-insensitive search for the
//! basename. Writes only ever land in the save root.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenFile {
    /// Where the bytes came from.
    pub path: PathBuf,
    /// Where a modified file is written back (always under the save root, so
    /// the applet directory itself is never touched).
    pub save_path: PathBuf,
    pub data: Vec<u8>,
    pub pos: usize,
    refs: u32,
    pub dirty: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuestFs {
    pub app_dir: PathBuf,
    /// Platform root directory holding the shared `data/` and `lib/` trees.
    pub root_dir: PathBuf,
    pub save_dir: PathBuf,
    files: BTreeMap<u32, OpenFile>,
    pub opens: u64,
    pub reads: u64,
    pub writes: u64,
}

fn normalize(raw: &str) -> Option<String> {
    let mut s = raw.replace('\\', "/");
    while let Some(rest) = s.strip_prefix("./") {
        s = rest.to_string();
    }
    if s.contains(':') || s.contains('\0') || s.split('/').any(|part| part.trim_end() == "..") {
        return None;
    }
    let rel = s.trim_start_matches('/');
    (!rel.is_empty()).then(|| rel.to_owned())
}

fn find_in(dir: &Path, name: &str, depth: u8) -> Option<PathBuf> {
    if depth == 0 || name.is_empty() {
        return None;
    }
    let direct = dir.join(name);
    if direct.is_file() {
        return Some(direct);
    }
    let lower = name.to_ascii_lowercase();
    if let Ok(rd) = fs::read_dir(dir) {
        let mut dirs = Vec::new();
        for e in rd.flatten() {
            let p = e.path();
            let fname = e.file_name().to_string_lossy().to_string();
            if fname.eq_ignore_ascii_case(&lower) && p.is_file() {
                return Some(p);
            }
            if depth > 1 && p.is_dir() {
                dirs.push(p);
            }
        }
        for d in dirs {
            if let Some(p) = find_in(&d, name, depth - 1) {
                return Some(p);
            }
        }
    }
    None
}

impl GuestFs {
    pub fn new(app_dir: PathBuf, save_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&save_dir);
        // The applet lives in a directory next to the shared `data/` and
        // `lib/` trees; that parent is the platform root the handset exposes
        // as drive C:.
        let root_dir = app_dir
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| app_dir.clone());
        Self {
            app_dir,
            root_dir,
            save_dir,
            files: BTreeMap::new(),
            opens: 0,
            reads: 0,
            writes: 0,
        }
    }

    fn stem(&self) -> String {
        fs::read_dir(&self.app_dir)
            .ok()
            .and_then(|rd| {
                rd.flatten().find_map(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    n.strip_suffix(".app").map(|s| s.to_string())
                })
            })
            .unwrap_or_else(|| "app".to_string())
    }

    /// Resolves a guest path to a host path. Writes may only target the save
    /// root; reads may also fall back to the applet directory.
    pub fn resolve(&self, raw: &str, for_write: bool) -> Option<PathBuf> {
        let mut rel = normalize(raw)?;
        if rel.is_empty() || rel.ends_with('/') {
            return None;
        }
        if rel.starts_with('.') && !rel.starts_with("..") {
            rel = format!("{}{}", self.stem(), rel);
        }
        let mut save = self.save_dir.clone();
        for part in Path::new(&rel).components() {
            save.push(part);
            if save.symlink_metadata().is_ok_and(|m| m.is_symlink()) {
                return None;
            }
        }
        if for_write || save.is_file() {
            return Some(save);
        }
        // Exact roots first. The platform root is only joined directly: a
        // recursive search there would pick files out of unrelated applet
        // folders (every applet ships its own config.b / icon.zbmp).
        for base in [&self.app_dir, &self.root_dir, &self.root_dir.join("data")] {
            let direct = base.join(&rel);
            if direct.is_file() {
                return Some(direct);
            }
        }
        // Shallow searches within the applet directory and its resource
        // subdirectories, then app_list.
        for (base, depth) in [
            (self.app_dir.clone(), 3u8),
            (self.root_dir.join("data"), 3),
            (self.app_dir.join("app_list"), 2),
        ] {
            if let Some(p) = find_in(&base, &rel, depth) {
                return Some(p);
            }
            if let Some(name) = Path::new(&rel).file_name() {
                let name = name.to_string_lossy();
                if let Some(p) = find_in(&base, &name, depth) {
                    return Some(p);
                }
            }
        }
        // Last resort: applets build resource paths by concatenating a directory
        // prefix they got from us with a literal `\res\...`. When the prefix is
        // not resolvable the tail still names a real file.
        if let Some(cut) = rel.rfind("res/") {
            let tail = rel[cut..].to_string();
            return find_in(&self.app_dir, &tail, 3);
        }
        None
    }

    /// Keep independent cursors for resource archives and save files.
    pub fn open_file(&mut self, raw: &str, mode: u32) -> u32 {
        use crate::{consts::FILE1, plat::file};
        self.opens += 1;
        let Some(handle) = (0..file::CAPACITY)
            .map(|i| FILE1 + i * file::OBJECT_STRIDE)
            .find(|h| !self.files.contains_key(h))
        else {
            log::warn!("file table full");
            return 0;
        };
        let Some(save_path) = self.resolve(raw, true) else {
            return 0;
        };
        let (path, data) = if let Some(f) = self.files.values().find(|f| f.save_path == save_path) {
            (f.path.clone(), f.data.clone())
        } else if let Some(path) = self.resolve(raw, false) {
            match fs::read(&path) {
                Ok(data) => (path, data),
                Err(e) => {
                    log::debug!("open {path:?} failed: {e}");
                    return 0;
                }
            }
        } else if mode > 1 {
            // Read-only opens must report a missing save to the guest.
            (save_path.clone(), Vec::new())
        } else {
            return 0;
        };
        log::debug!(
            "open {raw:?} mode={mode} -> {handle:#x}, {} bytes",
            data.len()
        );
        self.files.insert(
            handle,
            OpenFile {
                path,
                save_path,
                data,
                pos: 0,
                refs: 1,
                dirty: false,
            },
        );
        handle
    }

    pub fn add_ref(&mut self, handle: u32) -> u32 {
        let Some(f) = self.files.get_mut(&handle) else {
            return 0;
        };
        f.refs = f.refs.saturating_add(1);
        f.refs
    }

    pub fn read(&mut self, handle: u32, buf_len: usize) -> Vec<u8> {
        self.reads += 1;
        let Some(f) = self.files.get_mut(&handle) else {
            return Vec::new();
        };
        let remain = f.data.len().saturating_sub(f.pos);
        let n = buf_len.min(remain);
        let out = f.data[f.pos..f.pos + n].to_vec();
        f.pos += n;
        out
    }

    pub fn write(&mut self, handle: u32, data: &[u8]) -> usize {
        self.writes += 1;
        let Some(f) = self.files.get_mut(&handle) else {
            return 0;
        };
        if data.is_empty() {
            return 0;
        }
        let start = f.pos;
        let end = start + data.len();
        if end > f.data.len() {
            f.data.resize(end, 0);
        }
        f.data[f.pos..end].copy_from_slice(data);
        f.pos = end;
        f.dirty = true;
        let path = f.save_path.clone();
        for (&id, other) in &mut self.files {
            if id != handle && other.save_path == path {
                if other.data.len() < end {
                    other.data.resize(end, 0);
                }
                other.data[start..end].copy_from_slice(data);
            }
        }
        data.len()
    }

    pub fn seek(&mut self, handle: u32, whence: u32, offset: i32) -> u32 {
        let Some(f) = self.files.get_mut(&handle) else {
            return 0;
        };
        let target = match whence {
            0 => offset as i64,
            1 => f.data.len() as i64 + offset as i64,
            _ => f.pos as i64 + offset as i64,
        };
        f.pos = target.clamp(0, f.data.len() as i64) as usize;
        f.pos as u32
    }

    pub fn tell(&self, handle: u32) -> u32 {
        self.files.get(&handle).map_or(0, |f| f.pos as u32)
    }

    pub fn close_all(&mut self) {
        while let Some((&handle, _)) = self.files.first_key_value() {
            self.close(handle);
        }
    }

    pub fn release(&mut self, handle: u32) -> u32 {
        let Some(f) = self.files.get_mut(&handle) else {
            return 0;
        };
        if f.refs > 1 {
            f.refs -= 1;
            return f.refs;
        }
        self.close(handle);
        0
    }

    fn close(&mut self, handle: u32) {
        if let Some(f) = self.files.remove(&handle) {
            if f.dirty {
                if let Some(parent) = f.save_path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                match fs::write(&f.save_path, &f.data) {
                    Ok(()) => {
                        log::info!("close: wrote {} bytes to {:?}", f.data.len(), f.save_path)
                    }
                    Err(e) => log::warn!("close: write {:?} failed: {e}", f.save_path),
                }
            }
        }
    }

    /// Snapshot one directory in guest name order. Save files shadow originals.
    pub(crate) fn directory(&self, raw: &str) -> Option<Vec<PathBuf>> {
        let rel = normalize(raw)?;
        let mut entries = BTreeMap::new();
        let mut found = false;
        for base in [&self.save_dir, &self.app_dir, &self.root_dir.join("data")] {
            let mut dir = base.clone();
            for part in Path::new(&rel).components() {
                dir.push(part);
                if dir.symlink_metadata().is_ok_and(|m| m.is_symlink()) {
                    return None;
                }
            }
            let Ok(children) = fs::read_dir(dir) else {
                continue;
            };
            found = true;
            for child in children.flatten() {
                if child
                    .file_type()
                    .is_ok_and(|ty| ty.is_file() || ty.is_dir())
                {
                    let key = child.file_name().to_string_lossy().to_ascii_lowercase();
                    entries.entry(key).or_insert_with(|| child.path());
                }
            }
        }
        found.then(|| entries.into_values().collect())
    }

    pub fn exists(&self, raw: &str) -> bool {
        self.resolve(raw, false).is_some()
    }

    pub fn make_dir(&self, raw: &str) -> bool {
        self.resolve(raw.trim_end_matches(['/', '\\']), true)
            .is_some_and(|p| fs::create_dir_all(p).is_ok())
    }

    pub fn free_size(&self) -> u32 {
        64 * 1024 * 1024
    }
}

//! `.app` container parsing.
//!
//! Normalize the container header to 0x188 bytes before mapping the native
//! payload. Architecture-specific relocation happens in guest memory.

use std::path::{Path, PathBuf};
use thiserror::Error;

pub const HEADER_SIZE: usize = 0x188;
pub const MAGIC_NONE: u32 = 0;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("read {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("file too short: {0} bytes (header needs {HEADER_SIZE})")]
    TooShort(usize),
    #[error("payload size {declared} exceeds file data {actual}")]
    PayloadTruncated { declared: u32, actual: u32 },
    #[error("empty application name")]
    EmptyName,
}

/// Parsed `.app` header plus the payload bytes.
#[derive(Debug, Clone)]
pub struct AppPackage {
    pub path: PathBuf,
    pub applet_id: u32,
    pub version: u32,
    pub flags: u32,
    pub payload_size: u32,
    pub name: String,
    pub icon_name: String,
    pub uid: [u8; 16],
    pub activation_type: u32,
    pub activation_key: [u8; 16],
    pub min_w: u32,
    pub min_h: u32,
    pub max_w: u32,
    pub max_h: u32,
    pub unknown_0x184: u32,
    /// Normalized header bytes for the guest image.
    pub header: Vec<u8>,
    pub payload: Vec<u8>,
}

fn le32(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

fn cstr32(buf: &[u8], off: usize) -> String {
    let raw = &buf[off..off + 32];
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    String::from_utf8_lossy(&raw[..end]).trim().to_string()
}

/// Some ARM images have two extra reserved words before the screen fields
/// and a shortened literal pool. Recover the gap only if calls on *both*
/// sides of the pool agree on its length. Missing data remains zero.
fn normalize_arm_layout(data: &mut Vec<u8>, len: usize) {
    let Some(code) = data.get(HEADER_SIZE + 8..).and_then(|tail| tail.get(..len)) else {
        return;
    };
    if len < 48 || len > crate::consts::BLOB_SIZE as usize
        || data[0x174..0x17c] != [0;8]
        || !(1..=1024).contains(&le32(data,0x17c))
        || !(1..=1024).contains(&le32(data,0x180))
        || code[3]!=0xea
        // The root getter follows the entry branch and reads the slot at entry - 8.
        || le32(code,4)!=0xe24f_000c || le32(code,8)!=0xe510_0008 || le32(code,12)!=0xe12f_ff1e
    {
        return;
    }
    // Find a shell veneer that calls the root getter and jumps through slot zero.
    let Some(stub) = (16..=len - 20).step_by(4).find(|&i| {
        le32(code, i) == 0xe92d_5000
            && code[i + 7] == 0xeb
            && le32(code, i + 8) == 0xe590_0000
            && le32(code, i + 16) == 0xe12f_ff10
    }) else {
        return;
    };
    let target = |i: usize| i as i32 + 8 + (((le32(code, i) << 8) as i32) >> 6);
    let gap = 4 - target(stub + 4);
    if gap <= 0 || gap as usize > len - stub - 20 {
        return;
    }
    let Some(end) = (16..stub)
        .step_by(4)
        .rev()
        .find(|&i| le32(code, i) == 0xe12f_ff1e)
    else {
        return;
    };
    let linked = stub as i32 + gap;
    if !(16..end)
        .step_by(4)
        .any(|i| code[i + 3] == 0xeb && target(i) == linked)
    {
        return;
    }
    let pool = HEADER_SIZE + end + 4;
    data.drain(0x174..0x17c);
    data.truncate(HEADER_SIZE + len - gap as usize);
    data.splice(pool..pool, std::iter::repeat_n(0, gap as usize));
}

impl AppPackage {
    /// Loads and validates an `.app` file.
    pub fn load(path: &Path) -> Result<Self, AppError> {
        let data = std::fs::read(path).map_err(|source| AppError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_bytes(path, data)
    }

    pub fn from_bytes(path: &Path, data: Vec<u8>) -> Result<Self, AppError> {
        Self::parse(path, data, false)
    }

    pub(crate) fn from_library(path: &Path, data: Vec<u8>) -> Result<Self, AppError> {
        Self::parse(path, data, true)
    }

    fn parse(path: &Path, mut data: Vec<u8>, library: bool) -> Result<Self, AppError> {
        if data.len() < HEADER_SIZE {
            return Err(AppError::TooShort(data.len()));
        }
        let payload_size = le32(&data, 0x00C);
        // Some containers have two extra reserved bytes before the UID.
        // Require both displaced metadata and a displaced ARM branch. Normal
        // packages may have trailing data, so length alone is insufficient.
        if data.len() - HEADER_SIZE == (payload_size as usize).saturating_add(2)
            && payload_size >= 4
            && data[0x74..0x76] == [0, 0]
            && le32(&data, 0x98) > 216
            && le32(&data, 0x9a) <= 216
            && le32(&data, 0x174) > 1024
            && (1..=1024).contains(&le32(&data, 0x176))
            && data[HEADER_SIZE + 3] != 0xea
            && data[HEADER_SIZE + 5] == 0xea
        {
            data.drain(0x74..0x76);
        }
        if !library {
            normalize_arm_layout(&mut data, payload_size as usize);
        }
        let h = &data[..HEADER_SIZE];
        let available = (data.len() - HEADER_SIZE) as u32;
        if payload_size > available {
            return Err(AppError::PayloadTruncated {
                declared: payload_size,
                actual: available,
            });
        }
        let name = cstr32(h, 0x014);
        if !library && name.is_empty() {
            return Err(AppError::EmptyName);
        }
        let mut uid = [0u8; 16];
        uid.copy_from_slice(&h[0x074..0x084]);
        let mut activation_key = [0u8; 16];
        activation_key.copy_from_slice(&h[0x088..0x098]);

        Ok(Self {
            path: path.to_path_buf(),
            applet_id: le32(h, 0x000),
            version: le32(h, 0x004),
            flags: le32(h, 0x008),
            payload_size,
            name,
            icon_name: cstr32(h, 0x034),
            uid,
            activation_type: le32(h, 0x084),
            activation_key,
            min_w: le32(h, 0x174),
            min_h: le32(h, 0x178),
            max_w: le32(h, 0x17C),
            max_h: le32(h, 0x180),
            unknown_0x184: le32(h, 0x184),
            header: h.to_vec(),
            payload: data[HEADER_SIZE..HEADER_SIZE + payload_size as usize].to_vec(),
        })
    }

    /// A dual-registration ARM image can start at a diagnostic front end.
    /// Require two complete stubs and a literal resolving back into the
    /// second code section. Leave ordinary and ambiguous images alone.
    pub(crate) fn entry(&self) -> u32 {
        use crate::consts::APPLET_ENTRY_OFF as base;
        let d = &self.payload;
        if self.got_offset() != 0
            || d.len() < 32
            || d[3] != 0xea
            || d.len() > crate::consts::BLOB_SIZE as usize
        {
            return base;
        }
        let first = 8 + (le32(d, 0) as usize & 0xffffff) * 4;
        let registration = |i: usize| {
            le32(d, i) & 0xffff_f000 == 0xe3a0_2000
                && le32(d, i + 4) == 0xe580_2000
                && le32(d, i + 8) == 0xe3a0_0000
                && le32(d, i + 12) == 0xe581_0000
                && le32(d, i + 16) == 0xe581_0004
        };
        if first + 32 > d.len()
            || !registration(first)
            || le32(d, first + 20) & 0xffff_f000 != 0xe24f_0000
            || le32(d, first + 24) != 0xe581_0008
            || le32(d, first + 28) != 0xe12f_ff1e
        {
            return base;
        }
        let mut result = None;
        for i in (first + 32..=d.len().saturating_sub(36)).step_by(4) {
            if !registration(i)
                || le32(d, i + 20) & 0xffff_f000 != 0xe59f_0000
                || le32(d, i + 24) != 0xe08f_0000
                || le32(d, i + 28) != 0xe581_0008
                || le32(d, i + 32) != 0xe12f_ff1e
            {
                continue;
            }
            let pool = i + 28 + (le32(d, i + 20) as usize & 0xfff);
            if pool < i + 36 || pool + 4 > d.len() || !pool.is_multiple_of(4) {
                continue;
            }
            let handler = (i as u32 + 32).wrapping_add(le32(d, pool)) as usize;
            if !(first + 32..i).contains(&handler)
                || !handler.is_multiple_of(4)
                || le32(d, handler) >> 16 != 0xe92d
            {
                continue;
            }
            if result.replace(i).is_some() {
                return base;
            }
        }
        result.map_or(base, |i| base + i as u32)
    }

    pub(crate) fn got_offset(&self) -> usize {
        self.header
            .get(0x10..0x14)
            .map_or(0, |bytes| le32(bytes, 0) as usize)
    }

    /// Directory that holds the applet and its companion resource files.
    pub fn app_dir(&self) -> PathBuf {
        self.path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default()
    }

    /// Chooses the screen size: the requested size (if any) clamped into the
    /// applet's declared range, or the range's canonical default.
    pub fn screen_size(&self, requested: Option<(u32, u32)>) -> (u32, u32) {
        let (mut w, mut h) = requested.unwrap_or_else(|| {
            let rw = self.max_w.max(self.min_w);
            let rh = self.max_h.max(self.min_h);
            // Most applets accept a wide range; 240x320 is the platform's
            // canonical portrait feature-phone screen.
            if (240..=320).contains(&rw) && (240..=320).contains(&rh) {
                (240.min(rw), 320.min(rh))
            } else {
                (DEFAULT_W, DEFAULT_H)
            }
        });
        // Applets occasionally declare a minimum larger than the platform cap
        // so clamp both ends to keep `min <= upper`.
        let (min_w, min_h) = (self.min_w.clamp(1, 1024), self.min_h.clamp(1, 1024));
        let (max_w, max_h) = (self.max_w.max(min_w), self.max_h.max(min_h));
        w = w.clamp(min_w, max_w.min(1024).max(min_w));
        h = h.clamp(min_h, max_h.min(1024).max(min_h));
        (w, h)
    }
}

const DEFAULT_W: u32 = 240;
const DEFAULT_H: u32 = 320;

impl std::fmt::Display for AppPackage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} (id={:#x}, v={:#x}, payload={} B, screen={}x{}..{}x{})",
            self.name,
            self.applet_id,
            self.version,
            self.payload_size,
            self.min_w,
            self.min_h,
            self.max_w,
            self.max_h
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifted_arm_image_requires_matching_branches_across_the_gap() {
        let mut bytes = vec![0; HEADER_SIZE + 8 + 80];
        bytes[12] = 80;
        bytes[20..24].copy_from_slice(b"Test");
        bytes[0x17c] = 240;
        bytes[0x180] = 240;
        let start = HEADER_SIZE + 8;
        // The two BL targets disagree with the physical offsets by eight bytes.
        for (offset, op) in [
            (0, 0xea000000u32),
            (4, 0xe24f000c),
            (8, 0xe5100008),
            (12, 0xe12fff1e),
            (16, 0xeb000006),
            (20, 0xe12fff1e),
            (24, 0x12345678),
            (40, 0xe92d5000),
            (44, 0xebfffff2),
            (48, 0xe5900000),
            (52, 0xe8bd4002),
            (56, 0xe12fff10),
        ] {
            bytes[start + offset..start + offset + 4].copy_from_slice(&op.to_le_bytes());
        }
        let path = Path::new("test.app");
        let app = AppPackage::from_bytes(path, bytes.clone()).unwrap();
        assert_eq!((app.min_w, app.min_h), (240, 240));
        assert_eq!(app.payload.len(), 80);
        assert_eq!(app.payload[24..32], [0; 8]);
        assert_eq!(le32(&app.payload, 32), 0x12345678);
        assert_eq!(le32(&app.payload, 48), 0xe92d5000);
        bytes[start + 16] = 4;
        let unchanged = AppPackage::from_bytes(path, bytes.clone()).unwrap();
        assert_eq!(unchanged.payload, bytes[HEADER_SIZE..HEADER_SIZE + 80]);
    }

    #[test]
    fn padded_reserved_area_keeps_arm_entry_and_screen_aligned() {
        let mut bytes = vec![0; HEADER_SIZE];
        bytes[12..16].copy_from_slice(&8u32.to_le_bytes());
        bytes[20..24].copy_from_slice(b"Test");
        bytes[0x74] = 7;
        bytes[0x98] = 12;
        bytes[0x174] = 128;
        bytes[0x178] = 160;
        bytes[0x17c..0x180].copy_from_slice(&480u32.to_le_bytes());
        bytes[0x180..0x184].copy_from_slice(&640u32.to_le_bytes());
        bytes.extend(0xea00_0000u32.to_le_bytes());
        bytes.extend(0xe1a0_0000u32.to_le_bytes());
        let mut padded = bytes.clone();
        padded.splice(0x74..0x74, [0, 0]);
        let path = Path::new("test.app");
        let fixed = AppPackage::from_bytes(path, padded).unwrap();
        assert_eq!(fixed.screen_size(None), (240, 320));
        assert_eq!(fixed.header, bytes[..HEADER_SIZE]);
        assert_eq!(fixed.payload, bytes[HEADER_SIZE..]);
        bytes.extend([0, 0]);
        let normal = AppPackage::from_bytes(path, bytes).unwrap();
        assert_eq!(normal.payload, fixed.payload);
    }
}

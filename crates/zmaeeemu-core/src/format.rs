//! `.app` container parsing.
//!
//! A ZMAEE application is a fixed 0x188-byte header followed by an ARM code
//! payload. The payload is position-dependent: its absolute addresses equal
//! the file offsets, so the guest image is the payload bytes as-is.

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
    /// Raw header bytes, kept so the guest image can be built with the same
    /// layout the firmware uses: guest address == file offset.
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
        if data.len() < HEADER_SIZE {
            return Err(AppError::TooShort(data.len()));
        }
        let h = &data[..HEADER_SIZE];
        let payload_size = le32(h, 0x00C);
        let available = (data.len() - HEADER_SIZE) as u32;
        if payload_size > available {
            return Err(AppError::PayloadTruncated {
                declared: payload_size,
                actual: available,
            });
        }
        let name = cstr32(h, 0x014);
        if name.is_empty() {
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

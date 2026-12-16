//! Checked sparse guest memory.

use crate::consts::*;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq, Clone)]
pub enum MemError {
    #[error("unmapped guest address 0x{0:08X}")]
    Unmapped(u32),
    #[error("guest address 0x{addr:08X} crosses a region boundary")]
    CrossRegion { addr: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Region {
    base: u32,
    data: Vec<u8>,
    /// Guest writes are dropped here (used to fake screen-memory frees).
    suppress_writes: bool,
}

/// Guest address space.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuestMem {
    regions: Vec<Region>,
    /// Watched addresses (`ZM_WATCH`); the next write that touches one is
    /// reported back to the machine.
    pub watch: Vec<u32>,
    pub watch_hit: Option<(u32, u32, u32)>,
}

impl GuestMem {
    /// Builds the guest address space.
    ///
    /// `header` and `payload` are laid out the way the firmware does it: the
    /// whole container image is mapped at [`BLOB_BASE`], so a guest address is
    /// literally the file offset of the byte it refers to. The payload starts
    /// at [`APPLET_ENTRY_OFF`], not at 0.
    pub fn new(header: &[u8], payload: &[u8], heap_size: u32) -> Self {
        let mut blob = vec![0u8; BLOB_SIZE as usize];
        let h = header.len().min(blob.len());
        blob[..h].copy_from_slice(&header[..h]);
        let base = APPLET_ENTRY_OFF as usize;
        let n = payload.len().min(blob.len().saturating_sub(base));
        blob[base..base + n].copy_from_slice(&payload[..n]);
        let regions = vec![
            Region {
                base: BLOB_BASE,
                data: blob,
                suppress_writes: false,
            },
            Region {
                base: STACK_BASE,
                data: vec![0; STACK_SIZE as usize],
                suppress_writes: false,
            },
            Region {
                base: HEAP_BASE,
                data: vec![0; heap_size as usize],
                suppress_writes: false,
            },
            Region {
                base: SHIM_BASE,
                data: vec![0; SHIM_SIZE as usize],
                suppress_writes: false,
            },
            Region {
                base: TRAMP_BASE,
                data: vec![0; TRAMP_SIZE as usize],
                suppress_writes: false,
            },
            Region {
                base: CBKHEAP_BASE,
                data: vec![0; CBKHEAP_SIZE as usize],
                suppress_writes: false,
            },
            Region {
                base: CBK_STUB_BASE,
                data: vec![0; CBK_STUB_SIZE as usize],
                suppress_writes: false,
            },
            Region {
                base: CBK_TAIL_BASE,
                data: vec![0; CBK_TAIL_SIZE as usize],
                suppress_writes: false,
            },
            Region {
                base: IMG_PIXEL_BASE,
                data: vec![0; IMG_PIXEL_SIZE as usize],
                suppress_writes: false,
            },
        ];
        Self {
            regions,
            watch: Vec::new(),
            watch_hit: None,
        }
    }

    fn region(&self, addr: u32, len: u32) -> Result<(usize, usize), MemError> {
        for (i, r) in self.regions.iter().enumerate() {
            let off = addr.wrapping_sub(r.base);
            if off < r.data.len() as u32 && len <= r.data.len() as u32 - off {
                return Ok((i, off as usize));
            }
        }
        Err(MemError::Unmapped(addr))
    }

    pub fn contains(&self, addr: u32, len: u32) -> bool {
        self.region(addr, len).is_ok()
    }

    pub fn read(&self, addr: u32, buf: &mut [u8]) -> Result<(), MemError> {
        let (i, off) = self.region(addr, buf.len() as u32)?;
        buf.copy_from_slice(&self.regions[i].data[off..off + buf.len()]);
        Ok(())
    }

    pub fn write(&mut self, addr: u32, data: &[u8]) -> Result<(), MemError> {
        let (i, off) = self.region(addr, data.len() as u32)?;
        if !self.regions[i].suppress_writes {
            self.regions[i].data[off..off + data.len()].copy_from_slice(data);
        }
        if !self.watch.is_empty() {
            for &w in &self.watch {
                if addr <= w && w < addr + data.len() as u32 {
                    self.watch_hit = Some((w, addr, 0));
                    break;
                }
            }
        }
        Ok(())
    }

    pub fn write_unsuppressed(&mut self, addr: u32, data: &[u8]) -> Result<(), MemError> {
        let (i, off) = self.region(addr, data.len() as u32)?;
        self.regions[i].data[off..off + data.len()].copy_from_slice(data);
        Ok(())
    }

    pub fn read_u8(&self, addr: u32) -> Result<u8, MemError> {
        let (i, off) = self.region(addr, 1)?;
        Ok(self.regions[i].data[off])
    }

    pub fn read_u16(&self, addr: u32) -> Result<u16, MemError> {
        let mut b = [0u8; 2];
        self.read(addr, &mut b)?;
        Ok(u16::from_le_bytes(b))
    }

    pub fn read_u32(&self, addr: u32) -> Result<u32, MemError> {
        let mut b = [0u8; 4];
        self.read(addr, &mut b)?;
        Ok(u32::from_le_bytes(b))
    }

    pub fn write_u8(&mut self, addr: u32, v: u8) -> Result<(), MemError> {
        self.write(addr, &[v])
    }

    pub fn write_u16(&mut self, addr: u32, v: u16) -> Result<(), MemError> {
        self.write(addr, &v.to_le_bytes())
    }

    pub fn write_u32(&mut self, addr: u32, v: u32) -> Result<(), MemError> {
        self.write(addr, &v.to_le_bytes())
    }

    /// Reads a NUL-terminated byte string (UTF-8/GBK bytes retained as-is).
    pub fn read_cstr(&self, addr: u32, max: usize) -> Result<String, MemError> {
        let mut out = Vec::new();
        for i in 0..max {
            let b = self.read_u8(addr.wrapping_add(i as u32))?;
            if b == 0 {
                break;
            }
            out.push(b);
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    pub fn read_bytes(&self, addr: u32, len: usize) -> Result<Vec<u8>, MemError> {
        let size = u32::try_from(len).map_err(|_| MemError::Unmapped(addr))?;
        let (i, off) = self.region(addr, size)?;
        Ok(self.regions[i].data[off..off + len].to_vec())
    }

    /// Clears a guest range.
    pub fn zero(&mut self, addr: u32, len: u32) {
        if let Ok((i, off)) = self.region(addr, len) {
            self.regions[i].data[off..off + len as usize].fill(0);
        }
    }
}

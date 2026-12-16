//! The CBK object's self-managed heap and its resource-file factory.
//!
//! `root.create_cbk` hands the applet [`CBK_OBJ`], and a whole family of
//! applets then does two things with it that the firmware supports:
//!
//! 1. **Its own heap.** `[CBK_OBJ + 0x4C]` is an *allocator* whose `[+0]` is a
//!    heap manager `{ +4 first block, +8 end of region }`. The applet runs its
//!    own first-fit allocator over that (block header: `u16` magic `0xCAFE`,
//!    `u8` flags (1 = reusable), `u32` payload size, payload at `+8`), and
//!    refills four size-class buckets (+4/+0x10/+0x1C/+0x28, 12 bytes each,
//!    node stride in their `+8` word) by asking the manager for `0x8000` at a
//!    time. None of that code is ours — we only have to hand it a valid, empty
//!    heap, which is what [`init`] builds.
//!
//! 2. **A resource-file factory.** Other applets treat `[CBK_OBJ + 0x4C]` as an
//!    object and call `[[allocator] + 8]` — i.e. the manager's end-of-region
//!    word — as `open(this, path, mode)`, then use the returned object as
//!    `size = obj->vt[0x24]()`, `malloc(size)`, `obj->vt[0x08](buf, size)`,
//!    `obj->vt[0x04]()`. So the end-of-region value has to be **both** a
//!    plausible allocation ceiling **and** something callable: it points at the
//!    host trap window at [`CBK_TRAP_BASE`], which sits just above the heap.
//!
//! Both requirements are met by the same trick: the value is an address above
//! the region (a legal ceiling) that lands in a trap window we handle.

use crate::consts::*;
use crate::mem::GuestMem;

/// Trap offsets inside the CBK window. The first one is the one the manager's
/// end-of-region word points at, the rest are the file-object vtable entries.
pub mod trap {
    pub const OPEN: u32 = 0x00;
    pub const RELEASE: u32 = 0x04;
    pub const READ: u32 = 0x08;
    pub const WRITE: u32 = 0x0C;
    pub const SEEK: u32 = 0x10;
    /// The applets' "file object" reports its length from `vt[0x24]`, which in
    /// the ordinary `IFile` table is `Tell`. These objects are ours, so we give
    /// them the length semantics they expect.
    pub const SIZE: u32 = 0x14;
}

/// `mov r0, #0; bx lr` — every slack method slot points here, so a call that
/// reaches one returns a neutral zero instead of jumping into data.
const STUB_CODE: [u8; 8] = [0x00, 0x00, 0xA0, 0xE3, 0x1E, 0xFF, 0x2F, 0xE1];

/// Whether an address is one of our CBK traps.
pub fn is_trap(pc: u32) -> bool {
    (CBK_TRAP_BASE..CBK_TRAP_BASE + CBK_TRAP_SIZE).contains(&pc)
}

/// The trap offset an address in the CBK window corresponds to.
pub fn trap_off(pc: u32) -> u32 {
    pc - CBK_TRAP_BASE
}

/// Builds the empty guest-side heap and the file-object machinery.
pub fn init(mem: &mut GuestMem) {
    let al = CBKHEAP_BASE + 0x10;
    let mgr = CBK_STUB_BASE + CBK_MGR_OFF;
    let region = CBKHEAP_BASE + 0x50;
    let heap_bytes = CBKHEAP_SIZE - 0x50;

    // Stub code at the page head. It is ordinary ARM, so the guest executing a
    // slack method slot simply gets 0 in r0 and returns.
    let _ = mem.write(CBK_STUB_BASE, &STUB_CODE);

    // Allocator header: four inline bucket descriptors whose `+8` word is the
    // node stride for that size class. Getting these wrong makes the guest's
    // allocator hand out 8-byte nodes for 0x20-byte requests and scribble over
    // its own buckets.
    mem.zero(al, 0x50);
    for (off, stride) in [(0x0Cu32, 4u32), (0x18, 8), (0x24, 0x10), (0x30, 0x20)] {
        let _ = mem.write_u32(al + off, stride);
    }

    // Manager `{ +4 first block, +8 end of region }`. The end of region is the
    // resource-file factory entry, which is also a legal ceiling: it sits above
    // the region and inside mapped memory.
    let _ = mem.write_u32(mgr + 4, region);
    let _ = mem.write_u32(mgr + 8, CBK_TRAP_BASE + trap::OPEN);
    for off in (0x0Cu32..0x40).step_by(4) {
        let _ = mem.write_u32(mgr + off, CBK_STUB_BASE);
    }

    // One free block spanning the whole region, in the guest's own format.
    let mut hdr = [0u8; 8];
    hdr[0..2].copy_from_slice(&0xCAFEu16.to_le_bytes());
    hdr[2] = 1; // reusable
    hdr[4..8].copy_from_slice(&(heap_bytes - 8).to_le_bytes());
    let _ = mem.write(region, &hdr);

    // The applet's handle on all of it.
    let _ = mem.write_u32(al, mgr);
    let _ = mem.write_u32(CBK_OBJ + crate::plat::callback::ALLOCATOR, al);

    // File-object vtable. Same slot numbering as the applets' `IFile` (release
    // +0x04, read +0x08, write +0x0C, seek +0x20, size +0x24), each entry a
    // host trap. Other slots stay at the stub so a stray call is harmless.
    for off in (0u32..0x28).step_by(4) {
        let _ = mem.write_u32(CBK_FILE_VT + off, CBK_STUB_BASE);
    }
    for (off, which) in [
        (0x04u32, trap::RELEASE),
        (0x08, trap::READ),
        (0x0C, trap::WRITE),
        (0x20, trap::SEEK),
        (0x24, trap::SIZE),
    ] {
        let _ = mem.write_u32(CBK_FILE_VT + off, CBK_TRAP_BASE + which);
    }
}

/// One open resource file behind a CBK file object.
#[derive(Debug, Clone, Default)]
pub struct CbkFile {
    /// Host path the contents came from, kept so a written file lands back
    /// where it was read from.
    pub path: Option<std::path::PathBuf>,
    pub data: Vec<u8>,
    pub pos: usize,
    pub dirty: bool,
    pub used: bool,
}

/// The pool of CBK files, addressed by the object the guest holds.
#[derive(Debug, Clone, Default)]
pub struct CbkFiles {
    slots: Vec<CbkFile>,
}

impl CbkFiles {
    pub fn new() -> Self {
        Self {
            slots: vec![CbkFile::default(); CBK_FILE_MAX],
        }
    }

    fn slot_of(obj: u32) -> Option<usize> {
        if obj < CBK_FILE_OBJ {
            return None;
        }
        let idx = ((obj - CBK_FILE_OBJ) / CBK_FILE_STRIDE) as usize;
        if idx < CBK_FILE_MAX {
            Some(idx)
        } else {
            None
        }
    }

    /// `manager_end(this, path, mode)` — the resource-file factory. Returns the
    /// object handle, or 0 when the pool is full. A missing file still yields a
    /// valid object of length 0: applets probe for optional resources, and
    /// handing them NULL makes them dereference it.
    pub fn open(&mut self, mem: &mut GuestMem, path: &str, _mode: u32) -> u32 {
        let Some(idx) = self.slots.iter().position(|f| !f.used) else {
            log::warn!("cbk file pool full, \"{path}\" not opened");
            return 0;
        };
        let obj = CBK_FILE_OBJ + idx as u32 * CBK_FILE_STRIDE;
        let _ = mem.write_u32(obj, CBK_FILE_VT);
        let _ = mem.write_u32(obj + 4, idx as u32);
        self.slots[idx] = CbkFile {
            path: None,
            data: Vec::new(),
            pos: 0,
            dirty: false,
            used: true,
        };
        log::info!("cbk file open(\"{path}\") -> {obj:#x}");
        obj
    }

    /// Attaches resolved contents to a freshly opened object.
    pub fn attach(&mut self, obj: u32, path: std::path::PathBuf, data: Vec<u8>) {
        if let Some(idx) = Self::slot_of(obj) {
            let len = data.len();
            self.slots[idx].path = Some(path);
            self.slots[idx].data = data;
            log::info!("cbk file {obj:#x} <- {len} bytes");
        }
    }

    pub fn read(&mut self, mem: &mut GuestMem, obj: u32, buf: u32, len: u32) -> u32 {
        let Some(idx) = Self::slot_of(obj) else {
            return 0;
        };
        let f = &mut self.slots[idx];
        if !f.used || buf == 0 || len == 0 {
            return 0;
        }
        let remain = f.data.len().saturating_sub(f.pos);
        let n = remain.min(len as usize);
        if n > 0 {
            let _ = mem.write(buf, &f.data[f.pos..f.pos + n]);
        }
        f.pos += n;
        n as u32
    }

    pub fn write(&mut self, mem: &GuestMem, obj: u32, buf: u32, len: u32) -> u32 {
        let Some(idx) = Self::slot_of(obj) else {
            return 0;
        };
        let f = &mut self.slots[idx];
        if !f.used || buf == 0 || len == 0 {
            return 0;
        }
        let Some(bytes) = mem.read_bytes(buf, len as usize).ok() else {
            return 0;
        };
        let end = f.pos + bytes.len();
        if end > f.data.len() {
            f.data.resize(end, 0);
        }
        f.data[f.pos..end].copy_from_slice(&bytes);
        f.pos = end;
        f.dirty = true;
        len
    }

    pub fn seek(&mut self, obj: u32, whence: u32, off: u32) -> u32 {
        let Some(idx) = Self::slot_of(obj) else {
            return 0;
        };
        let f = &mut self.slots[idx];
        if !f.used {
            return 0;
        }
        let base = match whence {
            1 => f.pos as i64,
            2 => f.data.len() as i64,
            _ => 0,
        };
        let target = (base + off as i32 as i64).clamp(0, f.data.len() as i64);
        f.pos = target as usize;
        f.pos as u32
    }

    pub fn size(&self, obj: u32) -> u32 {
        Self::slot_of(obj)
            .filter(|&i| self.slots[i].used)
            .map(|i| self.slots[i].data.len() as u32)
            .unwrap_or(0)
    }

    /// Releases an object, writing it back when the guest actually changed it.
    pub fn release(&mut self, obj: u32) {
        let Some(idx) = Self::slot_of(obj) else {
            return;
        };
        let f = std::mem::take(&mut self.slots[idx]);
        if f.dirty {
            if let Some(path) = &f.path {
                let result = path
                    .parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|_| std::fs::write(path, &f.data));
                if let Err(e) = result {
                    log::warn!("cbk file write-back {path:?} failed: {e}");
                } else {
                    log::info!("cbk file wrote {} bytes back to {path:?}", f.data.len());
                }
            }
        }
    }

    /// Writes back anything still dirty (the applet may never release).
    pub fn flush(&mut self) {
        for idx in 0..self.slots.len() {
            if self.slots[idx].used && self.slots[idx].dirty {
                let obj = CBK_FILE_OBJ + idx as u32 * CBK_FILE_STRIDE;
                self.release(obj);
            }
        }
    }

    pub fn open_count(&self) -> usize {
        self.slots.iter().filter(|f| f.used).count()
    }
}

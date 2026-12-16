//! Guest heap: first-fit allocator with free and coalescing.
//!
//! ZMAEE applets drive a real `malloc`/`free` pair through the root table.
//! Games allocate and release buffers every frame (sprites, string temporaries,
//! tile rows), so a monotonic bump pointer runs the arena dry within a few
//! frames and every later `malloc` returns NULL — which the applet then
//! dereferences.
//!
//! Bookkeeping lives on the host, not in guest memory, so a guest that writes
//! past its allocation cannot corrupt the allocator. Every live allocation is
//! tracked explicitly: a `free()` only succeeds for a pointer the guest
//! actually received. Applets do call `free` on statics, on NULL and twice on
//! the same pointer, and guessing a block's extent from its neighbours would
//! hand the guest a "free" range that still holds live data.

use crate::consts::{HEAP_BASE, HEAP_SIZE};

/// Minimum alignment handed out to the guest (ARM EABI is 8; 16 keeps
/// pixel buffers and `long long` members naturally aligned).
const ALIGN: u32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Block {
    addr: u32,
    size: u32,
}

#[derive(Debug, Clone)]
pub struct Heap {
    base: u32,
    end: u32,
    /// Free blocks, sorted by address so coalescing is a single pass.
    free: Vec<Block>,
    /// Outstanding allocations, sorted by address.
    live: Vec<Block>,
    pub alloc_count: u64,
    pub free_count: u64,
    pub fail_count: u64,
    pub live_bytes: u64,
    pub peak_bytes: u64,
}

impl Heap {
    pub fn new() -> Self {
        Self::with_region(HEAP_BASE, HEAP_SIZE)
    }

    pub fn with_region(base: u32, size: u32) -> Self {
        Self {
            base,
            end: base + size,
            free: vec![Block { addr: base, size }],
            live: Vec::new(),
            alloc_count: 0,
            free_count: 0,
            fail_count: 0,
            live_bytes: 0,
            peak_bytes: 0,
        }
    }

    pub fn base(&self) -> u32 {
        self.base
    }

    pub fn end(&self) -> u32 {
        self.end
    }

    /// Largest request that can still be satisfied.
    pub fn largest_free(&self) -> u32 {
        self.free.iter().map(|b| b.size).max().unwrap_or(0)
    }

    /// Bytes currently handed out to the guest.
    pub fn live_bytes(&self) -> u64 {
        self.live_bytes
    }

    /// Allocates `size` bytes, returning 0 when the arena is exhausted.
    pub fn alloc(&mut self, size: u32) -> u32 {
        if size == 0 {
            return 0;
        }
        let want = size.saturating_add(ALIGN - 1) & !(ALIGN - 1);
        for index in 0..self.free.len() {
            let block = self.free[index];
            if block.size < want {
                continue;
            }
            let granted = if block.size - want >= ALIGN {
                self.free[index] = Block {
                    addr: block.addr + want,
                    size: block.size - want,
                };
                want
            } else {
                // Hand out the whole block rather than leave a splinter the
                // guest could never use.
                self.free.remove(index);
                block.size
            };
            let at = self
                .live
                .binary_search_by_key(&block.addr, |b| b.addr)
                .unwrap_or_else(|e| e);
            self.live.insert(
                at,
                Block {
                    addr: block.addr,
                    size: granted,
                },
            );
            self.alloc_count += 1;
            self.live_bytes += granted as u64;
            self.peak_bytes = self.peak_bytes.max(self.live_bytes);
            return block.addr;
        }
        self.fail_count += 1;
        log::warn!(
            "guest malloc({size}) failed: largest free block is {} bytes",
            self.largest_free()
        );
        0
    }

    /// Releases a block previously returned by [`Heap::alloc`].
    ///
    /// Pointers the guest never received (NULL, statics, already-freed blocks)
    /// are ignored: the firmware's allocator tolerates them and applets rely on
    /// that.
    pub fn free(&mut self, addr: u32) {
        if addr == 0 {
            return;
        }
        let Ok(index) = self.live.binary_search_by_key(&addr, |b| b.addr) else {
            log::debug!("ignored free of {addr:#x}: not a live allocation");
            return;
        };
        let block = self.live.remove(index);
        self.free_count += 1;
        self.live_bytes = self.live_bytes.saturating_sub(block.size as u64);
        let at = self
            .free
            .binary_search_by_key(&block.addr, |b| b.addr)
            .unwrap_or_else(|e| e);
        self.free.insert(at, block);
        self.coalesce();
    }

    fn coalesce(&mut self) {
        let mut i = 0;
        while i + 1 < self.free.len() {
            let a = self.free[i];
            let b = self.free[i + 1];
            if a.addr + a.size == b.addr {
                self.free[i] = Block {
                    addr: a.addr,
                    size: a.size + b.size,
                };
                self.free.remove(i + 1);
            } else {
                i += 1;
            }
        }
    }
}

impl Default for Heap {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alloc_and_free_reuses_space() {
        let mut h = Heap::with_region(0x200000, 0x10000);
        let a = h.alloc(0x100);
        let b = h.alloc(0x100);
        assert_ne!(a, b);
        h.free(a);
        let c = h.alloc(0x100);
        assert_eq!(a, c, "freed block must be reused");
        assert_eq!(h.fail_count, 0);
    }

    #[test]
    fn allocations_do_not_overlap() {
        let mut h = Heap::with_region(0x200000, 0x1000);
        let a = h.alloc(0x100);
        let b = h.alloc(0x80);
        assert!(a + 0x100 <= b, "{a:#x} + 0x100 must not reach {b:#x}");
    }

    #[test]
    fn coalesces_adjacent_blocks() {
        let mut h = Heap::with_region(0x200000, 0x1000);
        let a = h.alloc(0x400);
        let b = h.alloc(0x400);
        h.free(a);
        h.free(b);
        assert_eq!(h.largest_free(), 0x1000);
        assert_eq!(h.free.len(), 1);
    }

    #[test]
    fn refuses_to_overcommit() {
        let mut h = Heap::with_region(0x200000, 0x1000);
        assert_ne!(h.alloc(0x1000), 0);
        assert_eq!(h.alloc(0x10), 0);
        assert_eq!(h.fail_count, 1);
    }

    #[test]
    fn bogus_free_never_splits_the_arena() {
        let mut h = Heap::with_region(0x200000, 0x1000);
        let a = h.alloc(0x40);
        h.free(0); // NULL
        h.free(a + 0x10); // interior pointer
        h.free(0x200800); // never allocated, inside the arena
        h.free(a); // the real one
        h.free(a); // double free
        assert_eq!(h.largest_free(), 0x1000, "arena must be whole again");
        assert_eq!(h.free.len(), 1);
        assert!(h.live.is_empty());
    }

    #[test]
    fn tracks_live_bytes() {
        let mut h = Heap::with_region(0x200000, 0x1000);
        let a = h.alloc(0x100);
        assert_eq!(h.live_bytes(), 0x100);
        h.free(a);
        assert_eq!(h.live_bytes(), 0);
        assert_eq!(h.peak_bytes, 0x100);
    }
}

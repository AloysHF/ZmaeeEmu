//! Guest memory map and platform constants.
//!
//! The normalized applet maps at base 0 with its entry at `0x188`.
//! Position-independent code is relocated before the boot handshake.

/// Payload mapping.
pub const BLOB_BASE: u32 = 0x0000_0000;
pub const BLOB_SIZE: u32 = 0x0010_0000;

/// Entry point of the payload (the 0x188-byte header is skipped).
pub const APPLET_ENTRY_OFF: u32 = 0x0188;
/// Guest address of the root-table pointer slot the entry stub writes.
pub const ROOT_SLOT_OFF: u32 = 0x0180;

/// Stack region (grows down).
pub const STACK_BASE: u32 = 0x0010_0000;
pub const STACK_SIZE: u32 = 0x0010_0000;
pub const STACK_TOP: u32 = STACK_BASE + STACK_SIZE;
/// Slack below the initial stack pointer for applets that pop more than they
/// push in their hand-written prologues.
pub const STACK_REDZONE: u32 = 0x0200;

/// Guest heap (malloc/free arena).
pub const HEAP_BASE: u32 = 0x0020_0000;
pub const HEAP_SIZE: u32 = 0x0060_0000;

/// Service shim: vtables, data, objects, pools, pixels.
pub const SHIM_BASE: u32 = 0x0080_0000;
pub const SHIM_SIZE: u32 = 0x006B_0000;
pub const SHIM_VT_BASE: u32 = SHIM_BASE;
pub const SHIM_DATA_BASE: u32 = SHIM_BASE + 0x0000_8000;
pub const SHIM_OBJ_BASE: u32 = SHIM_BASE + 0x0001_0000;
pub const SHIM_POOL_BASE: u32 = SHIM_BASE + 0x0002_0000;
pub const SHIM_PIXEL_BASE: u32 = SHIM_BASE + 0x0003_0000;
pub const SHIM_PIXEL_SIZE: u32 = 0x0068_0000;

/// Trampoline window: slot address `X` traps at `TRAMP_BASE + (X - SHIM_BASE)`.
pub const TRAMP_BASE: u32 = 0x00EB_0000;
pub const TRAMP_SIZE: u32 = 0x0008_0000;

/// CBK self-managed heap.
///
/// Applets reach `[CBK_OBJ + 0x4C]` to get an allocator and then run their *own*
/// first-fit allocator over it, so this has to be a real, guest-formatted heap:
/// a 0x40-byte allocator header, the region it manages, and a page above it that
/// the allocator uses as its end-of-region value *and* the applets call through
/// as an object — see [`crate::cbk`].
pub const CBKHEAP_BASE: u32 = 0x0110_0000;
pub const CBKHEAP_SIZE: u32 = 0x0010_0000;
/// Page above the CBK heap: stub code at +0, manager at +0x100, host traps at
/// +0x40, the CBK file vtable at +0x600 and its object pool at +0x800.
pub const CBK_STUB_BASE: u32 = CBKHEAP_BASE + CBKHEAP_SIZE;
pub const CBK_STUB_SIZE: u32 = 0x1000;
pub const CBK_MGR_OFF: u32 = 0x100;
pub const CBK_TRAP_BASE: u32 = CBK_STUB_BASE + 0x40;
pub const CBK_TRAP_SIZE: u32 = 0x40;
pub const CBK_FILE_VT: u32 = CBK_STUB_BASE + 0x600;
pub const CBK_FILE_OBJ: u32 = CBK_STUB_BASE + 0x800;
pub const CBK_FILE_STRIDE: u32 = 0x20;
pub const CBK_FILE_MAX: usize = 4;
/// Scratch space above the stub page. Some applets treat the allocator's
/// end-of-region value as "start of the free space behind the heap" and clear
/// buffers there, so it has to be writable and generously sized.
pub const CBK_TAIL_BASE: u32 = CBK_STUB_BASE + CBK_STUB_SIZE;
pub const CBK_TAIL_SIZE: u32 = 0x0100_0000;

/// Root API table (a sparse table of trampoline pointers).
pub const ROOT_TABLE_ADDR: u32 = SHIM_BASE;

/// Two scratch cells the init stub fills: instance size and an API block that
/// the applet populates with `[?]`, `[?]`, `[handler]`, `[?]`.
pub const SIZE_SLOT: u32 = SHIM_DATA_BASE;
pub const API_SLOT: u32 = SHIM_DATA_BASE + 0x0110;
/// Context block passed as `r3` for `APP_CMD_INIT`.
pub const INIT_CTX: u32 = SHIM_DATA_BASE + 0x0200;

/// Shared stylet: all service vtables live in the shim VT area.
pub const SHELL_VT_ADDR: u32 = SHIM_VT_BASE + 0x0400;
pub const FILEMGR_VT_ADDR: u32 = SHIM_VT_BASE + 0x0500;
pub const FILE_VT_ADDR: u32 = SHIM_VT_BASE + 0x0580;
pub const NETMGR_VT_ADDR: u32 = SHIM_VT_BASE + 0x0800;
pub const TAPI_VT_ADDR: u32 = SHIM_VT_BASE + 0x0880;
pub const CBK_OBJ_VT_ADDR: u32 = SHIM_VT_BASE + 0x1000;
pub const DLL_OBJ_VT_ADDR: u32 = SHIM_VT_BASE + 0x1100;
pub const DISPLAY_VT_ADDR: u32 = SHIM_VT_BASE + 0x1600;
pub const BITMAP_VT_ADDR: u32 = SHIM_VT_BASE + 0x1700;
pub const SETTING_VT_ADDR: u32 = SHIM_VT_BASE + 0x1800;
pub const MEDIA_VT_ADDR: u32 = SHIM_VT_BASE + 0x1900;
pub const UTIL_VT_ADDR: u32 = SHIM_VT_BASE + 0x1A00;
pub const ZIP_VT_ADDR: u32 = SHIM_VT_BASE + 0x1B00;
pub const IMAGE_VT_ADDR: u32 = SHIM_VT_BASE + 0x2000;
pub const SURF_VT_ADDR: u32 = SHIM_VT_BASE + 0x2200;

/// Service singleton objects.
pub const G_SHELL_ADDR: u32 = SHIM_OBJ_BASE;
pub const G_FILEMGR_ADDR: u32 = SHIM_OBJ_BASE + 0x0200;
pub const FILE1: u32 = SHIM_OBJ_BASE + 0x0300;
pub const G_NETMGR_ADDR: u32 = SHIM_OBJ_BASE + 0x0400;
pub const G_TAPI_ADDR: u32 = SHIM_OBJ_BASE + 0x0500;
/// Applets use this callback record for their entire private state. Keep it
/// outside the singleton page so large records cannot overwrite services.
pub const CBK_OBJ: u32 = 0x0100_0000;
pub const CBK_OBJ_SIZE: u32 = 0x40000;
pub const DISPLAY_OBJ: u32 = SHIM_OBJ_BASE + 0x0C00;
pub const DLL_OBJ: u32 = SHIM_OBJ_BASE + 0x1000;
pub const G_BITMAP_ADDR: u32 = SHIM_OBJ_BASE + 0x1100;
pub const SETTING_OBJ: u32 = SHIM_OBJ_BASE + 0x1200;
pub const ZIP_OBJ: u32 = SHIM_OBJ_BASE + 0x1400;
pub const G_MEDIA_ADDR: u32 = SHIM_OBJ_BASE + 0x1300;

/// Raster limits.
pub const LAYER_MAX_W: u32 = 1024;
pub const LAYER_MAX_H: u32 = 1024;
pub const MAX_LAYERS: u32 = 6;

/// IImage / IBitmap object pools (inside the shim pool window).
///
/// Each IImage slot is 0x80 bytes: the entry sits at +0, its paired surface
/// at +0x40. IBitmap objects live in a separate pool and carry their
/// `IBitmap` header at +8..+40 (what `IBitmap::GetInfo` copies out).
pub const IMAGE_POOL_BASE: u32 = SHIM_POOL_BASE;
pub const IMAGE_SLOT_STRIDE: u32 = 0x80;
pub const IMAGE_SLOT_COUNT: usize = 64;
pub const IMAGE_SURF_OFF: u32 = 0x40;
pub const BITMAP_POOL_BASE: u32 = SHIM_POOL_BASE + 0x4000;
pub const BITMAP_SLOT_STRIDE: u32 = 0x40;
pub const BITMAP_SLOT_COUNT: usize = 64;

/// Decoded / created image pixel pool (separate from the layer arena so
/// loading many images can never wrap over the visible layers).
pub const IMG_PIXEL_BASE: u32 = 0x0220_0000;
pub const IMG_PIXEL_SIZE: u32 = 0x0060_0000;

/// Layer pixel arena (RGB565), shared by all layer buffers.
pub const LAYER_PIXEL_BASE: u32 = SHIM_PIXEL_BASE;
pub const LAYER_PIXEL_SIZE: u32 = 0x0060_0000;

/// Sentinel PC: guest calls return here so the host regains control.
pub const STOP_ADDRESS: u32 = BLOB_BASE + 0x000F_F000;

/// Default screen size when the applet declares a wide range.
pub const DEFAULT_SCREEN_W: u32 = 240;
pub const DEFAULT_SCREEN_H: u32 = 320;

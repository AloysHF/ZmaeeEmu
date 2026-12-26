# Architecture

ZmaeeEmu is a pure-Rust, high-level emulator for ZMAEE (掌盟互娱)
feature-phone `.app` applets. Most applets contain position-dependent ARM/Thumb
code. Some use position-independent MIPS16 code. The core maps the image, runs the guest CPU, and
reimplements the phone platform contract that the guest calls into — heap,
strings, timers, callbacks, files, display layers, images and input. The
desktop window, libretro core and EmulatorJS build are thin frontends over
the same machine.

## Workspace layout

```
crates/
├── zmaeeemu-core/           # Platform-independent emulator engine (library)
│   └── src/
│       ├── lib.rs           # Crate root, public re-exports, FRAME_MS (50 ms)
│       ├── format.rs        # .app header parsing/validation, screen selection
│       ├── mem.rs           # Checked sparse guest memory regions
│       ├── cpu.rs           # armv4t_emu wrapper, ARMv5TE completion, step loop
│       ├── mips16.rs        # MIPS16 interpreter and guest relocation
│       ├── consts.rs        # Memory map, object/vtable/pool addresses
│       ├── plat.rs          # Vtable slot layouts, trap mapping, slot names
│       ├── machine.rs       # Boot, dispatch, timers, input, frame loop
│       ├── heap.rs          # Guest malloc/free arena
│       ├── fs.rs            # Applet directory + save overlay filesystem
│       ├── gfx.rs           # Layer compositing, drawing, text, blits
│       ├── image.rs         # IImage/IBitmap pools and image decoding
│       └── cbk.rs           # CBK guest heap and resource-file factory
├── zmaeeemu/                # Standalone frontend (minifb window, binary zmaeeemu)
├── zmaeeemu-libretro/       # Libretro core (cdylib/staticlib named zmaeeemu)
│   ├── zmaeeemu_libretro.info
│   ├── android.json
│   └── src/
│       ├── lib.rs
│       ├── newlib.rs        # libnx/newlib shims (only with the `libnx` feature)
│       ├── switch_dirent.rs # newlib↔glibc dirent layout conversion
│       └── libretro/        # api.rs, callbacks.rs, constants.rs, logger.rs,
│                            # options.rs, types.rs
└── zmaeeemu-tools/          # zmaee_info, zmaee_disasm, zmaee_headless, zmaee_regress
```

The core has no dependency on a window system, audio device, RetroArch or
host paths beyond an applet file and a save directory. Frontends feed input,
advance the machine and read the RGB565 presentation surface.

## `.app` container and guest mapping

`format.rs` normalizes the header to 392 bytes. The guest image starts at
address zero with the payload at `0x188`. The loader checks the MIPS16 table
signature and relocation bounds before patching any guest pointers.

Screen size selection starts from the frontend override or a 240×320 default,
clamps against the applet's declared `[min, max]` width/height, and caps both
dimensions at 1024 pixels. See [Game File Formats](Game-File-Formats.md) for
the header table and resolution rules.

## Guest memory map

Regions are sparse checked buffers; an access that misses or crosses a region
returns an error instead of silently wrapping.

| Region | Base | Size | Purpose |
|---|---:|---:|---|
| Blob | `0x000000` | `0x100000` | `.app` header and payload mapped at file offsets |
| Stack | `0x100000` | `0x100000` | Guest stack growing down; initial SP `0x1FFE00` |
| Guest heap | `0x200000` | `0x600000` | `root.malloc`/`malloc_screen` arena |
| Shim | `0x800000` | `0x6B0000` | Root table, vtables, service data/objects, pools, layer pixels |
| Trampoline | `0xEB0000` | `0x80000` | One trap address per shim slot (`TRAMP_BASE + slot - SHIM_BASE`) |
| CBK record | `0x1000000` | `0x40000` | Callback state isolated from display and shell objects |
| CBK heap | `0x1100000` | `0x100000` | Guest-managed allocator region for CBK users |
| CBK stub | `0x1200000` | `0x1000` | ARM stub, allocator header, CBK file vtable/pool |
| CBK scratch | `0x1201000` | `0x1000000` | Scratch space behind the CBK heap |
| Image pixels | `0x2200000` | `0x600000` | Decoded/created image and bitmap pixel arena |

The root API table lives at `0x800000`; its entries point into the trampoline
window. Vtables live in the shim region (`SHELL_VT_ADDR`, `DISPLAY_VT_ADDR`,
`FILE_VT_ADDR`, `IMAGE_VT_ADDR`, `SURF_VT_ADDR`, `CBK_OBJ_VT_ADDR`, …), and
service objects are separate guest structures whose first word points at the
matching vtable. A trap is therefore identified by address alone:
`plat::trap_slot` maps it back to its shim slot, or `cbk::trap_off` maps the
CBK window to its file-factory operation.

The guest heap is a zero-initialised first-fit allocator so runs are
deterministic. The CBK region is separate: applets read the allocator pointer
from `CBK_OBJ + 0x4C` and run their own allocator over that header, so
`cbk::init` builds a valid guest-formatted heap, a callable resource-file
factory at the allocator's end-of-region word, and a small CBK file pool.

## Boot flow

1. `ZmaeeMachine::new` maps the applet, creates the guest filesystem, display,
   CPU and shim tables. `init_tables` fills the root table and every known
   vtable with traps, installs singleton objects, creates layer 0 (RGB565,
   cleared to white), fills the `0x154` callback context, and writes the CBK
   inline module path (`c:\<applet stem>.app`, which applets copy and rewrite
   to build companion `.zmr` resource names) and the empty work-directory
   string.
2. For ARM, `boot()` sets `SP = STACK_TOP - 0x200`, `R0 = &SIZE_SLOT`,
   `R1 = &API_SLOT`, `LR = trap(root.APPLET_REG_CALLBACK)` and the
   [selected entry](Game-File-Formats.md#payload-mapping) in `PC`,
   then runs with a 20-million-instruction budget.
3. The applet's entry stub records its instance size and populates the API
   vector (`handler` at `API_SLOT + 8`) and returns to the callback trap.
   `APPLET_REG_CALLBACK` re-enters the same stub with `LR` pointing at the event
   loop the applet registered through root `0x1184`, or at
   `root.ENTER_EVENT_LOOP`.
4. The event-loop trap runs the three-stage handshake:
   - stage 0 allocates the instance record and its API table from the guest
     heap, copies the API words and the applet filename into it, then calls
     `handler(this, APP_CMD_INIT=0, 0, context)` for standalone applets
   - stage 1 calls `handler(this, APP_CMD_RESUME=3, 0, 0)`
   - stage 2 yields back to the host.
5. Each `run_frame(elapsed_ms)` (50 ms, 20 fps) commits instruction-derived
   time, increments the frame counter, dispatches due timers, delivers queued
   input events to the handler, then re-enters the guest event loop for one
   idle cycle with an 8-million-instruction budget. The frontend then reads
   the presentation surface.

### Hosted components

Some packages expose five methods and return zero immediately from the
standalone handler. When all five pointers target guest code and the ARM
or MIPS16 return stub matches, the machine calls the configuration method
at API offset `+16` with a 100-byte callback table and a guest directory.
It sends initialization, resume and input to the dispatch method at
`+12`. Regular applets still receive events through `+8`.

The component host supplies display and UI callbacks. It reads the
compiled window layout from guest memory, renders labels and soft keys
and calls guest code to measure and paint custom list rows. The guest
forwards key masks to the UI service for focus changes and popup menus.
Layout, colours and input handling are approximate. Only the initial
window is supported. Additional dialogs and unsupported services are
recorded as diagnostics. No account, network or billing session is created.

## CPU and callbacks

`cpu.rs` wraps the `armv4t_emu` interpreter and pre-decodes the ARMv5TE
instructions applets use (interworking branches, CLZ, DSP multiplies,
doubleword transfers), forwarding the remaining instruction stream to the
crate. Malformed or unsupported encodings become a fault instead of an
unreachable state, and an instructions budget bounds runaway guest code.

`mips16.rs` handles a subset of little-endian MIPS16, including extended
immediates, compact registers and delayed register jumps. Boot and callbacks
use the same service dispatcher with arguments in `a0–a3`, stack arguments
starting at `sp + 16`, results in `v0/v1` and the return address in `ra`.
Unsupported instructions log the opcode and fault the call.

ARM shell slot `0x58` takes a filename, a method table size in bytes and
an output pointer. The loader runs the guest registration code in a
separate CPU for up to 4,096 instructions. It validates the object size
and exported addresses, runs the initializer at table offset `0x08`
when present and restores the caller's registers. The machine caches
the initialized object for subsequent requests of the same size.

The shell can register a guest MIPS16 global library through slots `0x68`
(query) and `0x6C` (load). The guest filesystem supplies a container, which
is relocated into the guest heap. A separate register bank runs its entry
for up to 4,096 instructions to obtain an object size and method table.
The machine caches the guest object after validating its methods. No native
host loader is involved.

ARM guest calls use the platform convention: `R0 = this`, `R1 = event/arg1`,
`R2/R3 = args`, `R4 = this`; the event loop enters ARM or Thumb according to
the target address and returns to a stop sentinel. `call_guest` saves the
caller's SP/CPSR, sets `LR = STOP_ADDRESS`, runs until the sentinel with the
given budget, then restores SP and CPSR even after a fault so one failed
callback cannot corrupt the next event. A call that does not reach the
sentinel increments the guest-call failure count and is logged.

The stop sentinel is `0x000FF000` inside the blob region. Guest execution
also stops if the PC is below the payload entry (`< 0x188`, inside the header)
or outside mapped memory; both leave a stop reason for diagnostics.

Boot has a 20M instruction budget. Startup and root timer callbacks have
24M. Input and shell timer callbacks have 64M because a scene change can
synchronously decode several images. Each idle event-loop re-entry has 8M. Service traps cost 32 cycles. The guest clock is
`tick_ms + frame_cycles / 10_000`: frame elapsed time plus one millisecond per
10,000 executed instructions (10 MIPS), so busy-waiting applets observe time
passing.

## Service dispatch

`machine.rs` dispatches by slot offset:

- **Root table** (`zmaeeemu_core::plat::root`) — memory (`malloc`, `free`,
  `memcmp`, `memcpy`, `memmove`, `memset`), string helpers (`str_assign`,
  `strcmp`, `strncmp`, `str_ctor`/`strcpy`, `strncpy`, `strncat`, `strlen`,
  `strchr`, `strpbrk`, `strstr`,
  `wcslen`) with support for both platform string objects and raw C strings,
  UTF-8↔UCS-2 conversion honouring source/limit lengths, `sprintf` over counted
  ARM argument records or a MIPS O32 word list with aligned doubles, `atoi`/`atof`, floating-point math, RNG,
  repeating timers, callback record lookup (`0x154`), event-loop registration
  (`0x1184`) and the event-loop callback itself (`0x118C`/`0x1180`).
- **Shell** — add/release, `CreateInstance` for file manager, network,
  display, TAPI, settings and media classes, device info, directory string
  queries, tick count, `GetApplet`, guest library loading, extended library
  stubs, shell timers and cancellation.
  The archive class (`0x0100000F`) exposes a shared object with AddRef and
  Release. Archive operations are unimplemented and report an error.
  Unsupported classes clear the output pointer and return an error.
- **Display** — layer creation/extraction (`CreateLayer`, `CreateLayerExt`,
  `FreeLayer`, `GetLayerInfo`, `SetActiveLayer`, `SetLayerPosition`), `Update`
  and `UpdateEx`, clip rectangle and transparency colour, text measurement
  and drawing, font metrics, fills, lines, rectangles, pixels, `DrawImage` /
  `DrawBitmap` / `DrawBitmapEx` / `DrawBitmapFrame`, `BitBlt`, `Flatten`, `StretchBlt`,
  `DrawImageExt`, `CreateBitmap`, `LoadBitmap`, `CreateImage`, and `Refresh`.
- **FileManager / IFile** — open, lookup/info, enumeration, mkdir, exists, drive queries
  and free-space queries through the guest filesystem; `IFile` exposes
  add/release, read, write, seek and tell with independent handle cursors.
- **IImage / IBitmap / Surface** — `IImage.SetData` accepts a resource name or
  inline encoded bytes; `Decode` builds an `IBitmap`; width, height and type
  queries read the decoded record; `IBitmap` exposes info, transparency
  colour and release; the paired surface facade exposes the same 32-byte
  header.
- **CBK file factory** — a separate trap window implements the open/read/
  write/seek/size calls applets make on the callable allocator word.

Unimplemented slots are not silently ignored: they are recorded in
`unknown_slots` with hit counts, listed by name through `plat::slot_name`, and
return a neutral value so the guest can continue. `zmaee_regress --slots`
prints the busiest slots per applet.

## Display and text

Layer descriptors live in guest memory at `DISPLAY_OBJ + 36 + 52 * index`,
with 16 slots; layers are created in the shared layer-pixel arena up to
1024×1024 each. Format 1 stores RGB565 (2 bytes per pixel), other formats
store ARGB8888 (4 bytes per pixel; a zero alpha byte is skipped). Layer 0 is
the white base layer. Drawing targets the active layer and respects the clip
rectangle stored on that layer. Each layer slot retains its transparency
key when an applet replaces its pixel buffer. `SetLayerPosition` moves the
specified layer independently of the active drawing target.

`BitBlt` accepts a 32-byte bitmap descriptor with a guest pixel pointer.
The core reads the requested source rectangle before writing the destination,
so a layer buffer can also serve as the source. Quarter turns and diagonal
reflections exchange width and height. For an indexed bitmap the colour key
selects a palette index, so two entries with identical RGB values can have
different transparency.

`Flatten` (display slot `0xB0`) composites a list of layers into the active
guest buffer, respecting their positions, transparent pixels and colour keys.
The guest can rotate, scale or copy the resulting buffer before presentation.

`Update` composites layer indices 0–3 over a rectangle. `UpdateEx` reads up
to four layer IDs from a guest array and paints them in guest order over the
supplied rectangle. The presentation surface is persistent across frames:
before the first explicit update the core composites all four base layers
directly, and afterwards only painted regions change, preserving pixels
outside the dirty rectangle.

Text is UCS-2 until the supplied length or the first NUL; CR/LF are ignored
within a single line. Glyphs come from the embedded `unifont` 16-pixel face.
`MeasureString` returns the summed glyph advances and line height through
guest out pointers; `DrawText` uses the same metrics. Font selection and
custom-font registration share the built-in face (`GetFontWidth` is
`font_size / 4`).

Image draws crop a source rectangle, then scale with nearest-neighbour
sampling into the active layer; the low three bits of the mode select the
firmware D4 transform (mirror/rotate). Alpha pixels blend against the layer;
RGB565 magenta is treated as a transparent key.

## Images and bitmaps

`image.rs` keeps `ImageRec` state host-side and writes guest-visible
structures into shim pools: 64 `IImage` entries (each 0x80 bytes, paired
surface at `+0x40`) and 64 `IBitmap` entries (each 0x40 bytes). Decoded RGBA
pixels allocate from the image pixel arena.

`IImage.SetData(this, mode, ptr, len)` detects inline data by magic bytes; a
path form resolves through the guest filesystem. Accepted formats are PNG,
JPEG, GIF, BMP and the platform `ZMBM` bitmap (`.zbmp`, with the colour-format
table `[1, 2, 4, 4, 4]` bytes per pixel and optional palette). Decoding performs
format-specific transparency-key lookup and returns RGBA; `Decode` fills an
`IBitmap` header and palette/pixel pointers for the guest.

## Guest filesystem and saves

`fs.rs` separates read-only applet resources from writable saves:

- Guest paths are normalised (`\` → `/`, leading `./` removed). Colons, NUL
  and `..` components are rejected; symlinks in the save path are refused.
- A leading-dot literal (for example `.txt`) expands with the applet file
  stem.
- Directory enumeration snapshots immediate children of the requested
  directory in the save overlay, applet directory and shared data directory.
  It returns duplicate names once, preferring saves. Slots `0x24`, `0x28`
  and `0x2C` start, advance and close the enumeration. An exhausted cursor
  returns `0xFFFFFFFF`.
- Writes always target the save directory, keyed by relative path. Writes to
  one open file propagate to other handles on the same save path.
- Reads prefer an existing save file, then look in the applet directory, the
  platform root directory, and the platform `data/` directory. Shallow
  case-insensitive searches cover the applet directory, its resource
  subdirectories and `app_list`; a trailing `res/...` path fragment is tried
  relative to the applet directory as a last resort.
- There are 16 concurrent file handles with independent positions and
  reference counts. A read-only/update open reports a missing save as a null
  handle (mode 1 returns null) instead of an empty file.
- Dropping the machine or calling `flush_saves` closes handles and writes
  dirty CBK files to the save directory. Original applet files are never
  modified.

The default save location is the platform temporary directory under
`zmaeeemu-saves/<applet-id>/`; frontends can supply an explicit directory.

## Input and timing

Keys use the MTK key codes delivered as `APP_CMD_KEY_DOWN` (5) and
`APP_CMD_KEY_UP` (6). Pointer samples are converted to edge events:
`TouchDown` (9) on first contact, `TouchMove` (11) while the pressed position
changes, and `TouchUp` (10) at the last position. Coordinates are clamped to
the guest raster; repeated identical samples emit nothing; key events queued
on a frame are delivered before pointer events.

Shell single-shot timers (one earliest due timer per frame tick) and up to
eight root timers run on the same guest clock. Root timers normally take
`(delay, id, function)` and repeat. If the second argument points into
applet or library code and the third is null or a heap data pointer,
the timer fires once with its slot in R0 and user data in R1. The guest
can re-arm it inside the callback.

## Frontends and tools

- **Standalone** (`zmaeeemu`) — minifb window scaled 1/2/4/8×, keyboard and
  physical gamepad (RetroPad layout) mapping, left mouse button as touch,
  optional headless frame limit and PNG screenshot. No audio.
- **Libretro** (`zmaeeemu-libretro`) — RGB565 output, dynamic geometry and
  20 fps timing, unified RetroPad layout (analog sticks, L and the L3 number
  layer) + keyboard + pointer-port 0 input, reset (flush
  saves and reboot), frontend save directory resolved as
  `zmaeeemu/<applet-id>/`, and one core option (`zmaeeemu_debug_logging`).
  The content path is required because resources are file-backed. Save states,
  cheats, memory exposure and audio are not provided.
- **EmulatorJS** — a nightly Emscripten staticlib build linked into the
  EmulatorJS RetroArch fork; see [EmulatorJS Core](EmulatorJS-Core.md).
- **Tools** — `zmaee_info` prints header metadata; `zmaee_disasm` prints ARM
  instructions at guest addresses; `zmaee_headless` boots, replays key/touch
  scripts and captures screenshots; `zmaee_regress` runs a directory of
  applets with strict/mode reporting, per-applet save subdirectories and
  optional screenshots or slot statistics.

## Known limitations

- Several applets still show incomplete rendering, text spacing/overlap,
  corrupted image tiles or stuck loading screens; compatibility varies by
  title.
- Multi-line text layout, custom fonts, and parts of the extended display and
  system-service surface remain incomplete.
- No audio output and no save-state serialization.
- Cross-platform packages other than the Windows x64 verification runs need
  on-device testing. See [RetroArch Core](RetroArch-Core.md) and the
  platform-specific guides.

# Architecture

| Crate | Responsibility |
|---|---|
| `zmaeeemu-core` | Applet mapping, ARM/Thumb execution, platform services, event delivery and frame composition |
| `zmaeeemu` | Desktop window, keyboard and mouse input, frame pacing and screenshot capture |
| `zmaeeemu-libretro` | Libretro ABI, RetroPad, keyboard and pointer input and RGB565 video callback |
| `zmaeeemu-tools` | Package inspection, disassembly, scripted input and batch regression runs |

The runner maps the applet at its file offsets and enters guest code at `0x188`. The boot handshake sets up an applet instance and locates its event handler. Guest calls into platform vtables trap into Rust, where services update guest memory, resolve resources or draw into guest layers. The host advances the same machine through `run_frame` in desktop, libretro and headless use.

The ARMv4T interpreter is extended with ARMv5TE interworking, CLZ, DSP multiplies and doubleword transfers. An invalid doubleword transfer stops the current guest call and logs its opcode and address. The regression runner reports guest call failures separately from handler registration.

The root memory move at `0x058` preserves overlapping source ranges and returns the destination address. UTF-8 and UCS-2 conversion honours source length, reserves space for the terminator and writes only whole characters.

The root-table formatter at `0x06c` reads the argument count from the first word of its guest argument block. Each following argument occupies eight bytes. The string lookup at `0x0a4` returns a pointer inside the input string for the first byte found in the supplied set.

## Runtime services

Root slot `0x154` resolves the applet's callback record. An applet that installs a display or an embedded allocator in its own instance must get that same instance back. Other runtimes use the separate service record. An ARM or Thumb callback starts in the instruction set selected by its address. The dispatcher restores the stack pointer and processor status after each callback, including on faults. Startup and timer callbacks have a budget of 24 million emulated cycles per call. Input callbacks can use 64 million because scene changes can decode multiple images synchronously. A service trap costs 32 cycles.

`MeasureString` counts UCS-2 glyph advances up to the supplied length or the first NUL and writes width and line height through guest pointers. Font indices share the built-in 16-pixel face. `DrawText` uses the same metrics for alignment. CR and LF are skipped within a single line. Custom fonts and multi-line layout remain incomplete.

`Update` combines layers 0 through 3. `UpdateEx` applies up to four layer IDs in guest order to the supplied rectangle. The host keeps this presentation across frames, including pixels outside the dirty rectangle. Before the first explicit update it can composite live layers directly.

The shell clears the output pointer and returns an error for unavailable classes. Extended library requests for the system interface use a guest object with a trapped vtable. Its unimplemented methods appear in the unknown-slot counters. No host DLL is loaded and the extension does not perform purchases.

The file manager and callback file objects use a writable overlay. The file manager supports 16 simultaneous handles with independent cursors and reference counts. Read-only opens of missing files return a null handle. An existing save takes priority over the original resource. Both APIs flush outstanding changes when the machine is dropped. Parent traversal and embedded drive prefixes are rejected. The platform directory can still be read for shared resources, so run trusted applications only.

A pointer sample starts a contact, moves an existing contact or lifts it at the last reported position. Screen coordinates are clamped to the guest raster. Idle samples produce no duplicate events.

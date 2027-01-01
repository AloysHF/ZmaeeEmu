# ZmaeeEmu — 掌盟互娱 / 掌盟平台（ZMAEE）应用模拟器（A ZMAEE application emulator written in Rust）

<p align="center">
  <img src="res/logo-banner.png" alt="ZmaeeEmu" width="600">
</p>

<p align="center">
  <a href="https://aloyshf.github.io/ZmaeeEmu/"><img src="https://img.shields.io/badge/Website-ZmaeeEmu-1E88E5?logo=githubpages&logoColor=white" alt="Website"></a>
  <a href="https://github.com/AloysHF/ZmaeeEmu/actions/workflows/ci.yml"><img src="https://github.com/AloysHF/ZmaeeEmu/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://git.libretro.com/libretro/zmaeeemu/-/pipelines"><img src="https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fgit.libretro.com%2Fapi%2Fv4%2Fprojects%2Flibretro%252Fzmaeeemu%2Fpipelines%3Fref%3Dmaster%26per_page%3D1&query=%24%5B0%5D.status&label=Pipeline%20Status&logo=gitlab&cacheSeconds=300" alt="Gitlab Pipeline Status"></a>
  <a href="https://github.com/AloysHF/ZmaeeEmu/releases/latest"><img src="https://img.shields.io/github/v/release/AloysHF/ZmaeeEmu" alt="Release"></a>
  <a href="https://github.com/AloysHF/ZmaeeEmu/releases"><img src="https://img.shields.io/github/downloads/AloysHF/ZmaeeEmu/total" alt="Downloads"></a>
  <a href="https://sonarcloud.io/dashboard?id=AloysHF_ZmaeeEmu"><img src="https://sonarcloud.io/api/project_badges/measure?project=AloysHF_ZmaeeEmu&metric=alert_status" alt="Quality Gate Status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-BSD%203--Clause-blue.svg" alt="License: BSD 3-Clause"></a>
  <a href="https://discord.gg/E4SQjXUkZy"><img src="https://img.shields.io/badge/Discord-Join%20Us-5865F2?logo=discord&logoColor=white" alt="Discord"></a>
  <a href="https://qm.qq.com/q/LAO7DKAWUC"><img src="https://img.shields.io/badge/QQ%E7%BE%A4-Join%20Us-12B7F5?logo=tencent-qq&logoColor=white" alt="QQ Group"></a>
</p>

ZmaeeEmu is a Rust emulator for ZMAEE (掌盟互娱 / 掌盟平台) feature-phone `.app`
applications. An applet is native ARM/Thumb machine code inside a 392-byte
(`0x188`) header container, shipped with companion resource directories
(`res/`, `data/`, resource packs and bitmap/icon files). ZmaeeEmu maps the
applet at its file offsets, executes it through a pure-Rust ARM core, and
bridges the phone platform services it calls through the platform API table
and service vtables: guest memory, string and math helpers, timers and
callbacks, a save-overlaying guest filesystem, layered RGB565 display,
image decoding and keypad/touch input. The same machine drives the standalone
window, the RetroArch libretro core and the EmulatorJS browser bundle.

ZmaeeEmu uses the `zmaeeemu` command, crate and libretro core identifiers.

## Status

> **Experimental (version 0.1.0).** In the 25-applet validation corpus every
> applet registers its event handler and finishes the 30-frame idle, 75-frame
> key and 240-frame extended-key scripted runs with zero guest-call failures.
> Compatibility is still incomplete: rendering, text layout and resource issues
> remain on several titles, and audio and save states are not implemented.
> See [Game Compatibility](docs/Game-Compatibility.md) for per-title
> observations and the exact test scripts.

## Features

### Implemented

- **`.app` container parsing** — 392-byte header validation, applet metadata,
  declared screen range, and a position-dependent payload mapped so guest
  addresses equal file offsets (`0x188` entry point). The original header is
  retained in guest memory.
- **ARM/Thumb execution** — pure-Rust ARM core (`armv4t_emu`) extended with
  ARMv5TE completion in `cpu.rs` (interworking branches, CLZ, DSP multiplies,
  doubleword transfers). Guest callbacks start in the instruction set selected
  by their target address, restore SP/status after each call, and stop cleanly
  on faults or exhausted instruction budgets.
- **Platform service bridge** — root API table at `0x800000` and vtable traps
  for Shell, FileManager/IFile, Display, IImage/IBitmap, Surface and CBK
  resources. Covers the guest heap, UTF-8/UCS-2 conversion, string-object and
  C-string operations, `sprintf`, number parsing, floating-point math, RNG,
  one-shot and repeating timers, callback records, display layers, text,
  blits and image decoding. Unknown slots are recorded and counted; no host
  DLL is loaded.
- **Display and text** — RGB565 presentation over guest-resident layers (16
  layer slots), `Update`/`UpdateEx` region compositing with guest-selected
  layer order, rect/line/pixel/fill operations, clipping, embedded 16-pixel
  Unicode glyphs for UCS-2 text, string measurement, and scaled or
  source-cropped RGBA blits with D4-style mirror/rotate transforms.
- **Image and bitmap services** — `IImage.SetData` accepts a resource filename
  resolved through the guest filesystem or inline encoded bytes; PNG, JPEG,
  GIF, BMP and `ZMBM`/`.zbmp` decoding populates guest-visible `IBitmap`
  headers and pixel buffers in 64-entry object pools. `CreateBitmap` and
  `LoadBitmap` round out the drawing path.
- **Guest filesystem and saves** — reads resolve against the applet directory,
  the shared platform root and its `data/` tree with shallow case-insensitive
  fallback; writes land only in a save overlay (an explicit save directory or
  the platform temporary directory). Independent handles and cursors, save
  priority over read-only resources, and flushing on drop or reset.
- **CBK resources** — `create_cbk` provides the service object with its
  guest-formatted heap and resource-file factory used by applets that open
  companion resource packs (`.zmr`) named after the applet module path.
- **Input and timing** — MTK key events and touch press/drag/release edge
  generation clamped to the guest screen; 50 ms frame pacing (20 fps); a guest
  clock driven by elapsed frame time plus executed instructions.
- **Frontends** — standalone desktop window (minifb, keyboard with
  `--remap GUEST_KEY:KEY` key remapping, mouse-as-touch, optional
  `--virtual-keypad` dock, PNG screenshot), libretro core (RGB565 video,
  RetroPad/keyboard/pointer input, `Virtual Keypad` core option, reset,
  frontend save directory, debug-log core option), and an EmulatorJS
  WebAssembly bundle build script.
- **Tooling** — `zmaee_info`, `zmaee_disasm`, `zmaee_headless` and
  `zmaee_regress`, with deterministic key/touch scripts, screenshots, slot
  statistics and strict failure modes.

### Planned (Roadmap)

- **Application compatibility** — remaining rendering, text layout and resource
  issues across the applet corpus
- **Broader platform services** — additional display, image and system-service
  semantics
- **Audio** — not implemented; the core reports no audio output
- **Save states** — libretro serialization is currently unavailable

## Usage

### Standalone Mode

Download a release binary or run from source:

```bash
cargo run --release -p zmaeeemu -- path/to/game.app
```

Running `zmaeeemu` without any arguments opens a GUI launcher (pick a `.app`
game or drag it in; preview and copy the equivalent command line, and add extra
CLI arguments via a picker with completions and live validation). Passing any
argument keeps the command-line behaviour unchanged.

The applet and its companion files must keep their original directory layout.
See the [Standalone Emulator](docs/Standalone-Emulator.md) guide for all
command-line options, key mappings, save directories, headless runs and the
tool binaries.

### RetroArch Mode

```bash
cargo build --release -p zmaeeemu-libretro
```

The build produces `target/release/zmaeeemu.dll` (`libzmaeeemu.so` on Linux,
`libzmaeeemu.dylib` on macOS). Rename it to `zmaeeemu_libretro.<ext>`, copy it
into RetroArch's `cores/` directory and place
`crates/zmaeeemu-libretro/zmaeeemu_libretro.info` in `info/`. Load an
unpacked `.app` from its own directory so companion resources resolve.

See the [RetroArch Core](docs/RetroArch-Core.md) guide for platform coverage,
controls, core options and limitations.

### Browser Mode (EmulatorJS)

```bash
cargo +nightly build -p zmaeeemu-libretro \
  --target wasm32-unknown-emscripten --profile wasm-release \
  -Zbuild-std=std,panic_abort
scripts/build-emulatorjs-core.sh
```

The result is `out/zmaeeemu-emulatorjs.zip`. See
[EmulatorJS Core](docs/EmulatorJS-Core.md) for requirements, bundle layout
and hosting notes. The project site (`site/`) contains the landing page with
the compatibility gallery and `site/play.html`, a browser play page that loads
the EmulatorJS runtime and core staged under `data/` and runs a local ZIP or
`.app` file.

## Building

Requires [Rust](https://www.rust-lang.org/tools/install) (stable). Linux desktop
builds also need the X11, Wayland and XKB development libraries
(`libx11-dev libxkbcommon-dev libwayland-dev` on Debian/Ubuntu). The workspace
uses edition 2021. A bare `cargo build` builds the libretro core (the default
member), so cross-target buildbot jobs do not need desktop GUI libraries.

### Standalone Mode

```bash
cargo build -p zmaeeemu --release
cargo run -p zmaeeemu --release -- path/to/game.app
```

### Libretro Core (for RetroArch)

```bash
cargo build -p zmaeeemu-libretro --release
```

For Android cross-compilation, see [Android Libretro Core](docs/Android-Libretro-Core.md).
For iOS, see [iOS Libretro Core](docs/iOS-Libretro-Core.md).
For Nintendo Switch, see [Switch Libretro Core](docs/Switch-Libretro-Core.md).

## Architecture

```
crates/
├── zmaeeemu-core/           # Platform-independent emulator engine (library)
│   └── src/
│       ├── lib.rs           # Crate root, re-exports and frame pacing constant
│       ├── format.rs        # .app header parsing, validation and screen selection
│       ├── mem.rs           # Checked sparse guest memory regions
│       ├── cpu.rs           # ARM/Thumb wrapper and ARMv5TE completion
│       ├── consts.rs        # Guest memory map and service object addresses
│       ├── plat.rs          # Root table / vtable layouts, trap mapping, slot names
│       ├── machine.rs       # Boot handshake, service dispatch, timers, input, frames
│       ├── heap.rs          # Guest malloc/free arena
│       ├── fs.rs            # Applet directory + save overlay filesystem
│       ├── gfx.rs           # Layer compositing, RGB565 drawing, text, blits
│       ├── image.rs         # IImage/IBitmap decoding and object pools
│       └── cbk.rs           # CBK guest heap and resource-file factory
├── zmaeeemu/                # Standalone desktop frontend (binary: zmaeeemu)
│   └── src/main.rs          # Window, keyboard/mouse input, CLI, screenshots
├── zmaeeemu-libretro/       # Libretro core (cdylib/staticlib → zmaeeemu_libretro)
│   ├── zmaeeemu_libretro.info
│   ├── android.json
│   └── src/
│       ├── lib.rs           # Crate root
│       ├── newlib.rs        # Switch 1 libnx/newlib shims (only with `libnx` feature)
│       ├── switch_dirent.rs # newlib↔glibc dirent translation
│       └── libretro/        # api.rs, callbacks.rs, constants.rs, logger.rs,
│                            # options.rs, types.rs
└── zmaeeemu-tools/          # Diagnostics and regression binaries
    └── src/
        ├── lib.rs           # Shared scripted key/touch input parser
        └── bin/
            ├── zmaee_info.rs
            ├── zmaee_disasm.rs
            ├── zmaee_headless.rs
            └── zmaee_regress.rs
```

See [Architecture](docs/architecture.md) for implementation details.

## Controls

Apps expect a feature-phone keypad and a touchscreen. The standalone frontend
maps keyboard keys, a physical gamepad and the mouse; the libretro core maps
the same RetroPad layout, keyboard and pointer devices.

| Phone control | Standalone keyboard | Gamepad / RetroPad |
| --- | --- | --- |
| Direction pad | Arrow keys | D-pad, left/right sticks |
| OK / centre key | `Enter` | `Start` |
| Left soft key | `X` | `A` |
| Right soft key | `Z` | `B` |
| `*` | `S` | `X` |
| `#` | `A` | `Y` |
| Call key | `Q` | `L` |
| Digits `0`–`9` | `0`–`9` | Hold `L3` + D-pad/sticks (1–4), A/B/X/Y (5–8), Start (9), L (0) |
| Touchscreen | Hold left mouse button and drag | Pointer device (port 0), normalized coordinates |

`L3` (left stick click) is a pure modifier: while held the normal pad keys are
suppressed and the chords type the numeric keypad; `L3` alone sends nothing.
`R`, `Select`, `L2`, `R2` and `R3` are unused. `W` and `RightShift` are unused
on the keyboard. Every guest key has exactly one keyboard key and one RetroPad
button or chord, with no aliases.

The libretro core polls the same keyboard layout as the standalone window
through `RETRO_DEVICE_KEYBOARD` and uses the same RetroPad layout. RetroArch's
default keyboard-to-RetroPad bindings (`X`→A, `Z`→B, `S`→X, `A`→Y, `Q`→L,
`Enter`→Start, arrows→D-pad) produce the same guest keys as the direct
keyboard table, so both routes agree and one physical key never presses two
guest keys. Enable **Game Focus** in RetroArch so keyboard input reaches the
core without triggering frontend hotkeys.

The standalone window draws a clickable 20-key phone keypad around the game
with `--virtual-keypad` (a dock below in portrait, side rails in landscape);
the libretro core exposes the same keypad through the `Virtual Keypad` core
option, following the host display orientation reported by the frontend, and
lets the pointer click its buttons. The
standalone window also accepts repeatable `--remap GUEST_KEY:KEY` entries (for
example `--remap enter:f1`) to rebind guest keys; guest key names are
`0`–`9`, `q`, `e`, `enter`, `left`, `right`, `up`, `down`, `call`, `n` (`*`)
and `m` (`#`).

## Game Compatibility

See [Game Compatibility](docs/Game-Compatibility.md) for the verification
criteria, per-title observations with screenshots, and the scripted runs used
to reproduce them.

## Documentation

- [Architecture](docs/architecture.md)
- [ZMAEE Application Format](docs/Game-File-Formats.md)
- [Game Compatibility](docs/Game-Compatibility.md)
- [Standalone Emulator](docs/Standalone-Emulator.md)
- [RetroArch Core](docs/RetroArch-Core.md)
- [Android Libretro Core](docs/Android-Libretro-Core.md)
- [iOS Libretro Core](docs/iOS-Libretro-Core.md)
- [Switch Libretro Core](docs/Switch-Libretro-Core.md)
- [EmulatorJS Core](docs/EmulatorJS-Core.md)
- [Release Process](docs/Release-Process.md)
- [Contributing](docs/CONTRIBUTING.md)

## Testing

Run the workspace tests:

```bash
cargo test --workspace
```

A pre-commit hook installed by `cargo-husky` runs `cargo fmt` and
`cargo clippy -D warnings` when the workspace builds. Game files are not
included. Supply legally obtained `.app` applets and their companion files
separately; never commit game packages, extracted assets, save data or logs.

## Contributing

Contributions are welcome — bug fixes, compatibility testing, platform
services, documentation and tooling. See
[CONTRIBUTING.md](docs/CONTRIBUTING.md) for the workspace checks, scripted
reproducers and code conventions.

## License

This project is licensed under the [BSD 3-Clause License](LICENSE).

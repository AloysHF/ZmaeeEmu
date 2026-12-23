# RetroArch Core

ZmaeeEmu builds as a libretro core (`zmaeeemu_libretro`) that runs the same
machine as the standalone emulator. This guide covers supported platforms,
installation, content loading, input, options and current limitations.

## Supported platforms

| Platform | Architectures | Status |
|---|---|---|
| Windows | x86_64 | Tested with RetroArch 1.22.2 |
| Windows | i686 | CI package (libretro only) |
| Linux | x86_64, aarch64 | CI package |
| Linux | i686 | CI package (libretro only) |
| Linux | armv7 (armhf, glibc ≥ 2.17) | CI package |
| macOS | x86_64, aarch64 | CI package |
| Android | arm64-v8a, armeabi-v7a, x86, x86_64 | CI package; see [Android Libretro Core](Android-Libretro-Core.md) |
| iOS | arm64, x86_64, arm64 simulator | CI package; see [iOS Libretro Core](iOS-Libretro-Core.md) |
| webOS | armv7 | CI package |
| Switch 1 / Switch 2 | aarch64 | CI experimental; see [Switch Libretro Core](Switch-Libretro-Core.md) |
| PS Vita | armv7 | CI experimental; see [PS Vita Libretro Core](PSV-Libretro-Core.md) |
| Browser (EmulatorJS) | wasm32-emscripten | CI bundle; see [EmulatorJS Core](EmulatorJS-Core.md) |

Only the Windows x64 core has been verified in RetroArch so far. Cross-platform
packages are built by CI and need on-device verification.

## Installation

Build the core:

```bash
cargo build --release -p zmaeeemu-libretro
```

Cargo names the library after the libretro package's target, so the directory
`target/release/` contains:

| Host | Build output | File in RetroArch `cores/` |
|---|---|---|
| Windows | `zmaeeemu.dll` | `zmaeeemu_libretro.dll` |
| Linux | `libzmaeeemu.so` | `zmaeeemu_libretro.so` |
| macOS | `libzmaeeemu.dylib` | `zmaeeemu_libretro.dylib` |

Rename the library to `zmaeeemu_libretro.<ext>` and copy it into RetroArch's
`cores/` directory. Copy
`crates/zmaeeemu-libretro/zmaeeemu_libretro.info` into RetroArch's `info/`
directory. The core appears as **ZMAEE (ZmaeeEmu)**.

## Loading applications

Use **Load Content** to select an `.app` file inside its unpacked directory.
The core requires a real file path (`need_fullpath = true`) and does not
extract archives (`block_extract = false`): applets resolve sibling resources
and shared platform trees relative to that path, so keep `res/`, resource
packs and the platform `data/` layout in place. A bare `.app` copied away from
its companion files may boot but fail to load images, fonts or data.

Load failures are reported through RetroArch's message callback
(`RETRO_ENVIRONMENT_SET_MESSAGE`) and the log.

## Supported features

- **Video** — RGB565 frames at the applet's active screen size (default
  240×320, declared range clamped up to 1024×1024), with matching
  `base_width`/`base_height`, aspect ratio and a 20 fps timing rate
  (`FRAME_MS = 50`). The video callback receives the presented frame with
  stride `width * 2` bytes, including the same bytes as the headless runner.
  With `Virtual Keypad` enabled the presented canvas grows to fit the keypad
  (a dock below in portrait, side rails in landscape) and geometry is updated
  through `SET_GEOMETRY`.
- **Input** — RetroPad port 0, keyboard (`RETRO_DEVICE_KEYBOARD`) and pointer
  device port 0; input descriptors are registered for the RetroPad layout and
  pointer/keypad input.
- **Reset** — flushes pending saves and boots a fresh machine with the same
  screen size, save directory and debug-log setting.
- **Saves** — guest file writes are stored under
  `<frontend save directory>/zmaeeemu/<applet-id>/` when the frontend provides
  a save directory, otherwise under the platform temporary directory. See
  [Game File Formats](Game-File-Formats.md#save-data).
- **Core options** — `CPU/HLE Debug Logging` (`zmaeeemu_debug_logging`:
  `disabled` default, `enabled`) controls guest service tracing; `Virtual
  Keypad` (`zmaeeemu_virtual_keypad`: `disabled` default, `enabled`) draws
  the clickable 20-key phone keypad around the guest screen — a dock below in
  portrait, or side rails flanking the centred game in landscape, following
  the host display orientation reported by the frontend.
- **Input polling** — changes between frames generate key down/up and touch
  down/move/up events; held keys are released when no longer reported.

Not implemented in the core:

- **Audio** — no audio callbacks are produced; `sample_rate` is `0.0`.
- **Save states** — `savestate = false`; `retro_serialize_size` returns `0`
  and serialize/unserialize return `false`.
- **Cheats and memory exposure** — `cheats = false`,
  `memory_descriptors = false`, memory accessors return null/0.
- **Display filters** — no display filters.

## Controls

### RetroPad

| RetroPad input | Guest key |
|---|---|
| D-pad, left/right sticks | Up / Down / Left / Right |
| Start | OK / centre key (MTK 25) |
| A | Left soft key (MTK 10) |
| B | Right soft key (MTK 11) |
| X | `*` (MTK 20) |
| Y | `#` (MTK 21) |
| L | Call key (MTK 17) |
| Hold L3 + D-pad/sticks | Digits 1–4 (up, down, left, right) |
| Hold L3 + A/B/X/Y | Digits 5 / 6 / 7 / 8 |
| Hold L3 + Start | Digit 9 |
| Hold L3 + L | Digit 0 |

`L3` is a pure modifier: while held the normal pad keys are suppressed and the
chords type the numeric keypad; `L3` alone sends nothing. `R`, `Select`, `L2`
and `R2` are unused, and every guest key has exactly one pad button or chord
with no aliases. The input descriptors registered with the frontend expose
the same layout.

### Keyboard

Keyboard input is polled through `RETRO_DEVICE_KEYBOARD` and mirrors the
standalone keyboard layout:

| Keyboard | Guest key |
|---|---|
| `0`–`9` | Digits 0–9 |
| Arrow keys | Direction keys |
| `Enter` | OK / centre key (MTK 25) |
| `X` | Left soft key (MTK 10) |
| `Z` | Right soft key (MTK 11) |
| `S` | `*` (MTK 20) |
| `A` | `#` (MTK 21) |
| `Q` | Call key (MTK 17) |

`W` and `RightShift` are unused, and every guest key has exactly one physical
key with no aliases. RetroPad and keyboard states combine as a logical OR per
guest key.

RetroArch's default keyboard-to-RetroPad bindings (`X`→A, `Z`→B, `S`→X,
`A`→Y, `Q`→L, `Enter`→Start, arrows→D-pad) produce the same guest keys as the
direct keyboard table, so both routes agree and one physical key never presses
two guest keys. Enable **Game Focus** (default Scroll Lock) in RetroArch so
keyboard input reaches the core without triggering frontend hotkeys.

### Pointer and touch

The pointer device on **port 0** supplies touchscreen presses and drags.
`RETRO_DEVICE_ID_POINTER_PRESSED` starts a contact, changed `X`/`Y` axes
(normalized to screen pixels) move it while pressed, and releasing it lifts the
contact at the last reported position. Coordinates are clamped to the guest
raster; repeated identical samples emit no duplicate events. The frontend must
provide normalized pointer coordinates.

When `Virtual Keypad` is enabled, pointer coordinates are normalized against
the full presented canvas (game screen plus keypad). Presses inside the
keypad hit its buttons (`L`, `R`, D-pad, `OK`, `C`, `1`–`9`, `0`, `*`, `#`)
and hold that guest key while pressed; presses on the guest area continue to
send touch contacts. The layout follows the host display orientation reported
by the frontend through the private environment command
`RETRO_ENVIRONMENT_GET_HOST_ORIENTATION` (`0x20001`): a portrait host gets a
3×7 dock below the game, a landscape host gets two 3×4 side rails flanking the
centred game; without that report the core falls back to the guest screen
orientation. The `C` (call) key is a real guest key; the hang-up cell renders
a decorative red handset key that emits no key. The keypad covers all 20
guest keys and combines with RetroPad and keyboard states as a logical OR per
guest key.

## Reset and save directory

`retro_reset` flushes dirty saves, rebuilds the machine from the loaded applet
with the same screen size and save directory, reboots it, and clears held-key
state. `retro_unload_game` drops the machine and flushes saves. When the
frontend save directory is unavailable or empty, the core falls back to the
platform temporary directory.

## Verification

On Windows x64 with RetroArch 1.22.2, the core displayed RGB565 frames at
20 fps without audio. For the 125-frame [pointer drag test](Game-Compatibility.md#touch-and-drag-verification),
the libretro video callback returned the same RGB565 bytes as the headless
runner, including after a core reset.

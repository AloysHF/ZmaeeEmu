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
  With `Virtual Keypad` enabled the presented canvas appends the keypad dock
  below the guest screen and geometry is updated through `SET_GEOMETRY`.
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
  Keypad` (`zmaeeemu_virtual_keypad`: `disabled` default, `enabled`) appends
  the clickable 20-key phone keypad dock below the guest screen.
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
| A / B / Start | OK / centre key (MTK 25) |
| X / L | Left soft key (MTK 10) |
| Y / R | Right soft key (MTK 11) |
| L2 | `*` (MTK 20) |
| R2 | `#` (MTK 21) |
| L3 | Call key (MTK 17) |
| Hold Select + D-pad/sticks | Digits 1–4 (up, down, left, right) |
| Hold Select + A/B/X/Y | Digits 5 / 6 / 7 / 8 |
| Hold Select + Start | Digit 9 |
| Hold Select + L / R | Digit 0 |

`Select` is a pure modifier: while held the normal pad keys are suppressed and
the chords type the numeric keypad. The input descriptors registered with the
frontend expose the same layout.

### Keyboard

Keyboard input is polled through `RETRO_DEVICE_KEYBOARD`:

| Keyboard | Guest key |
|---|---|
| `0`–`9` | Digits 0–9 |
| `*` | `*` (MTK 20) |
| `#` | `#` (MTK 21) |
| `Enter`, `NumPad Enter` | OK / centre key (MTK 25) |
| `Backspace`, `Escape` | Right soft key (MTK 11) |

Enable **Game Focus** (default Scroll Lock) in RetroArch so keyboard keys reach
the core instead of triggering RetroArch hotkeys. RetroPad and keyboard states
combine as a logical OR per guest key.

### Pointer and touch

The pointer device on **port 0** supplies touchscreen presses and drags.
`RETRO_DEVICE_ID_POINTER_PRESSED` starts a contact, changed `X`/`Y` axes
(normalized to screen pixels) move it while pressed, and releasing it lifts the
contact at the last reported position. Coordinates are clamped to the guest
raster; repeated identical samples emit no duplicate events. The frontend must
provide normalized pointer coordinates.

When `Virtual Keypad` is enabled, pointer coordinates are normalized against
the full presented canvas (game screen plus dock). Presses below the guest
screen hit the keypad buttons (`L`, `R`, D-pad, `OK`, `C`, `1`–`9`, `0`, `*`,
`#`) and hold that guest key while pressed; presses on the guest area continue
to send touch contacts. The dock covers all 20 guest keys and combines with
RetroPad and keyboard states as a logical OR per guest key.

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

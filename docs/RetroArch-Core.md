# RetroArch Core

Build the core with `cargo build --release -p zmaeeemu-libretro`. Install the library for your RetroArch architecture and the accompanying `zmaeeemu_libretro.info` from `crates/zmaeeemu-libretro/`.

| Host | Build output under `target/release/` | Name in RetroArch `cores/` |
|---|---|---|
| Windows | `zmaeeemu.dll` | `zmaeeemu_libretro.dll` |
| Linux | `libzmaeeemu.so` | `zmaeeemu_libretro.so` |
| macOS | `libzmaeeemu.dylib` | `zmaeeemu_libretro.dylib` |

Place the info file in RetroArch's `info/` directory. Use **Load Core** to select ZmaeeEmu, then **Load Content** to select the `.app` from its unpacked directory. The core requires a file path to resolve companion resources. The D-pad maps to the phone's navigation keys, `A` confirms, `Y` and `B` act as the left and right soft keys, and the keyboard provides the numeric keypad.

The core presents RGB565 video. Save states and audio output are currently unavailable.

The pointer device on port 1 sends touchscreen presses and drags. The frontend must supply normalized pointer coordinates. The core uses the frontend save directory under `zmaeeemu/<applet-id>/`, with a temporary directory fallback. Reset flushes pending saves and boots a fresh machine.

## Other platforms

The package workflow builds desktop binaries for Windows x64 and Linux and macOS x64/Arm64. The i686 Linux and Windows jobs package the core only. Android builds include the ABI folders and an `android.json` descriptor. iOS, webOS, Linux armhf, Switch and EmulatorJS use dedicated jobs. For Switch 1 the `libnx` feature builds a static archive which is linked into the frontend. Switch 2 uses the libounce toolchain. For EmulatorJS the script builds modern and legacy WASM bundles. Companion files must also be mounted in the browser filesystem.

Windows x64 has been tested with RetroArch using RGB565 at 20 fps. For the 125-frame [pointer test](Game-Compatibility.md), the Windows libretro video callback returned the same RGB565 bytes as the headless runner, including after a core reset.

Linux Arm64 and armhf, Android Arm64, ARMv7 and x86-64, and Emscripten have passed Rust type checking. The `libnx` feature also passed type checking on the Arm64 Linux target. Cross-platform packages and on-device behaviour still need verification.

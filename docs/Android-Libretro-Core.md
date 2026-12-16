# Android Libretro Core

The ZmaeeEmu libretro core builds for Android, so it can be loaded by Android
RetroArch-based frontends. Android builds are CI packages; they have not yet
been verified on a device.

## Install in RetroArch on Android

1. Download `zmaeeemu-android-libretro.tar.gz` from the
   [Releases](https://github.com/AloysHF/ZmaeeEmu/releases) page (or the
   rolling `nightly-build` prerelease). It contains:

   ```
   zmaeeemu-android/
   ├── arm64-v8a/zmaeeemu_libretro_android.so
   ├── armeabi-v7a/zmaeeemu_libretro_android.so
   ├── x86/zmaeeemu_libretro_android.so
   ├── x86_64/zmaeeemu_libretro_android.so
   ├── zmaeeemu_libretro.info
   └── android.json
   ```

2. Copy the `zmaeeemu_libretro_android.so` for your device's ABI (most modern
   devices use `arm64-v8a`) into RetroArch's `cores/` directory (commonly
   `/storage/emulated/0/RetroArch/cores/` or the app's internal `cores/`
   path).
3. Copy `zmaeeemu_libretro.info` into RetroArch's `info/` directory.
4. Open **Load Core** and select ZmaeeEmu, then **Load Content** and pick an
   `.app` from an unpacked directory that keeps its companion resources. The
   core requires a real file path (`need_fullpath = true`) and does not extract
   archives.

## Building the Android core locally

Building requires the [Android NDK](https://developer.android.com/ndk) and
[`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk):

```bash
cargo install cargo-ndk --locked
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android

export ANDROID_NDK_HOME=/path/to/android-ndk
# Android 15 devices require 16 KB page alignment for native libraries.
export RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"

cargo ndk -t arm64-v8a -t armeabi-v7a -t x86 -t x86_64 --platform 21 \
  build -p zmaeeemu-libretro --release
```

Each ABI produces `target/<triple>/release/libzmaeeemu.so`; rename it to
`zmaeeemu_libretro_android.so` for installation. The CI job uses NDK r27c and
the same flags.

## Android host rules

The core ships `android.json`, a system profile used by Android hosts in this
emulator family. For ZmaeeEmu it declares:

- `schema: 1`, `core: "zmaeeemu"`, `system: "zmaee"`,
  `display_name: { "en": "ZMAEE", "zh": "掌盟互娱" }`
- supported extension `app`; no firmware files
- input preset `dpad-ab-lr-select`
- portrait orientation and RGB565 pixel format
- the note to open an unpacked `.app` with its resource directory intact

Core behaviour on Android:

- The applet and its companion files must be readable at the content path;
  resources are resolved relative to the applet directory and the parent
  platform layout (see [Game File Formats](Game-File-Formats.md#companion-resources)).
- Guest saves use `<frontend save directory>/zmaeeemu/<applet-id>/` when
  RetroArch provides a save directory, otherwise the platform temporary
  directory. There is no battery-backed save RAM image.
- Load and boot failures are reported through `RETRO_ENVIRONMENT_SET_MESSAGE`
  and the log.
- Video is RGB565 at the applet's screen size (default 240×320) with 20 fps
  timing. Audio and libretro save states are not implemented.
- Panics during frame execution and reset are caught at the C ABI boundary
  instead of unwinding into the host.
- The CI build links with 16 KB page alignment for Android 15 devices.

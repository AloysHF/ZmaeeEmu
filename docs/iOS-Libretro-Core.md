# iOS Libretro Core

ZmaeeEmu can build as a libretro core for RetroArch on iPhone and iPad. iOS
support is currently **experimental**: the package is produced by CI and has
not been verified on a device or simulator.

## Install in RetroArch on iOS

iOS does not support downloading cores through RetroArch's Online Updater, so
the core must be injected into the RetroArch IPA manually.

### Prerequisites

- An iPhone or iPad and a current RetroArch IPA
- `zmaeeemu-ios-libretro.tar.gz` from the
  [Releases](https://github.com/AloysHF/ZmaeeEmu/releases) page (or the
  rolling `nightly-build` prerelease), containing:

  ```
  zmaeeemu-ios/
  ├── zmaeeemu_libretro_ios.dylib            # arm64 + x86_64 device library
  ├── simulator/zmaeeemu_libretro_ios.dylib  # arm64 simulator library
  └── zmaeeemu_libretro.info
  ```

- A file manager and an IPA signing tool (for example ESign, SideStore or
  AltStore)

### Step 1: Unpack the IPA

Rename `RetroArch.ipa` to `RetroArch.zip`, extract it, and open
`Payload/RetroArch.app/`.

### Step 2: Inject the core binary

Copy `zmaeeemu_libretro_ios.dylib` into `Payload/RetroArch.app/modules/`.

### Step 3: Inject the core metadata

1. Locate `assets.zip` inside `RetroArch.app/`.
2. Extract it and copy `zmaeeemu_libretro.info` into `assets/info/`.
3. Recompress the `assets/` directory back to `assets.zip` and replace the
   original inside `RetroArch.app/`.

### Step 4: Re-sign the IPA

Repackage the modified `Payload/` folder as an `.ipa` and sign it with ESign,
SideStore or AltStore. iOS does not allow installing unsigned IPA files
directly.

### Step 5: Launch

Open RetroArch, refresh the core list if needed, select ZmaeeEmu (the core name
is `ZMAEE (ZmaeeEmu)`), then load an unpacked `.app` from a directory that
contains its companion resources.

## Build locally

Building iOS targets requires macOS and stable Rust with the iOS targets
installed:

```bash
rustup target add aarch64-apple-ios x86_64-apple-ios aarch64-apple-ios-sim

# Device library (arm64 + x86_64 universal)
cargo build -p zmaeeemu-libretro --release --target aarch64-apple-ios
cargo build -p zmaeeemu-libretro --release --target x86_64-apple-ios
lipo -create \
  target/aarch64-apple-ios/release/libzmaeeemu.dylib \
  target/x86_64-apple-ios/release/libzmaeeemu.dylib \
  -output zmaeeemu_libretro_ios.dylib

# Simulator library (Apple Silicon host)
cargo build -p zmaeeemu-libretro --release --target aarch64-apple-ios-sim
```

## Notes and limitations

- The core requires a file path to the `.app`; the applet and its companion
  resources (`res/`, resource packs and shared platform directories) must be
  present in the app sandbox at the content path.
- Video is RGB565 at the applet's screen size with 20 fps timing.
- Audio and libretro save states are not implemented
  (`savestate = false`, `serialize_size = 0`).
- Guest file writes go under `<frontend save directory>/zmaeeemu/<applet-id>/`
  when RetroArch supplies a save directory, otherwise the temporary directory.
- Core options expose only `CPU/HLE Debug Logging`; RetroPad, keyboard and
  pointer input follow the [RetroArch Core](RetroArch-Core.md#controls)
  mapping.
- The device and simulator builds have not been run yet; treat this as an
  experimental port.

# ZmaeeEmu — 掌盟互娱 / 掌盟平台（ZMAEE）应用模拟器（A ZMAEE application emulator written in Rust）

<p align="center">
  <img src="res/logo-banner.png" alt="ZmaeeEmu" width="600">
</p>

<p align="center">
  <a href="https://aloyshf.github.io/ZmaeeEmu/"><img src="https://img.shields.io/badge/Website-ZmaeeEmu-1E88E5?logo=githubpages&logoColor=white" alt="Website"></a>
  <a href="https://github.com/AloysHF/ZmaeeEmu/actions/workflows/ci.yml"><img src="https://github.com/AloysHF/ZmaeeEmu/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://git.libretro.com/libretro/zmaeeemu/-/pipelines"><img src="https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fgit.libretro.com%2Fapi%2Fv4%2Fprojects%2Flibretro%252Fzmaeeemu%2Fpipelines%3Fref%3Dmaster%26per_page%3D1&query=%24%5B0%5D.status&label=Pipeline%20Status&logo=gitlab&cacheSeconds=300" alt="Gitlab Pipeline Status" ></a>
  <a href="https://github.com/AloysHF/ZmaeeEmu/releases/latest"><img src="https://img.shields.io/github/v/release/AloysHF/ZmaeeEmu" alt="Release"></a>
  <a href="https://github.com/AloysHF/ZmaeeEmu/releases"><img src="https://img.shields.io/github/downloads/AloysHF/ZmaeeEmu/total" alt="Downloads"></a>
  <a href="https://sonarcloud.io/dashboard?id=AloysHF_ZmaeeEmu"><img src="https://sonarcloud.io/api/project_badges/measure?project=AloysHF_ZmaeeEmu&metric=alert_status" alt="Quality Gate Status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-BSD%203--Clause-blue.svg" alt="License: BSD 3-Clause"></a>
  <a href="https://discord.gg/E4SQjXUkZy"><img src="https://img.shields.io/badge/Discord-Join%20Us-5865F2?logo=discord&logoColor=white" alt="Discord"></a>
  <a href="https://qm.qq.com/q/LAO7DKAWUC"><img src="https://img.shields.io/badge/QQ%E7%BE%A4-Join%20Us-12B7F5?logo=tencent-qq&logoColor=white" alt="QQ Group"></a>
</p>

ZmaeeEmu is a Rust emulator for ZMAEE (掌盟互娱 / 掌盟平台) feature-phone `.app` applications. It maps the native ARM/Thumb applet at its file offsets, bridges the platform services through the API table and service vtables, and drives the same machine across the standalone window, the RetroArch libretro core, and the EmulatorJS browser bundle.

## Features

- **`.app` container and ARM/Thumb execution** — 392-byte header parsing with position-dependent payload mapping, plus a pure-Rust ARM core with ARMv5TE completion
- **Platform service bridge** — root API table and vtables for Shell, FileManager, Display, IImage/IBitmap, Surface and CBK resources, with guest heap, UTF-8/UCS-2 strings, math, timers and callbacks
- **Display, text and images** — 16-layer RGB565 compositing, embedded Unicode glyphs, source-cropped/mirrored/rotated blits, and PNG/JPEG/GIF/BMP/`ZMBM` decoding
- **Guest filesystem and CBK resources** — save-overlay writes over applet and platform directories, plus `.zmr` companion resource packs
- **Input and timing** — MTK key events, touch press/drag/release, 20 fps (50 ms) pacing and a guest clock
- **Three frontends and tooling** — standalone window, libretro core and EmulatorJS bundle, plus `zmaee_info`, `zmaee_disasm`, `zmaee_headless` and `zmaee_regress`

## Quick Start

Requires [Rust](https://www.rust-lang.org/tools/install) (stable); Linux desktop builds also need X11, Wayland and XKB development libraries. Game files are not included; supply legally obtained `.app` applets and their companion files separately.

```bash
cargo build -p zmaeeemu --release
target/release/zmaeeemu path/to/game.app
```

- **Desktop**: [Standalone Emulator](docs/Standalone-Emulator.md) — options, key mappings, save directories and command-line tools
- **RetroArch**: [RetroArch Core](docs/RetroArch-Core.md) — installation, RetroPad/keyboard controls and core options
- **Browser**: [EmulatorJS Core](docs/EmulatorJS-Core.md) — bundle layout and hosting

## Documentation

- [Architecture](docs/architecture.md) — workspace layout, boot flow, service dispatch and known limitations
- [ZMAEE Application Format](docs/Game-File-Formats.md) — `.app` header, payload mapping and companion resources
- [Standalone Emulator](docs/Standalone-Emulator.md) — options, controls and tools
- [RetroArch Core](docs/RetroArch-Core.md) and [Android](docs/Android-Libretro-Core.md) / [iOS](docs/iOS-Libretro-Core.md) / [Switch](docs/Switch-Libretro-Core.md) / [PS Vita](docs/PSV-Libretro-Core.md) / [EmulatorJS](docs/EmulatorJS-Core.md) cores
- [Game Compatibility](docs/Game-Compatibility.md) — verification criteria and per-title observations
- [Release Process](docs/Release-Process.md) and [Contributing](docs/CONTRIBUTING.md) — workspace checks and PR process

## License

This project is licensed under the [BSD 3-Clause License](LICENSE).

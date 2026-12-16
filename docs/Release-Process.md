# Release Process

This document describes how to publish a new release of ZmaeeEmu.

## Prerequisites

- Push access to the `master` branch
- Permission to create tags and releases on GitHub

## Steps

### 1. Update version numbers

Version numbers must be updated in **three places**:

| File | Field | Current |
|------|-------|---------|
| `Cargo.toml` (workspace root) | `[workspace.package] version` | `"0.1.0"` |
| `crates/zmaeeemu-libretro/zmaeeemu_libretro.info` | `display_version` | `"0.1.0"` |
| `crates/zmaeeemu-libretro/src/libretro/api.rs` | `LIBRARY_VERSION` | `c"0.1.0"` |

All three values must match:

- The workspace version feeds every crate's package version (including the
  standalone binary) and `Cargo.lock`.
- The `.info` file is copied directly into the release artifacts — RetroArch
  reads `display_version` to display the core version to users.
- `LIBRARY_VERSION` is returned by `retro_get_system_info` as the core's
  `library_version`.

Run `cargo check --workspace` after editing the versions to regenerate the
workspace package versions in the local `Cargo.lock`. This repository ignores
`Cargo.lock`; do not force-add it for a release.

```bash
# Example: bumping to 0.2.0
# 1. Edit Cargo.toml
sed -i 's/^version = "0.1.0"/version = "0.2.0"/' Cargo.toml

# 2. Edit .info file
sed -i 's/^display_version = "0.1.0"/display_version = "0.2.0"/' \
  crates/zmaeeemu-libretro/zmaeeemu_libretro.info

# 3. Edit LIBRARY_VERSION
sed -i 's/c"0.1.0"/c"0.2.0"/' \
  crates/zmaeeemu-libretro/src/libretro/api.rs
```

### 2. Commit the version bump

```bash
git add Cargo.toml crates/zmaeeemu-libretro/zmaeeemu_libretro.info \
  crates/zmaeeemu-libretro/src/libretro/api.rs
git commit -m "chore: bump version to 0.2.0"
git push origin master
```

### 3. Create and push a tag

The release workflow triggers on tags matching `v*` (e.g. `v0.2.0`).

```bash
git tag v0.2.0
git push origin v0.2.0
```

### 4. CI builds and creates a draft release

Pushing the tag triggers `.github/workflows/release.yml`, which:

1. **Builds the desktop matrix** — standalone binaries for Linux
   x86_64/aarch64, macOS x86_64/aarch64 and Windows x86_64, plus libretro
   cores for those targets and for Linux i686 / Windows i686 (core only).
2. **Runs the platform jobs** for Android (four ABIs), iOS (device universal
   library and simulator slice), webOS, Linux armhf, Switch 2 (libounce),
   Switch 1 (libnx, linked into a RetroArch NRO) and EmulatorJS (wasm
   bundles).
3. **Creates a draft GitHub Release** with auto-generated release notes, a
   download list in the release body, and every `*.zip` and `*.tar.gz`
   package attached. The Switch 1 static library (`zmaeeemu-switch1-archive`)
   is a workflow artifact only, not a release asset.

### 5. Review and publish the release

1. Go to [Releases](https://github.com/AloysHF/ZmaeeEmu/releases)
2. Find the draft release created by CI
3. Review the auto-generated changelog — edit if needed (you can refer to the
   changelog of the previous official release)
4. Verify the expected artifacts are attached:
   - Standalone packages (5):
     - `zmaeeemu-linux-x86_64.tar.gz`
     - `zmaeeemu-linux-aarch64.tar.gz`
     - `zmaeeemu-macos-x86_64.tar.gz`
     - `zmaeeemu-macos-aarch64.tar.gz`
     - `zmaeeemu-windows-x86_64.zip`
   - Libretro core packages (13):
     - `zmaeeemu-linux-x86_64-libretro.tar.gz`
     - `zmaeeemu-linux-aarch64-libretro.tar.gz`
     - `zmaeeemu-linux-i686-libretro.tar.gz`
     - `zmaeeemu-linux-armhf-libretro.tar.gz`
     - `zmaeeemu-macos-x86_64-libretro.tar.gz`
     - `zmaeeemu-macos-aarch64-libretro.tar.gz`
     - `zmaeeemu-windows-x86_64-libretro.zip`
     - `zmaeeemu-windows-i686-libretro.zip`
     - `zmaeeemu-android-libretro.tar.gz`
     - `zmaeeemu-ios-libretro.tar.gz`
     - `zmaeeemu-webos-libretro.tar.gz`
     - `zmaeeemu-switch2-libretro.tar.gz`
     - `zmaeeemu-switch1-libretro.tar.gz`
   - EmulatorJS bundle (1):
     - `zmaeeemu-emulatorjs.zip`

   That is 19 attached files. The Switch 1 job also uploads the core archive
   as the `zmaeeemu-switch1-archive` workflow artifact (`libzmaeeemu.a`), but
   the release step only attaches `*.zip` and `*.tar.gz`, so the archive is
   not part of the release. Linux i686 and Windows i686 are libretro-only
   (`libretro_only: true`), so they have no standalone package.

5. Click **Publish release**

### 6. Sync upstream libretro metadata and builds

Submit core metadata changes to
[libretro-super](https://github.com/libretro/libretro-super/tree/master/dist/info)
under `dist/info/zmaeeemu_libretro.info`, using the current
`crates/zmaeeemu-libretro/zmaeeemu_libretro.info` from this repository.
The separate `libretro-core-info` repository is a mirror.
Coordinate new core entries with the buildbot, GitLab mirror and
documentation maintainers. Updating this repository alone does not publish
the Core Downloader entry.

The libretro buildbot jobs live in `.gitlab-ci.yml` and use the
`libretro-infrastructure/ci-templates` definitions for Windows x64/i686,
Linux x64/i686/aarch64, Apple, Android and webOS. The Switch 2 libounce job
and the custom Switch 1 libnx archive job are `allow_failure: true` until
they have been run on a console; see
[Switch Libretro Core](Switch-Libretro-Core.md).

### Nightly builds

Besides tagged releases, `.github/workflows/nightly-build.yml` (workflow name
`Nightly Build`) rebuilds the same packages every day at 19:28 UTC (03:28
Beijing), on every push to `master` and on manual `workflow_dispatch`. It runs
the desktop matrix and all platform jobs itself, then deletes and recreates
the rolling `nightly-build` GitHub prerelease (and tag) with the 19 `*.zip` and
`*.tar.gz` packages attached, so the newest nightly packages and EmulatorJS
bundle are always downloadable without a tag. Concurrent nightly runs cancel
earlier ones in the same `nightly-<repository>` concurrency group. The Switch
1 static library stays a workflow artifact of the run.

The project site deployment (`.github/workflows/pages.yml`, workflow name
`Deploy to GitHub Pages`) runs on pushes to `master`, when a `Nightly Build`
run completes, and on manual dispatch. It downloads the EmulatorJS 4.2.3
runtime into `site/data/`, fetches `zmaeeemu-emulatorjs.zip` from the
`nightly-build` release, copies `cores/*.data` and the build report into
`site/data/cores/`, and verifies both `zmaeeemu-wasm.data` and
`zmaeeemu-legacy-wasm.data` exist before publishing. `site/` is then copied to
the deployment root and `docs/images/` is placed at `images/` so the gallery
links resolve; the repository's `res/` assets remain available at `res/` for
the site logo and banner. `site/index.html` is the landing page with the
screenshot gallery, and `site/play.html` is the EmulatorJS play page that
loads the staged `data/loader.js` and core and accepts a local ZIP or `.app`
file (it has not been exercised with applets in a browser yet). If the nightly
release does not have the core bundle yet (a push to `master` triggers both
workflows at once), the deployment is skipped and the previous Pages
deployment stays live until the Nightly Build completion triggers it again.

## Troubleshooting

### CI build fails

- Check the [Actions](https://github.com/AloysHF/ZmaeeEmu/actions) tab for the
  failed run
- The workflow jobs install the Linux desktop dependencies (`libx11-dev`,
  `libxkbcommon-dev`, `libwayland-dev`) and the 32-bit Linux dependencies
  (`gcc-multilib`) automatically; other dependencies such as Emscripten, NDK,
  devkitA64 and the webOS toolchain are set up by their jobs

### Re-triggering a release

The release workflow only runs on tag pushes. To re-trigger:

```bash
# 1. Delete the tag locally and remotely
git tag -d v0.2.0
git push origin --delete v0.2.0

# 2. Re-push the tag (CI will re-run)
git push origin v0.2.0
```

If a draft release was already created by the failed run, delete it from the
[Releases](https://github.com/AloysHF/ZmaeeEmu/releases) page before re-pushing
the tag, otherwise the new run may conflict with the existing draft.

### Release artifacts missing

- Verify the tag name starts with `v` (e.g. `v0.2.0`, not `0.2.0`); the
  workflow matches `v*`
- The release workflow only triggers on tag pushes; manually dispatching a
  workflow from the Actions tab will not create a release
- Artifacts from `nightly-build.yml` belong to the rolling `nightly-build`
  prerelease, not to a versioned release; only tag pushes create the draft
  version release

### Version mismatch in RetroArch

- Ensure all three version strings match: `Cargo.toml`,
  `zmaeeemu_libretro.info` (`display_version`) and
  `crates/zmaeeemu-libretro/src/libretro/api.rs` (`LIBRARY_VERSION`)
- The `.info` file is bundled as-is into the release artifacts

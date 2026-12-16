# Switch Libretro Core

ZmaeeEmu builds for both Nintendo Switch generations. Both builds are
experimental CI artifacts: neither has been run inside RetroArch on a console
yet, so nothing here is a support claim.

| Console | Artifact | Shape |
|---------|----------|-------|
| Switch 2 (libounce) | `zmaeeemu_libretro_libounce.nro` | core NRO |
| Switch 1 (libnx) | `zmaeeemu_libretro_libnx.nro` | RetroArch NRO with the core linked in |

The release workflow ships them as
`zmaeeemu-switch2-libretro.tar.gz` and `zmaeeemu-switch1-libretro.tar.gz`; the
nightly workflow runs the same build jobs and publishes them as assets of the
rolling `nightly-build` prerelease. The Switch 1 job also uploads the core
archive itself as the `zmaeeemu-switch1-archive` workflow artifact
(`libzmaeeemu.a`); it is not attached to releases. The libretro buildbot runs
the Switch 2 and Switch 1 jobs in `.gitlab-ci.yml` with `allow_failure: true`.

## Switch 2 (libounce)

The core is built for `aarch64-unknown-linux-gnu` with the devkitA64 linker
and libounce's shared specs (`OUNCE_SHARED=1`, Cortex-A78C, libounce
include/linker flags), converted to an NRO with `elf2nro`. It is the core NRO
only: Switch 2 keeps the frontend and cores in separate NROs, so testers also
need a libounce RetroArch frontend to load it. Rust has no libounce target, so
the glibc functions std expects come from the build image's C shim
(`/opt/libounce/rust/shims/newlib_shim.c`, the counterpart of
[newlib shims](#newlib-shims)), linked into the core as `newlib_shim.o`.
libounce's loader only takes initial-exec TLS, and the prebuilt std uses
dynamic TLS, so std is rebuilt with the core (nightly, `-Z build-std`,
`-Z tls-model=initial-exec`). Empty stub archives for `gcc_s`, `util`, `rt`,
`dl` and `pthread` satisfy the link.

Before the NRO is produced, CI checks the core's dynamic relocations for any
remaining TLS relocation (`TLSDESC`, `TLS_DTPMOD`, `TLS_DTPREL`) and checks
every undefined symbol against libounce and libstdc++ in the image, so a
symbol or TLS problem fails the build instead of the console.

## Switch 1 (libnx)

RetroArch on Switch 1 does not load core files at runtime: each core NRO is a
RetroArch build with that core statically linked, assembled from
`libzmaeeemu.a` (the shape `make platform=libnx` gives the C cores in
upstream). The `build-switch1` job in `.github/workflows/nightly-build.yml` and
`.github/workflows/release.yml` runs inside
`devkitpro/devkita64:20260219` and builds the core as a static library
(`--crate-type staticlib`, `--target aarch64-unknown-linux-gnu`,
`--features libnx`, `RUSTFLAGS="-C target-cpu=cortex-a57"`), checks every
symbol the archive leaves undefined against libnx, newlib (`libc`,
`libsysbase`, `libm`) and libgcc, then fetches RetroArch v1.22.2 and feeds the
archive to `Makefile.libnx` as `retroarch/libretro_libnx.a`. The resulting
`retroarch_switch.nro` is shipped as `zmaeeemu_libretro_libnx.nro` next to
`zmaeeemu_libretro.info`. That NRO is RetroArch itself with ZmaeeEmu as its
built-in core: copy it into the Switch's `retroarch/cores` directory and
launch it from hbmenu like any other Switch 1 core NRO.

RetroArch is pinned to v1.22.2 and built with the devkitA64, libnx and
portlibs from the same devkitPro image, so the NRO is linked against the same
toolchain RetroArch uses for its own Switch builds. The NRO has not been run
inside RetroArch on a console yet.

The `libnx` feature in `crates/zmaeeemu-libretro/Cargo.toml` pulls in the
newlib shim module. The shim definitions are part of `libzmaeeemu.a` and are
therefore linked into the RetroArch NRO as well; whether the linked NRO is
inert with respect to RetroArch's own libc calls still has to be confirmed on
a console.

## newlib shims

The devkitPro toolchains use newlib, while Rust's standard library expects
the glibc ABI, so the Switch 1 build enables a shim module
(`crates/zmaeeemu-libretro/src/newlib.rs`, built only with the `libnx`
feature; the Switch 2 image's C shim does the same):

- `open64` translates glibc open flags to newlib flags; `stat64`/`fstat64`/
  `lstat64`/`fstatat64` repack newlib's 104-byte `struct stat` into glibc's
  128-byte `struct stat64` layout; `statx` reports `ENOSYS` so std falls back
  to the plain calls.
- `__errno_location`, `lseek64`, `mmap64` (anonymous mappings only, backed by
  `aligned_alloc`), `munmap`, `posix_memalign` (newlib has no
  `posix_memalign`, which std's allocator calls), `getauxval`, `gettid`.
- `getrandom` and `syscall(SYS_GETRANDOM)` use libnx's `randomGet`; futex
  waits in `syscall(SYS_FUTEX)` yield with `sched_yield`, futex wakes return
  success, and any other syscall reports `ENOSYS`.
- `readdir64` repacks each entry from newlib's `{ u16 d_ino; u8 d_type;
  char d_name[256] }` into the glibc `struct dirent64` layout std decodes
  (`src/switch_dirent.rs`, unit-tested on the host), so directory listing and
  exact-name matching work. `dirfd` and `fdopendir` report `ENOSYS`;
  `openat64` and `unlinkat` accept only `AT_FDCWD`.
- `writev`/`readv` are built from single `write`/`read` calls.
- `clock_gettime` serves real time from `gettimeofday` and monotonic clocks
  from the Switch system tick (19.2 MHz); newlib answers `CLOCK_MONOTONIC`
  with `EINVAL` and `Instant::now()` would panic otherwise.
  `clock_nanosleep` delegates to `nanosleep`, and `pause` reports `EINTR`.
- `mprotect` is a no-op (Switch homebrew memory is executable),
  `dl_iterate_phdr` reports no frames, and the `_Unwind_*` entry points abort
  or return empty results: there is no unwinder, so a panic aborts instead of
  unwinding.

On any target other than aarch64 Linux the `libnx` feature is a compile
error, where the shims cannot work.

## Known limitations

- Neither NRO has been run inside RetroArch on a console. The Switch 1 NRO is
  a new link and the Switch 2 NRO has not been loaded anywhere; only the
  symbol/TLS checks in CI have run.
- There is no unwinder, so any panic aborts. The core's FFI entry points guard
  against panics with `catch_unwind` on desktop, but that cannot catch them on
  this build.
- `dirfd`/`fdopendir` are unsupported (newlib keeps `DIR` opaque), so
  recursive deletion through std (`remove_dir_all`) fails cleanly; listing
  directories works. Guest save files are written with plain open/read/write
  and are not affected.
- Audio and save states are not implemented in the core on any platform.

## Verification

- Switch 1: CI checks the archive's undefined symbols against libnx, newlib
  and libgcc, then links the archive into a RetroArch NRO. That NRO has not
  been run on a console yet.
- Switch 2: the build passes the TLS and symbol checks in CI before `elf2nro`.
  The NRO has not been loaded anywhere yet.

Neither build has been exercised inside RetroArch on a console.

## Building locally

Both builds cross-compile to `aarch64-unknown-linux-gnu` and need devkitPro's
devkitA64; the Switch 2 build also needs libounce.

Switch 1 NRO (the CI job runs this inside `devkitpro/devkita64:20260219`,
which already has devkitA64, libnx, the Switch portlibs and the tools
`Makefile.libnx` needs once the Rust toolchain is installed):

```bash
export RUSTFLAGS="-C target-cpu=cortex-a57"
cargo rustc --release --target aarch64-unknown-linux-gnu \
  -p zmaeeemu-libretro --features libnx --crate-type staticlib

RA_DIR="$HOME/retroarch-switch"
mkdir -p "$RA_DIR"
curl -fsSL https://github.com/libretro/RetroArch/archive/refs/tags/v1.22.2.tar.gz \
  | tar xz -C "$RA_DIR" --strip-components=1
cp target/aarch64-unknown-linux-gnu/release/libzmaeeemu.a \
  "$RA_DIR/libretro_libnx.a"
make -C "$RA_DIR" -f Makefile.libnx -j"$(nproc)"
```

`"$RA_DIR/retroarch_switch.nro"` is the playable core NRO; rename it to
`zmaeeemu_libretro_libnx.nro` and keep `zmaeeemu_libretro.info` beside it.

If you only need the archive for your own libnx frontend, stop after the
`cargo rustc` step; it lands at
`target/aarch64-unknown-linux-gnu/release/libzmaeeemu.a`.

Switch 2 NRO: the build is ci-templates' `rust-libounce.yml` (the
`libretro-build-libounce-aarch64` job in `.gitlab-ci.yml`), run in the
`reallibretroretroarch/libretro-build-libounce-devkitpro` image, which has
devkitA64, libounce, Rust nightly with `rust-src` and the newlib shim. The
`build-switch2` job of `.github/workflows/nightly-build.yml` and
`.github/workflows/release.yml` performs the same steps in a readable form:

```bash
export OUNCE_SHARED=1
source "$DEVKITPRO/switch2vars.sh"
export PATH="$DEVKITPRO/devkitA64/bin:$PATH"

stub=$(mktemp -d)
for lib in gcc_s util rt dl pthread; do
  aarch64-none-elf-ar rc "$stub/lib$lib.a"
done

flags="-C linker=aarch64-none-elf-gcc -C target-cpu=cortex-a78c -Z tls-model=initial-exec -L $stub"
flags="$flags -C link-arg=/opt/libounce/rust/shims/newlib_shim.o"
for f in $LDFLAGS; do flags="$flags -C link-arg=$f"; done
flags="$flags -C link-arg=-Wl,-soname,zmaeeemu_libretro_libounce.nro"

RUSTFLAGS="$flags" cargo +nightly build -p zmaeeemu-libretro --release \
  --target aarch64-unknown-linux-gnu -Z build-std=std,panic_abort,panic_unwind

"$DEVKITPRO/tools/bin/elf2nro" \
  target/aarch64-unknown-linux-gnu/release/libzmaeeemu.so \
  zmaeeemu_libretro_libounce.nro
```

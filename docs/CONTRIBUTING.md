# Contributing

## How to Contribute

1. **Fork** this repository
2. **Create** a branch for your change
3. **Commit** your changes with a clear message
4. **Push** the branch and open a Pull Request

## Workspace checks

Use stable Rust and run these checks before submitting a change:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace --release
```

A pre-commit hook installed by `cargo-husky` runs `cargo fmt` and
`cargo clippy -D warnings` when the workspace builds. Keep the workspace free
of compiler and Clippy warnings, including test and tool targets.

## Code style

- Use `thiserror` error enums in the core and `anyhow::Result` at frontend
  boundaries
- Use the `log` facade for diagnostics, never `println!` in the core
- Keep host filesystem, window, audio and libretro details out of the core;
  the core must remain platform-independent and drivable headlessly
- Avoid `unsafe` outside the libretro ABI boundary
- Prefer narrow, typed helpers and named offsets in `plat.rs` over untyped
  magic numbers
- Follow the `.app` header and service-slot contracts documented in
  [Game File Formats](Game-File-Formats.md) and [Architecture](architecture.md)

Do not silently ignore unknown platform service slots or CPU instructions:
record the slot/opcode so `unknown_slots`, `slot_counts` and regression
outputs expose them.

## Reproducing runtime issues

Reproduce guest behaviour through the headless runner before debugging a
frontend, and add a deterministic regression test for every runtime fix.
Verify that the test fails with the fix reverted before restoring the fix.

```sh
cargo run --release -p zmaeeemu-tools --bin zmaee_headless -- game.app \
  --frames 60 --keys '20:down:25;21:up:25' --screenshot frame.png
```

Scripted input uses one-based frame numbers. `down:25` and `up:25` without
frame numbers are scheduled for frame 1. Key codes are the MTK codes the
guest receives in key events (for example 25 = OK/centre, 14 = Down, 10/11 =
left/right soft keys).

Touch scripts use `frame:x,y` and `frame:up` samples:

```sh
zmaee_headless game.app --frames 125 --keys '20:down:25;22:up:25' \
  --touch '95:120,287;100:140,267;116:up' --screenshot drag.png
```

The contact stays down between samples. Coordinates are guest pixels. Key
events precede pointer events on the same frame.

Use `RUST_LOG=zmaeeemu_core=debug` to inspect service dispatch and guest
calls. Add `--trace` when guest PC or service traces are needed, and restrict
that run to a single applet.

## Regression and compatibility checks

`zmaee_regress` runs a directory of applets (or a single `.app`) with the same
script:

```sh
cargo build --release -p zmaeeemu-tools
target/release/zmaee_regress path/to/applets --save-dir saves --frames 30 --shots shots --strict-calls
```

Use a fresh save directory for reproducible runs; the batch runner creates a
subdirectory per applet. Use `--strict` to fail when any applet does not boot,
`--strict-calls` to also fail on guest faults or exhausted callback budgets,
`--slots` to print the busiest service slots, and `--shots <dir>` to write one
PNG per applet.

Clean guest-call counts are not proof of compatibility. Review the separate
failure counts, screenshots and per-title observations as well. A white frame
has a full non-black pixel count.

The exact batch commands and current observations live in
[Game Compatibility](Game-Compatibility.md).

## Contributing compatibility results

Report the tested applet, the exact scripted command and save directory,
whether the run booted, the guest-call failure count and what the screenshot
shows. Do not claim application compatibility without a reproducible scripted
run. Keep applets, extracted assets, save data and raw logs outside version
control; curated emulator framebuffer screenshots under `docs/images/` are
the tracked exception when referenced by the compatibility documentation.

## Areas that need help

- **Application compatibility testing** — more applets and reproducible
  scripts for the remaining visual, text and loading issues
- **Platform services** — remaining root, display, image and shell semantics
- **Image and text rendering** — bitmap, palette, transform and glyph edge
  cases
- **Guest filesystem and saves** — path resolution and persistence edge cases
- **Frontends** — standalone, libretro, Android/iOS/Switch and EmulatorJS
  verification on real hardware
- **Documentation** — keeping user-facing guides in sync with behaviour when
  CLI options, format semantics, services or compatibility results change

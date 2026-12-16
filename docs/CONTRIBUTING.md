# Contributing

Use stable Rust and run the workspace checks before submitting changes.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace --release
```

Reproduce guest behaviour through the headless runner before debugging a frontend. Add a synthetic regression test for runtime fixes. Use `RUST_LOG=zmaeeemu_core=debug` to inspect service dispatch and guest calls. Add `--trace` when instruction addresses are needed, and restrict that run to a single applet.

```sh
cargo run --release -p zmaeeemu-tools --bin zmaee_headless -- game.app --frames 60 --keys '20:down:25;21:up:25' --screenshot frame.png
```

Scripted input uses one-based frame numbers. `down:25` and `up:25` without frame numbers are queued for frame 1.

Keep applets and companion resources outside version control. Use the batch regression command in [Game Compatibility](Game-Compatibility.md) for boot and rendering checks.

`--touch '10:120,160;12:150,160;14:up'` starts a contact at frame 10, moves it at frame 12 and lifts it at frame 14. The contact stays down between samples. Coordinates are guest pixels. Key events precede pointer events on the same frame.

Both runners support `--keys`, `--touch` and `--save-dir`. Use a fresh save directory for reproducible tests. The batch runner creates a subdirectory per application and replays the same script on each. Use `--strict` to fail on missing event handlers, or `--strict-calls` to also fail on guest faults or exhausted callback budgets. Review the separate guest failure counts and screenshots as well. A white frame has a full non-black pixel count.

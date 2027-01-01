# Standalone Emulator

This guide covers building and running the standalone `zmaeeemu` binary,
loading `.app` applets, controls, save data, headless runs and the diagnostic
tools.

## Supported platforms

| Platform | Architectures | Standalone | Libretro |
|---|---|---|---|
| Windows | x86_64 | ✅ CI package; tested locally | ✅ CI package; tested in RetroArch |
| Windows | i686 | — | CI package (libretro only) |
| Linux | x86_64, aarch64 | CI package | CI package |
| Linux | i686, armv7 (armhf) | — | CI package (libretro only) |
| macOS | x86_64, aarch64 | CI package | CI package |

Cross-platform packages are produced by CI; only the Windows x64 builds have
been exercised interactively so far. Other builds should be verified on their
target systems before being treated as supported.

## Building and installation

Download the latest standalone archive from the
[Releases](https://github.com/AloysHF/ZmaeeEmu/releases) page, or build from
source with stable Rust:

```bash
cargo build -p zmaeeemu --release
```

The binary is written to `target/release/zmaeeemu` (`zmaeeemu.exe` on Windows).
Linux builds of the standalone require the X11, Wayland and XKB development
packages (for example `libx11-dev libxkbcommon-dev libwayland-dev`).

## GUI launcher

Starting `zmaeeemu` with **no arguments** opens a launcher window instead of
printing a CLI error. It lets you pick a `.app` game (or drop it onto the
window), checks the selection, and spawns the same executable with explicit
CLI arguments. The applet and its companion files stay in their original
directory layout next to the `.app` file. No firmware or system directory is
needed.

The launcher shows the equivalent command line (`zmaeeemu.exe …`) live as you
edit the form, with a copy button for pasting into a terminal. An optional
extra-arguments field appends additional CLI flags (for example
`--virtual-keypad` or `--scale 4`) to both the preview and the launched
process. The `添加参数` list is generated from the real `zmaeeemu` CLI
definition, so every available option is listed with its Chinese description,
value placeholder and default; clicking an entry inserts it. Typing `--` shows
matching completions, and the field checks the input live: unknown options,
missing values, duplicates and stray positional arguments are reported and
block launching until fixed.

Passing **any** argument — including `--help`, `--version`, an applet path, or a
headless flag — bypasses the launcher and keeps the command-line behaviour
described below. The launcher remembers the last game and recent games in the
platform config directory (`%APPDATA%\zmaeeemu` on Windows,
`~/Library/Application Support/zmaeeemu` on macOS, `$XDG_CONFIG_HOME/zmaeeemu`
or `~/.config/zmaeeemu` on Linux). Child output goes to
`%TEMP%\zmaeeemu-last-launch.log` and its tail is shown if the emulator exits
with an error. When started by double-click on Windows, the short-lived console
window is hidden; a terminal you opened yourself stays open.

The launcher UI lives in the shared [`emu-shell`](https://github.com/AloysHF/emu-shell)
crate so future emulator projects can reuse the same shell instead of copying
the window code.

## Synopsis

```text
zmaeeemu [OPTIONS] <APP>
```

| Option | Value | Default | Description |
|---|---|---|---|
| `<APP>` | path | *required* | Path to the `.app` applet |
| `--screen <WxH>` | `WIDTHxHEIGHT` | applet range | Override the guest screen size, e.g. `240x320` |
| `--save-dir <DIR>` | path | temp directory | Directory for applet saves (`<temp>/zmaeeemu-saves/<applet-id>/` when omitted) |
| `--scale <FACTOR>` | `1`, `2`, `4`, `8` | `2` | Initial window scale factor |
| `--trace` | flag | off | Log every guest service call |
| `--frames <COUNT>` | integer | unlimited | Stop after this many frames |
| `--window` | flag | off | Keep presenting frames in a window even with `--frames` |
| `--screenshot <PATH>` | path | — | Save the final frame as a PNG |
| `--virtual-keypad` | flag | off | Draw an interactive 20-key phone keypad around the game screen (dock below in portrait, side rails in landscape). |
| `--remap <GUEST_KEY:KEY>` | `GUEST_KEY:KEY` | — | Remap a guest key to a host key. Repeatable. |

Without `--frames`, a window opens and runs until it is closed. With
`--frames` the run is headless by default; add `--window` to display those
frames. `--screenshot` captures the final framebuffer after the run, including
headless runs, and works without a window.

## Loading applications

The applet is loaded from its unpacked directory. Keep companion resources
(`res/`, `*.zmr`, `*.zbmp`, `*.dat`, `*.txt`) and the shared platform layout
next to it:

```bash
# Open an interactive window (2x scale)
zmaeeemu path/to/applets/00000409/00000409.app

# Run 60 frames without a window and save the last frame
zmaeeemu path/to/00000409.app --frames 60 --screenshot frame.png

# Show a window for exactly 60 frames at 4x scale
zmaeeemu path/to/00000409.app --window --frames 60 --scale 4

# Try an explicit screen size and a dedicated save directory
zmaeeemu path/to/00000409.app --screen 240x320 --save-dir saves/409
```

The emulator logs the boot result, handler address, selected screen size and
final non-black pixel count to stderr.

## Default key mappings

| Phone input | Keyboard |
|---|---|
| Direction pad | Arrow keys |
| OK / centre key | `Enter` |
| Left soft key | `X` |
| Right soft key | `Z` |
| Call key | `Q` |
| Digits `0`–`9` | `0`–`9` |
| `*` | `S` |
| `#` | `A` |
| Exit | `Escape` |

Key transitions are sent as down/up MTK key events. `W` and `RightShift` are
unused, and every guest key has exactly one physical key with no aliases. Press
`Escape` (or use the window close button, or `--frames` in headless runs) to
exit.

The `--remap` option rebinds a guest key to any host key using
`GUEST_KEY:KEY` syntax. Guest key names are `0`–`9`, `q` (left soft key),
`e` (right soft key), `enter` (OK / centre), `left`, `right`, `up`, `down`,
`call`, `n` (`*`), and `m` (`#`); host keys use names such as `space`, `x`,
`f1`, or `backspace`. Escape cannot be used as a remap target:

```bash
# Confirm with F1 instead of Enter
zmaeeemu path/to/00000409.app --remap enter:f1

# Put the dpad on WASD and bind Call to C
zmaeeemu path/to/00000409.app --remap up:w --remap down:s --remap left:a --remap right:d \
  --remap call:c
```

### Gamepad

A connected physical gamepad uses the same RetroPad layout as the libretro
core. Keyboard, gamepad and mouse input combine as a logical OR per guest key:

| RetroPad | Guest key |
|---|---|
| D-pad, left/right sticks | Direction pad |
| Start | OK / centre key |
| A | Left soft key |
| B | Right soft key |
| X | `*` |
| Y | `#` |
| L | Call key |
| Hold L3 (left stick click) + D-pad/sticks | Digits 1–4 (up, down, left, right) |
| Hold L3 + A/B/X/Y | Digits 5 / 6 / 7 / 8 |
| Hold L3 + Start | Digit 9 |
| Hold L3 + L | Digit 0 |

`L3` is a pure modifier: while held the normal pad keys are suppressed and the
chords type the numeric keypad; `L3` alone sends nothing. `R`, `Select`, `L2`,
`R2` and `R3` are unused, so every guest key has exactly one pad button or
chord.

### Touchscreen

Holding the left mouse button over the game area sends a touch contact at the
corresponding guest pixel; moving while held sends drag moves and releasing
lifts the contact. Coordinates are scaled from the window size to the guest
screen and clamped to its bounds. Idle mouse positions produce no events.

### Virtual keypad

`--virtual-keypad` draws a phone-shaped keypad around the game screen: a 3×7
dock below in portrait, or two 3×4 side rails flanking the centred game in
landscape, and grows the window accordingly. It exposes all 20 guest keys:
`L`/`R` soft keys, the D-pad with `OK`, `C` (call), digits `1`–`9`/`0`, `*`
and `#`, plus a decorative red hang-up handset key in the right cell of the
down row that emits no guest key. Clicking a key holds it while the mouse
button is down and releases it when released; keyboard, gamepad and keypad
presses combine as a logical OR per guest key. While the keypad is enabled,
clicks on the keypad drive its buttons instead of sending touch contacts, and
clicks on the game area still send touch pointers. The same keypad is
available in the libretro core through the `Virtual Keypad` core option.

```bash
zmaeeemu path/to/00000409.app --virtual-keypad
```

There is no display filter in the standalone frontend.

## Save data

Guest reads resolve the applet directory and the shared platform trees; guest
writes are redirected to the save directory. Original applet and companion
files are never modified. Use `--save-dir` to keep saves in a known place and
use a fresh directory for reproducible tests. If omitted, saves go under the
system temporary directory in `zmaeeemu-saves/<applet-id>/`. Dirty files are
flushed when the machine stops.

## Logging

Logs go to stderr through `log`/`env_logger` (default level `info`). Raise or
lower them with `RUST_LOG`, for example:

```bash
RUST_LOG=zmaeeemu_core=debug zmaeeemu path/to/00000409.app --frames 30 --trace
```

`--trace` also logs guest service calls; keep it to single-applet runs.

## Command-line tools

All tools live in the `zmaeeemu-tools` package:

```bash
cargo build --release -p zmaeeemu-tools
```

### `zmaee_info`

```bash
zmaee_info <APP> [--dir]
```

Prints applet ID, version, flags, name, icon name, UID, activation fields,
declared screen range, selected screen size and payload size. `--dir` also
prints the companion applet directory layout.

### `zmaee_disasm`

```bash
zmaee_disasm <APP> [--start 0x188] [--count 64]
```

Disassembles `--count` ARM instructions starting at the guest address
`--start`. Because guest addresses equal file offsets, `0x188` is the applet
entry point.

### `zmaee_headless`

```bash
zmaee_headless <APP> [--screen WxH] [--frames N] [--keys SCRIPT]
               [--touch SCRIPT] [--save-dir DIR] [--trace] [--screenshot PATH]
```

Boots one applet without a window (default 30 frames), replays scripted input,
composites the final frame, prints `frame WxH, nonblack/total non-black
pixels, guest call failures, traps` and the unknown-slot list, and optionally
writes a PNG screenshot.

### `zmaee_regress`

```bash
zmaee_regress <ROOT> [--frames N] [--keys SCRIPT] [--touch SCRIPT]
              [--save-dir DIR] [--screen WxH] [--shots DIR]
              [--slots] [--strict] [--strict-calls] [--trace]
```

`<ROOT>` may be a single `.app` file or a directory of applets; for a
directory it collects `.app` files directly inside it and the first `.app`
(sorted by filename) in each first-level subdirectory. It runs every applet
with the same script, creates `<save-dir>/<applet>/` for per-applet saves and
prints boot status, non-black pixel count, failed guest calls, peak heap,
unknown slots and a summary line.

- `--strict` fails with a non-zero exit when any applet fails to boot.
- `--strict-calls` also fails when any applet has failed guest calls or does
  not boot.
- `--shots DIR` writes one PNG per applet.
- `--slots` prints the busiest service slots for each applet.

## Scripted input syntax

Both `zmaee_headless` and `zmaee_regress` accept `--keys` and `--touch`. Frame
numbers are one-based and must be within `1..=frames`.

- `--keys '20:down:25;22:up:25'` presses key code 25 (OK/centre) down on frame
  20 and releases it on frame 22. The action is `down` or `up`; the key code
  is the MTK code received by the guest. Omit the frame prefix
  (`down:25;up:25`) to schedule both events on frame 1.
- `--touch '10:120,160;12:150,160;14:up'` starts a contact at guest pixel
  (120, 160) on frame 10, moves it to (150, 160) on frame 12 and lifts it on
  frame 14. The contact stays down between samples; duplicate touch frames in
  one script are rejected.

When keys and touch are scheduled on the same frame, key events are delivered
before the pointer update. See [Game Compatibility](Game-Compatibility.md) for
the full regression commands and observed results.

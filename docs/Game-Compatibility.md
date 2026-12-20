# Game Compatibility

## Verification criteria

Compatibility reports in this page are limited to what a scripted run
demonstrates. A run is _clean_ when every guest call returns to the stop
sentinel within its instruction budget, but a clean run is **not** a
playability rating: unimplemented service semantics, corrupted graphics,
stuck loading screens or unresponsive input can all occur with zero failed
guest calls.

The validation corpus contains 25 `.app` applets (some rows below cover two
or three versions of the same title). All 25 register an event handler
through the boot handshake. Results were recorded on Windows x64 using a
Release build with default screen sizes and fresh save directories per run:

| Run | Script | Clean applets | Final frame with multiple colours |
|---|---|---:|---:|
| Idle | 30 frames, no input | 25 / 25 | 24 / 25 |
| Keys | 75 frames, first key script | 25 / 25 | 25 / 25 |
| Extended keys | 240 frames, extended script | 25 / 25 | 25 / 25 |

Call failures count abnormal jumps, CPU faults and exhausted instruction
budgets. The screenshots below are curated captures from these runs and the
drag check; the observations describe only the tested inputs and frames.

## Reproducing the batch runs

Each run must use a fresh save directory. `zmaee_regress` inspects `.app`
files directly under the given directory and the first `.app` (by filename)
inside each first-level subdirectory. The second script presses OK on frames
20 and 40 and Down on frame 55. The third continues pressing OK every 30
frames.

```sh
cargo build --release -p zmaeeemu-tools
target/release/zmaee_regress path/to/applets --save-dir saves30 --frames 30 --shots frames30 --strict-calls
target/release/zmaee_regress path/to/applets --save-dir saves75 --frames 75 --keys "20:down:25;22:up:25;40:down:25;42:up:25;55:down:14;58:up:14" --shots frames75 --strict-calls
target/release/zmaee_regress path/to/applets --save-dir saves240 --frames 240 --keys "20:down:25;22:up:25;40:down:25;42:up:25;55:down:14;58:up:14;90:down:25;92:up:25;120:down:25;122:up:25;150:down:25;152:up:25;180:down:25;182:up:25;210:down:25;212:up:25" --shots frames240 --strict-calls
```

Add `--slots` to print the busiest service slots per applet, or `--screen
WxH` to override the screen size for every applet.

## Observed results at frame 75

| Application | Failed calls | Observations |
|---|---:|---|
| [跑跑卡丁](images/00000001.png) | 0 | Continue, car-upgrade and reset game menus visible |
| [古墓寻秦](images/000003e8.png) | 0 | Character, scene and status bar visible |
| [QQ 跑车](images/00000400.png) | 0 | Scene and status bar visible |
| 大话西游 | 0 | Opening story text visible on black background |
| 号码归属 (three versions) | 0 each | Input fields visible; background and text incomplete |
| 雷电 (two versions) | 0 each | Intro text visible; background missing |
| [雷霆战机](images/00000409.png) | 0 | Reaches the flight screen |
| 君临天下 | 0 | Intro text visible |
| [反恐风暴](images/00000434.png) | 0 | In battle scene; helicopter and crosshair visible |
| 仙剑奇侠传 | 0 | Shows unpacking 6/6 with partially corrupted images; still not in game at frame 240 |
| [火焰纹章](images/00000440.png) | 0 | Save-slot screen shows empty saves |
| 象棋新说 | 0 | Board visible; piece images corrupted |
| 蛋大冒险 | 0 | Scene and countdown visible |
| 华容道 | 0 | Opening screen and dialogue visible |
| [猛男下楼](images/00000501.png) | 0 | Character, platforms and health visible |
| [恶魔城](images/00000504.png) | 0 | Character and map visible; dialogue text incomplete |
| 千炮捕鱼 | 0 | Level objective visible; background colour and some tiles wrong |
| 新还猪格格 | 0 | Reaches the sound-selection screen |
| 珠联璧合 | 0 | Level-selection menu visible |
| 合金弹头 | 0 | Mission briefing visible; some text spacing is wrong |
| [三国情仇](images/00001b62.png) | 0 | Scene, characters and Chinese dialogue visible |
| 地下城极限勇士 | 0 | Reaches the sound-settings screen |

## Extended to frame 240

[合金弹头](images/000005f9-240.png) leaves the mission briefing for a beach
scene. 千炮捕鱼 shows fish, with the background still bright purple. 大话西游
and 跑跑卡丁 have overlapping text. 火焰纹章 remains on the empty save
screen. 仙剑奇侠传 still reports unpacking 6/6.

## Touch and drag verification

雷霆战机 enters the flight screen after two OK presses. The touch script
below starts a drag toward the upper right on frame 95 and lifts on frame
116. Remove `--touch` and its argument (and use a different save directory
and screenshot filename) for the control run. Both runs advance to frame 125
with zero failed guest calls.

```sh
target/release/zmaee_headless path/to/game.app --save-dir drag-save --frames 125 --keys "20:down:25;22:up:25;40:down:25;42:up:25" --touch "95:120,287;100:140,267;105:160,247;110:180,227;115:200,207;116:up" --screenshot drag.png
```

| OK presses only | OK presses then drag toward upper right |
|---|---|
| ![Player plane at lower centre](images/00000409-still.png) | ![Player plane moved to lower right](images/00000409-drag.png) |

## Known limitations

- Audio output and save states are not implemented.
- Several titles still have visual defects, text overlap/spacing issues,
  corrupted or missing bitmaps, or remain on loading/briefing screens.
- Extended library requests and unsupported service slots return diagnostic
  trap-backed guest objects or neutral values; they do not load host code or
  perform purchases or network access.
- The standalone frontend and libretro core both offer an optional virtual
  phone keypad (`--virtual-keypad` / `Virtual Keypad` core option); keyboard,
  RetroPad and pointer input are described in
  [Standalone Emulator](Standalone-Emulator.md) and
  [RetroArch Core](RetroArch-Core.md).
- Applets must be unpacked with their companion resources; see
  [Game File Formats](Game-File-Formats.md#companion-resources).

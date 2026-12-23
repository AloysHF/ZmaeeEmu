# EmulatorJS Core (Browser)

ZmaeeEmu can be built as an [EmulatorJS](https://emulatorjs.org) core. The
build follows EmulatorJS's own pipeline: the Rust libretro core is compiled
for `wasm32-unknown-emscripten`, linked against the pinned
`EmulatorJS/RetroArch` fork with `Makefile.emulatorjs`, and packaged as the
`zmaeeemu-wasm.data` / `zmaeeemu-legacy-wasm.data` bundles that an EmulatorJS
page loads at runtime.

The core runs the same machine as the standalone emulator and RetroArch core
in the browser's Emscripten virtual filesystem. The project site deployment
(`.github/workflows/pages.yml`) stages the EmulatorJS runtime and this core
bundle under `site/data/` from the rolling `nightly-build` release. The site's
`play.html` page loads `data/loader.js` with `EJS_core = "zmaeeemu"` and lets
the visitor pick a local self-contained ZIP or `.app` file; the page itself
has not been exercised with applet files in a browser as part of the recorded
verification.

## What you get

The `build-emulatorjs` job in `.github/workflows/nightly-build.yml` and
`.github/workflows/release.yml` produces one package; the nightly workflow
publishes it in the rolling `nightly-build` prerelease and the release
workflow attaches it to tagged releases:

| File | Contents |
|------|----------|
| `zmaeeemu-emulatorjs.zip` | Both core variants, the build report `cores/reports/zmaeeemu.json`, `core.json`, `build.json`, `license.txt` and a README |

The two `.data` files stay separate inside the ZIP: EmulatorJS requests
`zmaeeemu-wasm.data` or `zmaeeemu-legacy-wasm.data` by name depending on
WebGL2 support, so one bundle cannot serve both cases.

The bundle is laid out like this:

```
zmaeeemu-emulatorjs.zip
├── cores/
│   ├── zmaeeemu-wasm.data
│   ├── zmaeeemu-legacy-wasm.data
│   └── reports/zmaeeemu.json
├── core.json
├── build.json
├── license.txt
└── README.md
```

The `.data` files are produced by EmulatorJS's own `build-emulatorjs.sh` from
the linked core; this repository's script then adds `core.json`, `build.json`
and `license.txt` to each 7z archive. `core.json` identifies the core as
`ZmaeeEmu` with the `app` extension, enables `defaultWebGL2`, disables
EmulatorJS's save-file handling (`"save": false`), and records the license and
repository. `build.json` records the minimum EmulatorJS version (`4.2.3` by
default), the build start/end times and the pinned RetroArch commit.

## Install into a site

EmulatorJS always fetches cores from `<EJS_pathtodata>cores/`, so host the
runtime yourself (or use a pinned CDN copy) and copy the bundle's `cores/`
directory beside it:

```
data/
├── loader.js
├── emulator.min.js
├── emulator.min.css
├── compression/
│   ├── extract7z.js       # extracts the core .data archive
│   └── extractzip.js
└── cores/
    ├── zmaeeemu-wasm.data
    ├── zmaeeemu-legacy-wasm.data
    └── reports/zmaeeemu.json
```

The runtime must be EmulatorJS 4.2.3 or newer, matching `minimumEJSVersion` in
`build.json`. Keep the `cores/` directory when upgrading the EmulatorJS
runtime.

## Use

```html
<div id="game"></div>
<script>
  EJS_player = "#game";
  EJS_core = "zmaeeemu";
  EJS_gameUrl = "games/your-game.app";
  EJS_gameName = "your-game.app";
  EJS_pathtodata = "data/";
  EJS_startOnLoaded = false;
</script>
<script src="data/loader.js"></script>
```

The core requires a real file in the virtual filesystem
(`need_fullpath = true`) and does not unpack archives: the file manager
resolves sibling resources relative to the `.app` path it is given. A bare
`.app` uploaded on its own may boot but fail to load images, fonts or data;
applets with external resources need their `res/`, `data/`, resource packs and
bitmap/icon files mounted alongside the applet in the layout it expects. How
those extra files are placed in the wasm filesystem depends on the EmulatorJS
host page.

Guest file writes stay in the in-memory filesystem — under the frontend's
save directory when it provides one, otherwise under the wasm temporary
directory — and are lost when the page is reloaded.

## Rendering

The core presents RGB565 frames at the applet's active screen size (default
240×320, declared range clamped to at most 1024×1024) at 20 fps
(`FRAME_MS = 50`). The `wasm` bundle targets WebGL2 (`defaultWebGL2: true`);
the `legacy` bundle targets WebGL1. EmulatorJS scales the output to fit the
page; pixel-art applications look best with nearest-neighbor scaling. The core
produces no audio (`sample_rate` is `0.0`).

## Controls

EmulatorJS maps its virtual gamepad, keyboard and touch controls onto the
libretro RetroPad, so the core's [RetroPad mapping](RetroArch-Core.md#retropad)
determines the guest key:

| EmulatorJS / RetroPad input | Guest key |
|-----------------------------|-----------|
| D-pad, left/right sticks | Direction keys |
| Start | OK / centre key (MTK 25) |
| A | Left soft key (MTK 10) |
| B | Right soft key (MTK 11) |
| X | `*` (MTK 20) |
| Y | `#` (MTK 21) |
| L | Call key (MTK 17) |
| Hold L3 + D-pad/sticks | Digits 1–4 (up, down, left, right) |
| Hold L3 + A/B/X/Y | Digits 5 / 6 / 7 / 8 |
| Hold L3 + Start | Digit 9 |
| Hold L3 + L | Digit 0 |

The core also polls the libretro keyboard device (`0`–`9`, arrows, Enter, X,
Z, S, A, Q) and the pointer device on port 0, as described under
[RetroArch Core controls](RetroArch-Core.md#controls); whether raw keyboard
and pointer events reach the core depends on the EmulatorJS runtime and its
control settings. The core exposes the `Virtual Keypad` core option (disabled
by default) which draws a clickable 20-key phone keypad around the game (a
dock below in portrait, side rails in landscape); whether the
EmulatorJS UI exposes that option and forwards pointer clicks depends on the
host build.

## Saves and states

Applications do not have battery-backed save RAM in this core, so `core.json`
sets `"save": false` to hide EmulatorJS's save-file buttons. Libretro save
states are not implemented (`savestate = false`, `retro_serialize_size`
returns `0`), so EmulatorJS save states cannot work either. Guest writes stay
in the page's memory while it is loaded.

## Building the bundle

The `build-emulatorjs` job in both `.github/workflows/nightly-build.yml` and
`.github/workflows/release.yml` runs this automatically with Rust
`nightly-2026-09-10` (with `rust-src`), Emscripten SDK
`3.1.74`, `p7zip-full` and `zip`. To build locally you need an activated
[emsdk](https://emscripten.org/docs/getting_started/downloads.html) (`emmake`
and `emcc` in `PATH`), `7z`, `zip`, `git`, and the pinned nightly toolchain:

```bash
# Rust's prebuilt emscripten stdlib carries wasm exception handling, which
# Binaryen's Asyncify pass rejects. Rebuild std with panic=abort instead.
cargo +nightly build -p zmaeeemu-libretro \
  --target wasm32-unknown-emscripten --profile wasm-release \
  -Zbuild-std=std,panic_abort

scripts/build-emulatorjs-core.sh
```

The script accepts `--core <libzmaeeemu.a>`, `--out <dir>`, `--work-dir <dir>`
and `--retroarch-ref <sha>`; `--help` prints the usage. By default it fetches
the pinned `EmulatorJS/RetroArch` commit
(`86f72a39736b1fa351ca296d16f568e99e11a34f`) into
`target/emulatorjs-build`, links the archive into
`RetroArch/emulatorjs/zmaeeemu_libretro_emscripten.bc`, runs the WebGL2 and
legacy builds, and writes `out/zmaeeemu-emulatorjs.zip` (`out/emulatorjs/` is
the staging directory). `--work-dir` moves the RetroArch checkout out of
`target/`, which matters on CI because `rust-cache` restores `target/` without
the checkout's `.git`; the script also removes a stale checkout that has no
`.git` before reusing it.

The `.data` files are 7z archives, so the host page's EmulatorJS runtime needs
its 7z extraction script (`compression/extract7z.js`) available alongside the
core files.

## Verification and limitations

- The core logic is the same machine verified through the headless runner and
  the RetroArch core (see [Game Compatibility](Game-Compatibility.md)); the
  wasm bundle itself has not been exercised in a browser as part of the
  recorded verification.
- No audio: the core reports no audio output and `sample_rate` is `0.0`.
- No save states and no persistent saves in the browser: guest writes stay in
  the page's memory.
- The `Virtual Keypad` core option is disabled by default; digits and symbols
  are reachable through RetroPad, the libretro keyboard device if the
  EmulatorJS runtime forwards it, or the virtual keypad when the frontend
  exposes the core option and forwards pointer clicks.
- Applets with companion resources require those files to be mounted next to
  the `.app` in the virtual filesystem.

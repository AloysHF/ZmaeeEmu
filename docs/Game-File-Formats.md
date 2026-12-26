# ZMAEE Application Format

A ZMAEE `.app` file has a little-endian header followed by native code.
The guest sees a 392-byte (`0x188`) header at address zero and the first
instruction at `0x188`. Most packages use position-dependent ARM/Thumb code.
The loader also recognizes position-independent MIPS16 images.

## Header

| Offset | Size | Field | Notes |
|---:|---:|---|---|
| `0x000` | 4 | Applet ID | Also identifies the per-applet save directory |
| `0x004` | 4 | Version | |
| `0x008` | 4 | Flags | |
| `0x00C` | 4 | Payload length | Must not exceed the remaining file bytes |
| `0x010` | 4 | Global offset table | Payload-relative offset in MIPS16 images, otherwise reserved |
| `0x014` | 32 | Application name | NUL-padded string; must not be empty |
| `0x034` | 32 | Icon name | NUL-padded string |
| `0x054` | 32 | Reserved | |
| `0x074` | 16 | Program UID | Opaque bytes |
| `0x084` | 4 | Activation type | |
| `0x088` | 16 | Activation key | Opaque bytes |
| `0x098`–`0x173` | 220 | Unknown data | Retained in guest memory |
| `0x174` | 4 | Minimum width | Pixels |
| `0x178` | 4 | Minimum height | Pixels |
| `0x17C` | 4 | Maximum width | Pixels |
| `0x180` | 4 | Maximum height | Pixels |
| `0x184` | 4 | Unknown field | Retained in guest memory |

Loading rejects files shorter than `0x188`, payload lengths larger than the
remaining file data, and empty application names. Extra trailing bytes after
the payload are ignored.

Some ARM images contain two additional zero bytes before the UID. The
loader removes this padding in memory only when the length, shifted
metadata and ARM branch at file offset `0x18A` agree. This restores the
field offsets above and keeps guest code at its linked addresses.

`zmaee_info <app.app>` prints the parsed metadata, the selected screen size
and optionally the companion directory layout (`--dir`).

## Payload mapping

- ARM/Thumb payload bytes normally follow the normalized header unchanged.
  A second ARM layout has eight reserved bytes before the screen dimensions
  and a shortened literal pool. The loader checks the shifted dimensions,
  entry branch and root getter. It inserts zeroes after the last return
  before the shell wrapper only if calls in both directions agree on the
  missing length. This restores branch targets in memory. Missing text or
  other literal data cannot be recovered from the padding.
- Libraries loaded through the guest shell can have an empty name field.
  Standalone applets still require a name.
- A MIPS16 global offset table starts with the words `0` and `0x80000000`.
  Local page references and function pointers move with the payload.
  Imports use `0xF0000000 | index` and resolve to guest service traps.
  The final word counts the preceding pairs of byte offsets and lengths
  identifying additional pointer ranges. These ranges must be word aligned
  and entirely before the table.
- Execution normally starts at `0x188` with the platform boot registers
  described in [Architecture](architecture.md#boot-flow). Some ARM images
  contain both a diagnostic entry and an embedded application. The loader
  recognizes two registration stubs with null reference methods, the first
  using a local handler and the second resolving its handler through a
  PC-relative literal. It selects the second stub only when the target is
  aligned, starts with an ARM register save and lies between the two stubs.
  Missing or ambiguous matches keep the original entry. The file and mapped
  instructions remain unchanged.

## Screen size selection

The default screen is 240×320 when the applet's declared range accepts it.
An explicit frontend override (`--screen WxH` or libretro content geometry)
takes precedence. The chosen size is then clamped:

1. Minimum width/height are limited to `1..=1024`.
2. Maximum width/height are at least the minimum.
3. Width and height are clamped into `[min, max]` with an additional
   `1024`-pixel upper bound.

The resulting geometry drives the framebuffer, layer bounds, pointer
clamping, screenshot dimensions and libretro video geometry. There is no
resolution database and package or folder names never affect screen size.

## Companion resources

Keep the `.app` and its companion files in their original directory
structure. Applets can request resources from their own directory and from
shared platform trees:

- the applet's directory (`res/`, `*.zmr`, `*.zbmp`, label and data files),
- the parent platform root directory,
- the platform root's `data/` directory,
- the applet's `app_list/` subdirectory.

Lookup details and save-overlay precedence are described in
[Architecture](architecture.md#guest-filesystem-and-saves). Resource
containers such as `.zmr` packs are opened by the applet through the file
manager or CBK resource-file factory and served as raw bytes; the core never
modifies the original files. Writes always go to the save directory.

The parent of the applet directory is treated as the platform root, so the
usual layout is:

```
<platform-root>/
├── lib/          # shared platform libraries
├── data/         # shared platform data
├── app_list/     # applet list metadata
└── <applet-id>/
    ├── <applet>.app
    ├── res/      # applet resources
    └── *.zmr / *.zbmp / *.dat / *.txt
```

Because the platform root can be read for shared resources, run only trusted
applets and keep untrusted content in an isolated directory.

## Save data

Guest writes are stored as ordinary host files under the save directory,
mirroring the guest-relative path. There is no container or encryption layer:

- A save file takes priority over the original read-only resource on open.
- Multiple handles to the same save path keep independent read/write cursors;
  writes update the shared data seen by other handles.
- Read-only opens report a missing save as a null handle instead of creating
  an empty file.
- Dirty files are flushed when the machine is dropped or reset (`Reset` in
  libretro flushes saves before rebooting).

The default standalone/libretro save root is
`<temp>/zmaeeemu-saves/<applet-id>/` unless `--save-dir` or the frontend save
directory is supplied. Libretro places saves under
`<frontend-save-dir>/zmaeeemu/<applet-id>/`.

## Image and bitmap resources

`IImage.SetData` accepts either a resource filename resolved through the
guest filesystem or inline encoded bytes starting with a recognised image
signature. Supported image data:

| Format | Detection |
|---|---|
| PNG | `89 50 4E 47 0D 0A 1A 0A` |
| JPEG | `FF D8` |
| GIF | `GIF8` |
| BMP | `BM` |
| Platform bitmap (`ZMBM` / `.zbmp`) | `5A 4D 42 4D` (`ZMBM`) |

A `ZMBM` bitmap carries a 20-byte header followed by pixel bytes and an
optional palette:

| Offset | Size | Field |
|---:|---:|---|
| `0x00` | 4 | Magic `ZMBM` |
| `0x04` | 4 | Packed dimensions: low 16 bits width, high 16 bits height |
| `0x08` | 4 | Low 16 bits colour format (`0..=4`), high 16 bits palette flag |
| `0x0C` | 4 | Transparent colour key |
| `0x10` | 4 | Palette size in bytes (present when the palette flag is set) |
| `0x14` | — | Raw pixel data, then optional palette bytes |

Colour formats map to `1, 2, 4, 4, 4` bytes per pixel. Decoding uses the
format-specific transparency key and produces RGBA pixels for drawing and
`IBitmap` output.

An `IBitmap` object exposes its 32-byte guest header at `object + 8` (width,
height, format, transparent colour, palette flag, palette pointer, palette
size, pixel pointer, palette/buffer size). `Decode` returns a bitmap object
and writes `{bitmap, 0, width, height}` to the caller's output block.

## Libretro content

The libretro core requires a real `.app` path (`need_fullpath = true`) and
does not extract archives. Loading an applet from an unpacked directory lets
the guest filesystem resolve sibling resources and platform trees. See
[RetroArch Core](RetroArch-Core.md).

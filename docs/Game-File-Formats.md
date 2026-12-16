# ZMAEE Application Format

A ZMAEE `.app` file starts with a 392-byte (`0x188`) header followed by a position-dependent ARM payload. Integer header fields are little-endian. Guest addresses inside the image correspond to file offsets, so the first payload instruction is at guest address `0x188`.

| Offset | Field |
|---|---|
| `0x000` | Applet ID |
| `0x004` | Version |
| `0x008` | Flags |
| `0x00c` | Payload length |
| `0x014` | Application name (32 bytes) |
| `0x034` | Icon name (32 bytes) |
| `0x074` | Program UID (16 bytes) |
| `0x084` | Activation type |
| `0x088` | Activation key (16 bytes) |
| `0x174`–`0x180` | Minimum width and height, then maximum width and height |

Keep the `.app` and its companion files in their original directory structure. Applets can request resources from their own directory and shared platform directories.

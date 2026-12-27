# CHK: the map

A map's terrain, start locations, mineral fields, geysers and preplaced units are stored in a CHK file.
The simulator needs it to know where every resource is, which tiles can be walked and built on, and which
tileset to read.

A CHK reaches the simulator in two ways:

- inside a replay, in the section that follows the commands. The replay reader skips it today
  (`crates/replay/src/container.rs`); the simulator reads it;
- inside a map file (`.scm`, `.scx`), an MPQ archive ([mpq.md](mpq.md)) that holds it as
  `staredit\scenario.chk`.

Source: the PyMS file format definitions ([sources.md](../sources.md)).

## Layout

| Identifier | Requirement |
| --- | --- |
| FMT-CHK-001 | A CHK is a sequence of **sections**. Each starts with an 8-byte header: a 4-byte name (ASCII, padded with spaces, such as `DIM `) and a `u32` length, little-endian; the section's data follows. |
| FMT-CHK-002 | Reading stops when fewer than 8 bytes remain. A section whose length runs past the end of the file is cut at the end of the file. |
| FMT-CHK-003 | A name can appear more than once. The reader keeps the last occurrence, as PyMS does; how the game treats each repeated section is checked with real maps and recorded here. |
| FMT-CHK-003a | `MTXM` is an exception: repeated `MTXM` sections are laid over each other in the order of the file, each writing its values from the first tile, so a shorter later section only replaces the start of the terrain. Protected maps use it (a copy of Fighting Spirit 1.4 has three). |
| FMT-CHK-004 | Sections with unknown names are skipped. |
| FMT-CHK-005 | Every value is little-endian. |

## Sections the simulation reads

| Section | Data | Requirement |
| --- | --- | --- |
| `VER ` | `u16` format version: 57 beta, 59 StarCraft 1.00, 63 StarCraft 1.04 and later, 205 Brood War | FMT-CHK-010 |
| `DIM ` | `u16` width, `u16` height, in tiles. Standard sizes are 64, 96, 128, 192 and 256 | FMT-CHK-011 |
| `ERA ` | `u16` tileset: 0 badlands, 1 space platform, 2 installation, 3 ash world, 4 jungle, 5 desert, 6 arctic (ice), 7 twilight | FMT-CHK-012 |
| `OWNR` | 12 `u8`, one per player slot: 0 inactive, 3 rescuable, 5 computer, 6 human, 7 neutral (1, 2 and 8 are invalid) | FMT-CHK-013 |
| `SIDE` | 12 `u8`, one per slot: 0 Zerg, 1 Terran, 2 Protoss, 5 user select, 6 random, 7 inactive | FMT-CHK-014 |
| `MTXM` | the terrain: one `u16` per tile, row by row, `width × height` values | FMT-CHK-015 |
| `UNIT` | preplaced units, 36 bytes each | FMT-CHK-016 |
| `THG2` | doodads and sprites placed on the map, 10 bytes each | FMT-CHK-017 |

| Identifier | Requirement |
| --- | --- |
| FMT-CHK-015a | In an `MTXM` value, the upper 12 bits are the tile group (an entry of the tileset's `.cv5`, [tileset.md](tileset.md)) and the lower 4 bits the MegaTile within the group. |
| FMT-CHK-015b | An `MTXM` section shorter than `width × height` values is completed with zeros. |

### `UNIT` record (36 bytes)

| Offset | Type | Field |
| --- | --- | --- |
| 0 | `u32` | instance id |
| 4 | `u16` | x position, in pixels |
| 6 | `u16` | y position, in pixels |
| 8 | `u16` | unit type (`units.dat` entry) |
| 10 | `u16` | relation type (bit 9: Nydus link, bit 10: add-on link) |
| 12 | `u16` | which special states are set (bit 0 cloaked, 1 burrowed, 2 in transit, 3 hallucinated, 4 invincible) |
| 14 | `u16` | which properties are set (bit 0 owner, 1 hit points, 2 shields, 3 energy, 4 resources, 5 hangar) |
| 16 | `u8` | owner (player slot) |
| 17 | `u8` | hit points |
| 18 | `u8` | shields |
| 19 | `u8` | energy |
| 20 | `u32` | resource amount |
| 24 | `u16` | units in hangar |
| 26 | `u16` | special states |
| 28 | 4 bytes | unused |
| 32 | `u32` | instance id of the related unit |

Mineral fields and geysers are `UNIT` records; their amount is the resource field. Start locations are
`UNIT` records of the start location type. How hit points, shields and energy are scaled is checked against
real maps and specified in `mechanics/map.md`.

### `THG2` record (10 bytes)

| Offset | Type | Field |
| --- | --- | --- |
| 0 | `u16` | doodad or sprite id |
| 2 | `u16` | x position |
| 4 | `u16` | y position |
| 6 | `u8` | owner |
| 7 | 1 byte | unused |
| 8 | `u16` | flags (bit 12: a sprite; bit 15: disabled) |

## Other sections

The remaining sections (`TYPE`, `IVER`, `IVE2`, `VCOD`, `IOWN`, `PUNI`, `UPGR`, `PTEC`, `TILE`, `DD2 `, `MASK`,
`STR `, `UPRP`, `UPUS`, `MRGN`, `TRIG`, `MBRF`, `SPRP`, `FORC`, `WAV `, `UNIS`, `UPGS`, `TECS`, `SWNM`, `COLR`,
`PUPx`, `PTEx`, `UNIx`, `UPGx`, `TECx`) hold editor data, triggers, briefings, strings and per-map unit,
upgrade and technology settings. Each
section is specified when a mechanic needs it.

## Validation

- Every map of the corpus replays decodes: dimensions, tileset, terrain of the right size, units.
- The mineral fields, geysers and start locations match the map as shown by the game.

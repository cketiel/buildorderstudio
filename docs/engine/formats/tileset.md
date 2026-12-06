# Tileset files

A tileset is the terrain theme of a map. The simulation reads the files that say where units can walk,
where buildings can be placed and how high the ground is. Graphics files (`.vx4`, `.vr4`, `.wpe`) are not
needed.

Source: the PyMS documentation and file format definitions ([sources.md](../sources.md)).

## Files

Eight tilesets, under `tileset\` in the game's archives: `badlands`, `platform`, `install`, `ashworld`,
`jungle`, `desert`, `ice`, `twilight`. Each has `<name>.cv5`, `<name>.vf4`, `<name>.vx4`, `<name>.vr4`,
`<name>.wpe` and `<name>\dddata.bin`. Which tileset a map uses is stored in the map ([chk.md](chk.md)).

## `.cv5`: tile groups

| Identifier | Requirement |
| --- | --- |
| FMT-CV5-001 | A `.cv5` file is a sequence of tile groups of 52 bytes each, with no header: 26 `u16` values, little-endian. |
| FMT-CV5-002 | The values of a group are, in order: type, flags, four edge values (left, up, right, down), four piece values (left, up, right, down), and the 16 MegaTile indexes of the group. |
| FMT-CV5-003 | A group of type 1 is a doodad group. In it, the edge and piece values hold the doodad's settings instead: overlay id, a value used by Remastered, string id, an unknown value, the doodad's index in `dddata.bin`, its width and its height in MegaTiles, and an unknown value. |
| FMT-CV5-004 | A tileset holds at most 4096 groups. |

### Group flags

| Bit | Meaning |
| --- | --- |
| `0x0001` | Walkable |
| `0x0004` | Unwalkable |
| `0x0010` | Has doodad cover |
| `0x0040` | Creep |
| `0x0080` | Unbuildable |
| `0x0100` | Blocks view |
| `0x0200` | Mid ground |
| `0x0400` | High ground |
| `0x0800` | Occupied |
| `0x1000` | Receding creep (in a doodad group: has a sprite overlay) |
| `0x2000` | Cliff edge (in a doodad group: has a unit overlay) |
| `0x4000` | Temporary creep (in a doodad group: overlay flipped) |
| `0x8000` | Start locations and beacons can be placed |

PyMS reports that the game recomputes the walkable, unwalkable, blocks-view, height and cliff-edge bits
from the `.vf4` flags. How the game derives a tile's flags is specified in `mechanics/map.md` and checked
against real maps.

## `.vf4`: MiniTile flags

| Identifier | Requirement |
| --- | --- |
| FMT-VF4-001 | A `.vf4` file is a sequence of records of 32 bytes, one per MegaTile, with no header: 16 `u16` values, one per MiniTile of the MegaTile's 4 × 4 grid. |
| FMT-VF4-002 | The order of the 16 MiniTiles within a record is checked against a real tileset by the reader's tests. |

| Bit | Meaning |
| --- | --- |
| `0x0001` | Walkable |
| `0x0002` | Mid ground |
| `0x0004` | High ground |
| `0x0008` | Blocks sight |
| `0x0010` | Ramp |

## `dddata.bin`: doodad placement

| Identifier | Requirement |
| --- | --- |
| FMT-DDD-001 | A `dddata.bin` file is exactly 262 144 bytes: 512 doodads of 256 `u16` values (512 bytes) each. |
| FMT-DDD-002 | A doodad's 256 values describe the groups it places on the map, tile by tile. Their use is specified in `mechanics/map.md`. |

## `.vx4`: MegaTile graphics

Not used by the simulation. A record per MegaTile holds 16 MiniTile graphic references, each with a
horizontal-flip bit in its lowest bit.

## Validation

- Every `.cv5` and `.vf4` of a real installation has a size that is a whole number of records.
- Every `dddata.bin` is 262 144 bytes.
- The walkability of known map positions matches the game.

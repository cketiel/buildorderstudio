# Map

## Purpose

What the terrain allows: where ground units can walk, where buildings can stand, the height of the ground,
creep, and the doodads placed on the map. Pathfinding, construction and vision read it.

## Data

| Source | What it gives |
| --- | --- |
| CHK `DIM `, `ERA `, `MTXM`, `THG2`, `UNIT` | Size, tileset, terrain, doodads, preplaced units ([chk.md](../formats/chk.md)) |
| `.cv5` | Each tile group's flags: buildable, creep, height, occupied ([tileset.md](../formats/tileset.md)) |
| `.vf4` | Each MiniTile's flags: walkable, height, blocks sight, ramp |
| `dddata.bin` | How each doodad marks the tiles it covers |

## Requirements

| Identifier | Requirement | Source |
| --- | --- | --- |
| MAP-TIL-001 | A tile's group and MegaTile come from its `MTXM` value (FMT-CHK-015a); its group's `.cv5` entry gives the MegaTile index and the group's flags. | PyMS |
| MAP-TIL-002 | A MiniTile is walkable when its `.vf4` walkable bit is set. Its height is low, mid or high from the mid and high bits. | PyMS |
| MAP-TIL-003 | A tile is buildable unless its group has the unbuildable flag or something occupies it. *To be checked* with real maps. | PyMS; measurement |
| MAP-TIL-004 | PyMS reports that the game recomputes some `.cv5` flags from `.vf4`. Which flags, and how, is *to be checked* and recorded here. | PyMS |
| MAP-DOD-001 | Doodads of `THG2` and the doodad groups of the terrain mark tiles as occupied or unwalkable through `dddata.bin`. *To be checked*. | PyMS |
| MAP-CRP-001 | Creep spreads from Zerg buildings and recedes when they die, at rates that are *to be checked*. Creep decides where Zerg can build. | Measurement |
| MAP-STA-001 | In a melee game the town hall is centred on the start location, moved so that its corner falls on the tile grid; any unit under it is removed first. The 4 workers are made at the start location and each one goes to the nearest free place: on open ground, a row of 4 at 56 pixels below the town hall's centre, 24 pixels apart (x −48, −24, 0, +24), around a Hatchery the larvae take that place and the Drones stand around them, 48 pixels below and to the right. A Zerg Overlord is put 99 pixels left or right and 65 up or down from the start location, toward the centre of the map. A Hatchery has creep around it from the start. | Reference traces, 48 players |
| MAP-RES-001 | Mineral fields and geysers are the map's `UNIT` records of those types, with the amount of the record (ECO-DEP-001). | CHK |

## Validation

- Walkability and buildability of known positions on corpus maps match the game.

## Sources

PyMS ([sources.md](../sources.md)) and our measurements.

# The world

The world is everything the simulation tracks: the map, the players and the units, with their state on the
current frame. This page fixes the coordinate system and the containers. What each unit holds while it
works (orders, timers, cargo) is specified with the mechanic that uses it.

Sources: the formats in [formats/](../formats/) and the PyMS tileset documentation ([sources.md](../sources.md)).

## Space

| Identifier | Requirement |
| --- | --- |
| MDL-WLD-001 | Positions are in pixels, from the top-left corner of the map. x grows to the right and y grows down. Commands and the map's units give positions as `u16` pixels ([commands.md](commands.md), [chk.md](../formats/chk.md)). |
| MDL-WLD-002 | A **MiniTile** is 8 × 8 pixels. It is the grain of walkability and ground height (`.vf4`). |
| MDL-WLD-003 | A **tile** (MegaTile) is a 4 × 4 grid of MiniTiles, so 32 × 32 pixels. It is the grain of the terrain (`MTXM`), buildability and creep (`.cv5`). |
| MDL-WLD-004 | The map measures `width × height` tiles (`DIM `), so `32·width × 32·height` pixels. |
| MDL-WLD-005 | Building placement uses the tile grid. How a building's size in tiles relates to its position is specified in `mechanics/construction.md`. |

## Players

| Identifier | Requirement |
| --- | --- |
| MDL-WLD-010 | The world has 12 player slots, as `OWNR` and `SIDE` have 12 entries. Commands name the slot that issued them. |
| MDL-WLD-011 | Each player has a race, minerals, gas, supply used and supply available per race, and the research state of every technology and upgrade. These quantities are specified in `mechanics/economy.md`, `supply.md` and `research.md`. |
| MDL-WLD-012 | Which slot owns the map's neutral units (mineral fields, geysers, critters) is read from the map's `UNIT` records and checked on the corpus. |

## Units

| Identifier | Requirement |
| --- | --- |
| MDL-WLD-020 | The world holds a table of units. A unit's place in the table is its **index**. A command's unit tag carries the index in 11 bits and a recycle counter ([commands.md](commands.md)). |
| MDL-WLD-021 | When a unit is removed, its index can be given to a new unit, and the recycle counter changes. The size of the table, the order in which free indexes are reused and how the counter changes decide which unit a later command names. They are *to be checked* against replays, where a selection must name the units the player really had. |
| MDL-WLD-022 | The units of a game are, in order, the map's preplaced units and then those created during the game. Which `UNIT` records create units in a melee game, and how each player's starting units appear, is specified in `mechanics/map.md`. |
| MDL-WLD-023 | Every unit has a type (`units.dat` entry), an owner, a position, hit points and its current order. The rest of its state belongs to the mechanics. |

## Determinism

| Identifier | Requirement |
| --- | --- |
| MDL-WLD-030 | The world's state after a frame depends only on its state before the frame and the frame's commands. |
| MDL-WLD-031 | Units are visited in a defined order in every phase. That order is part of the phase order ([frame.md](frame.md)). |

## Validation

- The map size in pixels, and the tile of every preplaced unit, match the CHK.
- Selections in replays always name units that exist in the simulation (MDL-WLD-021).

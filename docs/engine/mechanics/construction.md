# Construction

## Purpose

How buildings are placed and built by each race: the worker's trip, where a building can stand, when
construction starts, how long it takes and what a cancel returns. Add-ons and buildings that morph from other
buildings are included. This mechanic replaces approximation A2 and inference I6.

## Data

| File | What it gives |
| --- | --- |
| `units.dat` | Cost, `build_time`, size and placement settings of every building |
| `orders.dat` | The orders a worker runs to build |
| `iscript.bin` | The construction animations |
| CHK, tilesets | Buildable tiles, creep and terrain height ([tileset.md](../formats/tileset.md)) |

## Requirements

### Placing

| Identifier | Requirement | Source |
| --- | --- | --- |
| CON-PLC-001 | A Build command (`0x0C`) names the building type and a position ([commands.md](../model/commands.md)). How that position relates to the building's tiles is *to be checked*. | screp; measurement |
| CON-PLC-002 | A building can be placed only on buildable tiles with nothing in the way. Zerg buildings other than the Hatchery need creep, and Protoss buildings other than the Nexus and Pylon need power. These rules are *to be checked* in detail against the tile flags and the game. | `.cv5` flags; measurement |
| CON-PLC-003 | A town hall cannot be placed too close to resources. The distance is *to be checked*. | Measurement |
| CON-PLC-004 | When a placement fails on arrival, the worker stops and nothing is paid. *To be checked*. | I6; measurement |

### Building by race

| Identifier | Requirement | Source |
| --- | --- | --- |
| CON-RCE-001 | The ordered worker walks to the site with its movement and path (`movement.md`, `pathfinding.md`). Construction starts when it arrives, not when the command is given. | A2 |
| CON-RCE-002 | A Terran SCV stays and builds for the building's `build_time` plus 2 frames: its construction order lasted 602, 452, 1202 frames for buildings of 600, 450 and 1200. It cannot gather meanwhile. Where the 2 frames fall is *to be checked*. | Reference traces |
| CON-RCE-003 | A Protoss Probe starts a warp-in and is free right away. The building finishes after its `build_time` by itself. | *To be checked* |
| CON-RCE-004 | A Zerg Drone becomes the building. The player loses the Drone and its supply on the frame the building starts (1 frame later for an Extractor). | Reference traces, 254 buildings |
| CON-RCE-005 | For the three races the cost is paid when construction starts, when the worker reaches the place, not when the Build command is given. A Build command that is replaced before the worker arrives costs nothing. | Reference traces, 45 building types |

### Add-ons and morphing buildings

| Identifier | Requirement | Source |
| --- | --- | --- |
| CON-ADD-001 | An add-on is built by its Terran building, at a position fixed relative to it, for its `build_time`. *To be checked*. | Measurement |
| CON-MOR-001 | A building morph (`0x35`), such as Lair, Hive, Sunken Colony or Greater Spire, is specified in [production.md](production.md) (PRD-MOR-001). | Commands |

### Cancels

| Identifier | Requirement | Source |
| --- | --- | --- |
| CON-CAN-001 | Cancelling a building under construction returns 75 % of its cost (PRD-CAN-003). A Zerg building gives back a Drone, with the hit points the Drone had; an Extractor makes a new Drone. | Reference traces for the 75 %; the Zerg Drone is not seen in the corpus, *to be checked* |
| CON-CAN-002 | Cancel build (`0x18`) and cancel add-on (`0x34`) act on the selected building. | Commands |

## Place in the frame

The worker's trip runs with movement. Construction progress runs with the building's update in each frame
([frame.md](../model/frame.md)).

## Edge cases

- The same position ordered twice (I6).
- A worker killed or interrupted on its way.
- A unit standing on the site when the worker arrives.
- A Pylon destroyed while Protoss buildings warp in.

## Validation

- Construction start and end frames match the reference traces (A2).
- Buildings placed in the corpus exist where the commands put them.

## Sources

`units.dat`, `orders.dat`, `iscript.bin`, the map's tiles, our measurements, and the current model's code
([sources.md](../sources.md)).

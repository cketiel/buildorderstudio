# Pathfinding

## Purpose

How a ground unit finds its way around terrain, buildings and other units. Air units fly straight. For the
economy it decides each worker's trip; for construction, the walk to the site.

## Data

The map's walkability ([map.md](map.md)), buildings and units in the way, and each unit's size
(`units.dat` `unit_extents`).

## Requirements

| Identifier | Requirement | Source |
| --- | --- | --- |
| PTH-REG-001 | The walkable map is divided into regions. A long path is planned from region to region, then followed in short steps. The rules of the regions are *to be checked* by measurement. | Measurement |
| PTH-PTH-001 | A unit's path to a destination is the one the game chooses, not the shortest one. Every path the simulation computes is checked against measured positions. | Principle 4 ([README](../README.md)) |
| PTH-OBS-001 | Buildings block the tiles they stand on. Units avoid each other while moving (MOV-COL-001). | *To be checked* |
| PTH-SIZ-001 | A unit fits through a gap only if its extents fit. *To be checked*. | `units.dat`; measurement |
| PTH-AIR-001 | Air units move straight to their destination. *To be checked*. | Measurement |

## Validation

- Worker trips between each mineral field and its town hall, on corpus maps, match measured positions.
- Proxy and expansion trips match the frame on which construction starts.

## Sources

Our measurements ([validation.md](../validation.md)).

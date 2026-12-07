# Vision

## Purpose

What each player sees: sight ranges, fog of war, cloaking and detection. Vision affects which orders find
their targets (`obscured_order`) and what idle units attack.

## Data

| File | What it gives |
| --- | --- |
| `units.dat` | `sight_range`, detector and cloaking abilities (`special_ability_flags`) |
| `.vf4` | MiniTiles that block sight, and ground height |
| `orders.dat` | `obscured_order` |
| Commands | Shared vision (`0x0D`) |

## Requirements

| Identifier | Requirement | Source |
| --- | --- | --- |
| VIS-SGT-001 | A unit reveals the map around it within its `sight_range`. PyMS's hints measure it in tiles and warn that values above 11 crash the game. The exact shape is *to be checked*. | PyMS hints; measurement |
| VIS-SGT-002 | Lower ground does not see higher ground. *To be checked* with the `.vf4` height bits. | Measurement |
| VIS-FOG-001 | An order whose target is under fog of war becomes its `obscured_order`. | PyMS |
| VIS-CLK-001 | Cloaked and burrowed units can be targeted only where a detector of the attacking player sees them. *To be checked*. | Measurement |
| VIS-SHR-001 | Shared vision lets a player see what the slots in the command's mask see. | screp |

## Validation

- Orders turned into their obscured form in the reference traces match the simulation.

## Sources

PyMS ([sources.md](../sources.md)), screp, and our measurements.

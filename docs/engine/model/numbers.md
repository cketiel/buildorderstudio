# Numbers

The game computes with integers. To give the same result frame by frame, the simulator uses the same
representations and rounds the same way. It never uses floating point inside the simulation.

Sources: the DAT and iscript formats ([dat.md](../formats/dat.md), [iscript.md](../formats/iscript.md)).

## Requirements

| Identifier | Requirement |
| --- | --- |
| MDL-NUM-001 | The simulation uses integers only. Floating point is allowed only to show results, such as seconds or rates. |
| MDL-NUM-002 | Hit points are 24.8 fixed point: the value divided by 256 is the number of hit points shown (FMT-DAT-005). Damage and regeneration act on the fixed-point value. |
| MDL-NUM-003 | Supply is counted in half units, so a unit can cost half a supply (FMT-DAT-006). The cap and the values shown are the counted value divided by 2. |
| MDL-NUM-004 | Minerals and gas are whole numbers. |
| MDL-NUM-005 | Positions are whole pixels in commands and maps. Moving units may need a finer position. Its representation is specified in `mechanics/movement.md` from the units of `flingy.dat`'s speed and acceleration, which are *to be checked*. |
| MDL-NUM-006 | Directions are a byte. Animation scripts turn by "direction units" (`turncwise`, `setfldirect`). The number of directions in a full turn, and how a unit's graphic frames map to it, are *to be checked*. |
| MDL-NUM-007 | Every division is integer division, with the game's rounding. Each formula states its rounding where it is specified. |
| MDL-NUM-008 | Shields and energy use the representation that `units.dat` and the mechanics give them. It is *to be checked* whether it is the same as hit points. |

## Validation

- Hit points, shields and energy of units in reference traces match exactly, not approximately.
- No floating-point type appears in the `engine` crate outside display code.

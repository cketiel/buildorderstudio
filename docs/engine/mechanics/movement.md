# Movement

## Purpose

How units move from one point to another: speed, acceleration, stopping and turning. Paths around obstacles
are in `pathfinding.md`. For the economy, movement decides the length of every worker's trip (A1, A2).

## Data

| File | Field | Use (PyMS) |
| --- | --- | --- |
| `flingy.dat` | `speed` | Top speed |
| `flingy.dat` | `acceleration` | Added to or taken from the current speed each step, until top speed or 0 |
| `flingy.dat` | `halt_distance` | Distance from the destination at which a unit at top speed starts to slow down |
| `flingy.dat` | `turn_radius` | How quickly it turns |
| `flingy.dat` | `movement_control` | Whether movement follows `flingy.dat`, the animation script, or a partial mode used by projectiles |
| `units.dat` | The unit's flingy, its size and its elevation level | |
| `upgrades.dat` | Speed upgrades | |

## Requirements

| Identifier | Requirement | Source |
| --- | --- | --- |
| MOV-CTL-001 | With `flingy.dat` control, speed, acceleration, halt distance and turn radius drive the movement. With script control, these values are ignored and the unit moves only by the script's `move` commands (ANI-SIG-004). | PyMS |
| MOV-UNT-001 | PyMS shows `halt_distance` in pixels as the value divided by 256. | PyMS, FlingyTab |
| MOV-UNT-002 | PyMS shows `speed` in pixels per frame as the value × 3 / 320, and its hints describe a different scale. The real unit of `speed` and of `acceleration` is *to be checked* by measuring a unit's position frame by frame. | PyMS; measurement |
| MOV-UNT-003 | PyMS's hints state that, below top speed, the halt distance is computed as `speed² / (2 × acceleration)`. *To be checked*. | PyMS hints; measurement |
| MOV-MOV-001 | Each frame, a moving unit's speed changes by its acceleration toward its top speed, or toward 0 when it is within its halt distance. Its position moves by its speed in its direction. *To be checked*. | PyMS; measurement |
| MOV-MOV-002 | A unit turns toward its target direction by at most its turn rate per frame and moves only when it faces it closely enough. The rule is *to be checked*. | Measurement |
| MOV-MOV-003 | Positions finer than a pixel are kept while moving (MDL-NUM-005). | *To be checked* |
| MOV-COL-001 | Ground units push and avoid each other. The rules of collision are *to be checked* and specified with pathfinding. | Measurement |
| MOV-UPG-001 | Speed upgrades change top speed and acceleration by amounts that are *to be checked*. | Measurement |

## Place in the frame

Movement runs in the update phase, after orders set the destination ([frame.md](../model/frame.md)).

## Edge cases

- A new destination while the unit is turning or stopping.
- Units blocking a narrow passage.
- Workers stacking at a mineral field.

## Validation

- A worker's position, frame by frame, on a measured trip from a mineral field to its town hall matches the
  simulation.

## Sources

PyMS (PyDAT Flingy, `FlingyTab.py`, `Hints.txt`) ([sources.md](../sources.md)) and our measurements.

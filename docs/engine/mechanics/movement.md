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
| MOV-UPG-001 | Speed upgrades change top speed by the amounts under [Speeds](#speeds). How they change acceleration is *to be checked*. | Measurement |

## Speeds

Pixels a frame over a long move order on flat ground, after the first 80 frames, in one unit alone (measured
2026-12-28 by simulation, with each upgrade by itself). A unit on a long move slows down for one frame at each
corner of its way, so the average is under the speed of most frames: a Vulture moves 6.67 pixels in most frames and
10.00 with Ion Thrusters. On the maps, where the corners are fewer, a Vulture
with Ion Thrusters averages up to 9.7.

| Unit | Normal | Upgraded | By |
| --- | --- | --- | --- |
| Marine | 4.00 | 5.82 | Stim Packs |
| Ghost | 4.00 |  |  |
| Vulture | 6.40 | 9.13 | Ion Thrusters |
| Goliath | 4.57 |  |  |
| Siege Tank | 4.00 |  |  |
| SCV | 4.92 |  |  |
| Wraith | 6.67 |  |  |
| Science Vessel | 5.00 |  |  |
| Dropship | 5.47 |  |  |
| Battlecruiser | 2.50 |  |  |
| Firebat | 4.00 | 5.82 | Stim Packs |
| Medic | 4.00 |  |  |
| Valkyrie | 6.60 |  |  |
| Zergling | 5.49 | 7.84 | Metabolic Boost |
| Hydralisk | 3.67 | 5.50 | Muscular Augments |
| Ultralisk | 5.12 | 7.46 | Anabolic Synthesis |
| Drone | 4.92 |  |  |
| Overlord | 0.83 | 3.33 | Pneumatized Carapace |
| Mutalisk | 6.67 |  |  |
| Guardian | 2.50 |  |  |
| Queen | 6.67 |  |  |
| Defiler | 4.00 |  |  |
| Scourge | 6.67 |  |  |
| Infested Terran | 5.82 |  |  |
| Devourer | 5.00 |  |  |
| Lurker | 5.82 |  |  |
| Corsair | 6.67 |  |  |
| Dark Templar | 4.92 |  |  |
| Dark Archon | 4.92 |  |  |
| Probe | 4.92 |  |  |
| Zealot | 4.00 | 5.82 | Leg Enhancements |
| Dragoon | 5.00 |  |  |
| High Templar | 3.20 |  |  |
| Archon | 4.92 |  |  |
| Shuttle | 4.43 | 6.64 | Gravitic Drive |
| Scout | 5.00 | 6.67 | Gravitic Thrusters |
| Arbiter | 5.00 |  |  |
| Carrier | 3.33 |  |  |
| Reaver | 1.78 |  |  |
| Observer | 3.33 | 5.00 | Gravitic Boosters |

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

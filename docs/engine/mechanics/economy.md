# Economy

## Purpose

How workers gather minerals and gas and bring them back, and how resources run out. This mechanic replaces
the estimated income of the current model (approximations A1 and A4, [current-model.md](../current-model.md)).
That makes it the mechanic with the most effect on the exactness of a build order.

Every number of this mechanic (the amount carried per trip, the time spent at a field, the gas per trip)
comes from the game's files or from measurement. None is written here until it is checked. Where no source
states it yet, the requirement says *to be checked* and names how it will be settled.

## Data

| File | What it gives |
| --- | --- |
| CHK `UNIT` records | Position and amount of every mineral field and geyser ([chk.md](../formats/chk.md)) |
| `units.dat` | Types of workers, town halls, mineral fields, geysers and refineries; their sizes |
| `orders.dat` | The gathering orders and their settings |
| `iscript.bin` | The worker's gathering animations and the signals (`sigorder`, `orderdone`) that let a gathering order continue ([iscript.md](../formats/iscript.md)) |
| `flingy.dat` | The worker's speed, acceleration and turning, for its trips |

## Requirements

### The gathering cycle

| Identifier | Requirement | Source |
| --- | --- | --- |
| ECO-CYC-001 | A worker ordered to gather moves to the resource, gathers, carries the cargo to the nearest town hall that can take it, drops it, and starts again. Each step is an order or an order state of `orders.dat`. | `orders.dat`; *to be checked* step by step |
| ECO-CYC-002 | The time spent gathering at a field or a refinery comes from the worker's animation script and the order's timers. It is read from `iscript.bin` and `orders.dat`, never estimated. | `iscript.bin`, `orders.dat` |
| ECO-CYC-003 | The amount carried per trip, for minerals and for gas, is *to be checked* by measurement: the change of a player's minerals on the frame a worker drops its cargo. | Measurement |
| ECO-CYC-004 | The cargo is added to the player's resources on the frame it is dropped at the town hall. | *To be checked* |
| ECO-CYC-005 | Trips follow the movement and pathfinding mechanics (`movement.md`, `pathfinding.md`). The distance from each field to the town hall is therefore part of the income. | A1 |

### Sharing resources

| Identifier | Requirement | Source |
| --- | --- | --- |
| ECO-SHR-001 | One worker at a time gathers from a mineral field. Others that arrive wait or move to another field. The rule that picks the other field is *to be checked*. | A1; measurement |
| ECO-SHR-002 | One worker at a time is inside a refinery. The others wait their turn. | *To be checked* |
| ECO-SHR-003 | A new worker's first field, when it is sent to gather from a town hall, is chosen by a rule that is *to be checked*. | Measurement |

### Depletion

| Identifier | Requirement | Source |
| --- | --- | --- |
| ECO-DEP-001 | A mineral field starts with the amount of its `UNIT` record and loses each trip's cargo. When it reaches 0 it disappears. | CHK; *to be checked* |
| ECO-DEP-002 | A geyser starts with its record's amount. What happens to gathering when it is exhausted is *to be checked*. | Measurement |

### Starting state

| Identifier | Requirement | Source |
| --- | --- | --- |
| ECO-STA-001 | Each player's starting minerals, gas, workers and town hall in a melee game are *to be checked* and recorded here. | Measurement on the corpus |

## Randomness

Measured in `iscript.bin` of 1.23.10.13515: the workers' `AlmostBuilt` loop, which fires the worker's
weapon (`useweapon`), waits a random time: `waitrand 8 10` for the SCV and the Probe, `waitrand 5 8` for the
Drone. Whether this loop sets the gathering time is *to be checked*. If it does, exact income needs the
generator ([random.md](../model/random.md)).

## Place in the frame

Gathering is part of the order and animation updates of each frame ([frame.md](../model/frame.md)). The
order in which workers are updated decides which one gets a free field first. It is part of the phase order
(MDL-FRM-021).

## Edge cases

- Several workers reaching the same field on the same frame.
- A worker sent to gather while carrying cargo.
- The town hall destroyed or lifted off while workers are on their way.
- A field running out while a worker gathers from it.
- A refinery finished while workers are already ordered to it.

## Validation

- Each player's minerals and gas, frame by frame, match the reference traces of the corpus (A1).
- The first worker's first drop matches the frame measured on replays.
- The build orders of the corpus, timed by the simulator, need no estimated value.

## Sources

The game's files (CHK, `units.dat`, `orders.dat`, `iscript.bin`, `flingy.dat`), read as specified in
[formats/](../formats/), and our measurements ([sources.md](../sources.md)).

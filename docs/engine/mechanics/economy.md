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
| ECO-CYC-002 | The time spent gathering comes from the game's code, not from the data files (see *Randomness*). Measured on 25 replays, the same for SCV, Drone and Probe: the mining order lasts from 75 to 84 frames, most often 82; gathering inside a refinery or assimilator lasts 37 frames. The exact distribution of the mining time, and its link to the random waits, are *to be checked*. | Reference traces, 25 replays |
| ECO-CYC-003 | A worker carries 8 minerals or 8 gas per trip, the same for the three races. Measured: every rise of a player's gathered minerals or gas is a multiple of 8 (several workers can drop on the same frame). Gas from an exhausted geyser is *to be checked*. | Reference traces, 25 replays |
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
| ECO-STA-001 | In a melee game each player starts with 50 minerals, 0 gas, 4 workers (SCV, Probe or Drone, all completed, on the guard order) and one completed town hall (Command Center, Nexus or Hatchery). A Zerg player also has 1 Overlord and 3 larvae (LRV-GEN-004). In the 4 games on use-map-settings maps measured, the players started with the same units but 0 minerals: the map sets them. | Reference traces, 20 games, 48 players |

## Measured order cycle

On the reference traces, a worker's gathering cycle is a sequence of orders: move to the field, wait for it
(usually 1 frame when it is free), reset collision (1 frame), mine (75 to 84 frames), return the cargo (most
often 36, 45 or 54 frames: the trip back, which depends on the field's distance). For gas: move to the
geyser, wait, gather for 37 frames, return (most often 36 frames). These names and durations guide the
order states of ECO-CYC-001; each is confirmed when the simulator reproduces the traces.

## Randomness

Measured in `iscript.bin` of 1.23.10.13515: the workers' `AlmostBuilt` loop, which fires the worker's
weapon (`useweapon`), waits a random time: `waitrand 8 10` for the SCV and the Probe, `waitrand 5 8` for the
Drone. The weapons it fires are 0-damage copies of the workers' weapons (SCV: 14 Fusion Cutter, Probe: 63
Particle Beam; their attack weapons are 13 and 62, with 5 damage). The gathering orders of `orders.dat`
(79 to 91) name no animation of their own, so the game's code, not the data files, chooses the animation
and the time a worker stays at a field. That time is therefore *to be measured* in the game. If it does, exact income needs the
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

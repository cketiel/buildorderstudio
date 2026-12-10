# Production

## Purpose

How a building trains units, researches technologies and upgrades, and how a unit or building morphs into
another: what it costs, how long it takes, when it starts and what a cancel returns. Construction of
buildings by workers is in `construction.md`, Zerg larvae in `larvae.md`, supply in `supply.md`.

The current model's rules for this mechanic are inferences I1, I2, I5 and I7 ([current-model.md](../current-model.md)).
This page turns them into requirements. Facts that no source states yet are marked *to be checked*. Each
is settled by measurement on replays and reference traces ([validation.md](../validation.md)) and then
written here with its source.

## Data

| File | Field | Use |
| --- | --- | --- |
| `units.dat` | `mineral_cost`, `vespene_cost` | Cost of a unit or building |
| `units.dat` | `build_time` | Time to train or build, in frames |
| `units.dat` | `supply_required`, `supply_provided` | Supply, in half units |
| `units.dat` | `requirements` | Index of the unit's requirements |
| `upgrades.dat` | `mineral_cost_base`, `mineral_cost_factor`, `vespene_cost_base`, `vespene_cost_factor`, `research_time_base`, `research_time_factor` | Cost and time of each level |
| `upgrades.dat` | `max_repeats` | Number of levels |
| `techdata.dat` | `mineral_cost`, `vespene_cost`, `research_time` | Cost and time of a technology |

PyMS documents the times as **ticks**, that is frames, and shows them in seconds at Fastest.

## Requirements

### Costs and times

| Identifier | Requirement | Source |
| --- | --- | --- |
| PRD-CST-001 | A unit costs `mineral_cost` minerals and `vespene_cost` gas from `units.dat`. | PyMS, units.dat |
| PRD-CST-002 | Level *n* of an upgrade (from 1) costs `base + (n − 1) × factor` minerals, and the same formula gives its gas and its research time. | PyMS, PyDAT Upgrades |
| PRD-CST-003 | A technology costs `mineral_cost` minerals and `vespene_cost` gas, and takes `research_time` frames. | PyMS, techdata.dat |
| PRD-CST-004 | A unit takes `build_time` frames to train. | PyMS, units.dat |
| PRD-CST-005 | Costs and times are read from the installation's DAT files. They are generated into `game_tables.rs` by `sc-data/examples/extract_tables.rs`, and the hand-written tables of `data.rs` match them (`check_tables`, I7). | [current-model.md](../current-model.md) |
| PRD-CST-006 | A trained unit (any race) completes `build_time + 1` frames after its production starts. Measured on every trained unit of 25 replays (over 3 000 units, no exception). | Reference traces |
| PRD-CST-007 | A Protoss building completes `build_time + 71` frames after it is placed (warp-in). A Terran building completes `build_time + 2` frames after construction starts, and a Terran add-on `build_time` frames after it starts. | Reference traces |

### Requirements to produce

| Identifier | Requirement | Source |
| --- | --- | --- |
| PRD-REQ-001 | A unit, upgrade or technology can be ordered only when its requirements are met: the producing building, the buildings that must exist, the research that must be done. | PyMS: `requirements` fields |
| PRD-REQ-002 | The DAT files give only an index into a requirements table. The table is not in the DAT files: where it is stored and how it is encoded is *to be checked*. Until then the tech tree is the one in `tech.rs`, transcribed from BWAPI. | PyMS; `crates/replay/src/tech.rs` |

### Queues

| Identifier | Requirement | Source |
| --- | --- | --- |
| PRD-QUE-001 | A Terran or Protoss building trains one unit at a time and holds a queue of at most 5 orders; a sixth train command is refused (*queue full*). No queue in the corpus reached 5, so the refusal was never seen. | Not seen in the corpus; *to be checked* |
| PRD-QUE-002 | A unit's cost is paid when its order enters the queue. An order that cannot be paid is refused and does not enter it. | Reference traces (2 229 mineral and 339 gas refusals) |
| PRD-QUE-003 | Supply is checked twice. When the queue is empty, a train command without supply is refused (98 refusals measured). An order already in the queue is not refused: when it reaches the head, the building checks supply every frame and waits until there is enough; only then does the unit start, and its supply is reserved. The player is told of the missing supply once, not every frame. | Reference traces for the refusal; the wait at the head of the queue is not seen in the corpus, *to be checked* |
| PRD-QUE-004 | When the unit at the head finishes, the next queued unit starts 1 frame later (1 196 of 1 433 cases; the others had to wait for resources or supply). | Reference traces |
| PRD-QUE-005 | Research and upgrades occupy the building: it cannot train or research anything else meanwhile. Whether it holds a queue of research is *to be checked*. | Measurement |

### Cancels and refunds

| Identifier | Requirement | Source |
| --- | --- | --- |
| PRD-CAN-001 | A cancel acts on the selected building ([commands.md](../model/commands.md)). Cancel train names a slot of the queue: 0 is the unit in production, 254 the last order. A building that is not finished cannot have its queue cancelled. Cancel tech, Cancel upgrade and Cancel morph act on what the building is doing. | Commands; reference traces |
| PRD-CAN-002 | Cancelling a trained unit returns its full cost, whether it was waiting in the queue or already in production (51 cancels measured: 50/0, 75/0, 100/50, 125/50, 200/100 and others, all returned in full). A cancelled research or upgrade also returns its full cost, the upgrade at the price of the level being researched (5 cancels measured). | Reference traces |
| PRD-CAN-003 | Cancelling a building under construction returns 75 % of its cost, rounded down: 400 → 300, 300 → 225, 150 → 112 (7 cancels measured). The same share is returned for a Zerg building and for a building being upgraded (Lair, Hive, Greater Spire, Sunken or Spore Colony), which goes back to what it was; Hatchery, Lair, Spire and Creep Colony cannot cancel a morph through the queue. If a building is destroyed while it researches or upgrades, 75 % of that cost is returned. | Reference traces for Terran and Protoss buildings; the Zerg cases and the destroyed building are not seen in the corpus, *to be checked* |
| PRD-CAN-004 | A unit whose training has started gives back its supply when it is cancelled, since the unit is removed (SUP-USE-001). Hydralisk, Mutalisk, Guardian, Devourer and Lurker that are morphing cannot be cancelled once they are complete units; a Cocoon or Lurker egg that is cancelled turns back into a Mutalisk or Hydralisk. | Not seen in the corpus; *to be checked* |

### Morphs

| Identifier | Requirement | Source |
| --- | --- | --- |
| PRD-MOR-001 | Unit morph (`0x23`) and building morph (`0x35`) turn the selected unit into the type named, paying that type's cost and taking its `build_time`. | Commands; *to be checked* |
| PRD-MOR-002 | A building morph (Lair, Hive, Greater Spire, Sunken Colony, Spore Colony) pays the cost listed for the new type in `units.dat` when it starts; that listed cost is the whole price of the step. | Reference traces, 121 morphs |

## Place in the frame

Production runs in the update phase of each frame ([frame.md](../model/frame.md)). Commands of the frame
are applied first, so an order given on frame *f* can enter a queue on frame *f*. Whether its timer first
advances on frame *f* or *f* + 1 is *to be checked* (MDL-FRM-021).

## Edge cases

- Two orders on the same frame for the same building, when only one can be paid.
- An order given while supply is blocked, then supply freed by a death or a finished provider.
- Cancelling the order at the head of a queue while others wait behind it.
- A building destroyed with orders in its queue.
- Research cancelled in the same frame it would finish.

## Validation

- Every unit, upgrade and technology of `data.rs` matches the DAT files (PRD-CST-005).
- Training start and end frames, and resources after each order and cancel, match the reference traces of
  the corpus.
- A unit later selected in a replay was trained by then (replay consistency, I1).

## Sources

PyMS (`Help/Files/DAT`, `Help/Programs/PyDAT`), screp (command payloads), our measurements, and the current
model's code named above ([sources.md](../sources.md)).

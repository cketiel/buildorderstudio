# Supply

## Purpose

How each race's supply is used and provided, its limits, and when a unit's supply counts. In the current
model this is inference I4.

## Data

| File | Field | Use |
| --- | --- | --- |
| `units.dat` | `supply_required` | Supply a unit uses, in half units (FMT-DAT-006) |
| `units.dat` | `supply_provided` | Supply a unit or building provides, in half units |

## Requirements

| Identifier | Requirement | Source |
| --- | --- | --- |
| SUP-CNT-001 | Each player has, per race, supply used and supply provided, counted in half units (MDL-NUM-003). | `units.dat` |
| SUP-CNT-002 | A unit uses `supply_required` of its race's supply. A unit or building provides `supply_provided`. | `units.dat` |
| SUP-CNT-003 | The supply provided counts once the provider is finished: a Supply Depot, Pylon or Overlord adds 8 on the frame it completes and nothing while it is being made. | Reference traces |
| SUP-CNT-004 | The supply provided is capped at a maximum. The current model uses 200 (400 half units); the value is *to be checked*. | I4; measurement |
| SUP-USE-001 | Supply is reserved when a unit's production starts, not when it is queued (PRD-QUE-003), and freed when the unit dies or its production is cancelled. | Reference traces |
| SUP-USE-002 | A larva that morphs reserves the supply of the unit it will become when the egg starts. A Drone that becomes a building frees its supply then (CON-RCE-004). The Archon and the Lurker are *to be checked*. | Reference traces |
| SUP-USE-003 | A player of a race can hold supply of another race (for example after taking a worker of another race). Each race's supply is counted apart. | *To be checked* |
| SUP-STA-001 | A player starts with 4 supply used (the 4 workers) and 10 provided for Terran (Command Center), 9 for Protoss (Nexus) and 9 for Zerg (Hatchery 1, Overlord 8). This matches `data::start_supply_cap_x2` (20, 18, 18 half units). | Reference traces, 20 games, 48 players |

## Place in the frame

Supply changes on the frame the event that changes it happens: a provider finished, a unit started, died or
cancelled ([frame.md](../model/frame.md)).

## Edge cases

- A unit at the head of a queue waiting for supply, and a provider that finishes on the same frame.
- A provider destroyed while supply used exceeds supply provided.
- Supply used above the cap.

## Validation

- Supply used and provided of each player, frame by frame, match the reference traces.
- No production starts in the simulation while its race's supply is missing.

## Sources

`units.dat`, our measurements, and the current model's code (`build_order.rs`, `data.rs`)
([sources.md](../sources.md)).

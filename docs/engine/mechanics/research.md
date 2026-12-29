# Research

## Purpose

Technologies and upgrades: their cost, time and effects. Costs, times and queues are specified in
[production.md](production.md) (PRD-CST-002, PRD-CST-003, PRD-QUE-005). This page covers their state
and their effects.

## Data

| File | Field | Use |
| --- | --- | --- |
| `upgrades.dat` | `max_repeats` | Levels of an upgrade |
| `techdata.dat` | `energy_required` and `use_requirements` | Energy cost and requirements to use a technology |
| `weapons.dat` | `damage_upgrade`, `damage_bonus` | The upgrade that raises a weapon's damage, and by how much per level |
| `units.dat` | `armor_upgrade` | The upgrade that raises a unit's armour |

## Requirements

| Identifier | Requirement | Source |
| --- | --- | --- |
| RES-STA-001 | Each player has a level for every upgrade (0 to `max_repeats`) and a researched state for every technology. | PyMS |
| RES-STA-002 | Some technologies are available without research. `techdata.dat` has a `researched` field; whether it marks them is *to be checked*. | Measurement |
| RES-EFF-001 | Each level of a weapon's `damage_upgrade` adds `damage_bonus` to its damage. | PyMS |
| RES-EFF-002 | Each level of a unit's `armor_upgrade` adds 1 to its armour. | PyMS hints; *to be checked* |
| RES-EFF-003 | Upgrades that change speed do it by the amounts in [movement.md](movement.md#speeds); those that change range, energy, sight or capacity, by the amounts in `crates/replay/src/effects.rs`. Ranges, energy and sight were measured upgrade by upgrade on 2026-12-28; the capacities (Reaver, Carrier, Overlord) are *to be checked* in the game. | Measurement |
| RES-EFF-004 | An upgrade or technology takes effect on the frame its research finishes. *To be checked*. | Measurement |

## Validation

- Research start and end frames match the reference traces.
- The damage of upgraded units in reference traces matches the simulation.

## Sources

PyMS ([sources.md](../sources.md)) and our measurements.

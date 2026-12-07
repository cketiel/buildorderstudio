# Spells

## Purpose

Energy and the abilities that spend it.

## Data

| File | What it gives |
| --- | --- |
| `techdata.dat` | Each technology's energy cost and use requirements |
| `orders.dat` | `technology_energy`: the technology whose energy an order spends |
| `weapons.dat` | Spell weapons and their `explosion_type` (the spell effect) |
| `iscript.bin` | `castspell`, the moment a spell takes effect |

## Requirements

| Identifier | Requirement | Source |
| --- | --- | --- |
| SPL-ENE-001 | Spellcasters have energy, regenerated at a rate and up to a maximum that are *to be checked* (upgrades change the maximum). | Measurement |
| SPL-ENE-002 | Casting spends the energy of the order's `technology_energy` technology. | PyMS |
| SPL-CST-001 | The spell takes effect when the animation reaches `castspell`. The spell is determined by the unit's order. | PyMS |
| SPL-EFF-001 | Each spell's effect, duration and area are specified here as they are measured, starting with those a build order needs. | Measurement |

## Validation

- Energy of spellcasters in reference traces matches the simulation.

## Sources

PyMS ([sources.md](../sources.md)) and our measurements.

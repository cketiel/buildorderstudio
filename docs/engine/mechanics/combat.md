# Combat

## Purpose

How units choose targets, fire their weapons, deal damage and die. Deaths free supply and stop production,
so combat is what makes long games exact (A3, [current-model.md](../current-model.md)).

## Data

| File | Fields (PyMS) |
| --- | --- |
| `units.dat` | `ground_weapon`, `air_weapon`, `max_ground_hits`, `max_air_hits`, `hit_points`, `shield_amount`, `shield_enabled`, `armor`, `armor_upgrade`, `unit_size`, `target_acquisition_range` |
| `weapons.dat` | `damage_amount`, `damage_bonus`, `damage_factor`, `weapon_type` (damage type), `explosion_type`, `minimum_range`, `maximum_range` (pixels), the three splash radii (pixels), `weapon_cooldown` (frames), `target_flags`, `weapon_behavior`, `attack_angle`, `graphics` (the projectile's flingy) |
| `iscript.bin` | The moment a weapon fires (ANI-SIG-002) |

## Requirements

| Identifier | Requirement | Source |
| --- | --- | --- |
| CMB-TGT-001 | A weapon can target only what its `target_flags` allow (air, ground, mechanical, organic, non-building, non-robotic, terrain, own units). | PyMS |
| CMB-TGT-002 | A weapon fires only between `minimum_range` and `maximum_range` pixels from its target. How distance is measured between two units is *to be checked*. | PyMS; measurement |
| CMB-TGT-003 | Idle units attack enemies within `target_acquisition_range`. The choice among several is *to be checked*. | Measurement |
| CMB-FIR-001 | The weapon fires when the attack animation reaches `attack`, `attackwith`, `useweapon` or `attackmelee`. The next attack waits `weapon_cooldown` frames. | PyMS |
| CMB-FIR-002 | `damage_factor` multiplies the damage: a value of 2 makes the weapon hit twice. | PyMS |
| CMB-DMG-001 | The damage of a hit is `damage_amount + level × damage_bonus` (RES-EFF-001), multiplied by the factor for the damage type against the target's size, minus the target's armour. | PyMS |
| CMB-DMG-002 | PyMS's hints give the size factors: Normal does full damage to every size; Explosive 50 % to Small and 75 % to Medium; Concussive 50 % to Medium and 25 % to Large. *To be checked*, with the rounding. | PyMS hints; measurement |
| CMB-DMG-003 | Shields take damage before hit points. How armour and shield armour apply to each is *to be checked*. | Measurement |
| CMB-DMG-004 | The minimum damage of a hit, when armour exceeds the damage, is *to be checked*. | Measurement |
| CMB-DMG-005 | Splash weapons deal full damage within the inner radius and less in the medium and outer radii. The shares are *to be checked*. | PyMS; measurement |
| CMB-DTH-001 | A unit dies when its hit points reach 0. It frees its supply (SUP-USE-001), its production stops, and its queue is refunded or lost (*to be checked*). | Measurement |
| CMB-REG-001 | Zerg hit points and Protoss shields regenerate at rates that are *to be checked*. | Measurement |

## Validation

- Hit points and shields in reference traces match frame by frame.
- Units die on the same frame as in the reference traces.

## Sources

PyMS (PyDAT Weapons and Units, `Hints.txt`) ([sources.md](../sources.md)) and our measurements.

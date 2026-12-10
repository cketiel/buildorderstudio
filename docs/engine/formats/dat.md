# DAT files

The game's rules are stored in eight DAT tables under `arr\` in the game's archives. This document
specifies their binary layout. What each setting means for a mechanic is specified with that mechanic.

Source: the PyMS documentation and file format definitions ([sources.md](../sources.md)). The `sc-data`
tests check every layout against the files of a real installation.

## Layout rules

| Identifier | Requirement |
| --- | --- |
| FMT-DAT-001 | A DAT file has no header. It is a sequence of **columns**: one array per field, each holding that field for every entry, in entry order. The columns follow each other in the order given below, without padding. |
| FMT-DAT-002 | Every value is little-endian. `u8`, `u16` and `u32` are unsigned integers of 1, 2 and 4 bytes. |
| FMT-DAT-003 | Some columns cover only a range of entries (for example entries 106 to 201 of `units.dat`). Such a column holds values only for that range; the other entries have no value for that field. |
| FMT-DAT-004 | The size of a file is the sum of its columns: the size of the field times the number of entries the column covers. A file whose size does not match is rejected. |
| FMT-DAT-005 | Hit points are a 32-bit value in 24.8 fixed point: the upper 24 bits are the whole part, the lower 8 bits the fraction. |
| FMT-DAT-006 | Supply is an 8-bit value in half units: the lowest bit is the half. |
| FMT-DAT-007 | A reference to another table is the index of the entry in that table. Where "none" is allowed, it is written as the referenced table's entry count (one past the last index). |
| FMT-DAT-008 | Mods can use larger "expanded" DAT files. The game's own files have the sizes below; expanded files are out of scope. |

## Files

| File | Entries | Size (bytes) |
| --- | --- | --- |
| `arr\units.dat` | 228 | 19876 |
| `arr\flingy.dat` | 209 | 3135 |
| `arr\weapons.dat` | 130 | 5460 |
| `arr\upgrades.dat` | 61 | 1281 |
| `arr\techdata.dat` | 44 | 836 |
| `arr\orders.dat` | 189 | 4158 |
| `arr\sprites.dat` | 517 | 3229 |
| `arr\images.dat` | 999 | 37962 |

## `units.dat`

Settings of every unit: buildings, workers, army units, resources, larvae and special units. 228 entries, 19876 bytes.

| Identifier | Requirement |
| --- | --- |
| FMT-UNT-001 | The reader decodes every column of the table below, at its offset, for the entries it covers; the file is exactly 19876 bytes. |

| # | Field | Type | Entries | Offset | Refers to |
| --- | --- | --- | --- | --- | --- |
| 1 | `graphics` | u8 | 0–227 | 0 | flingy.dat |
| 2 | `subunit1` | u16 | 0–227 | 228 | units.dat |
| 3 | `subunit2` | u16 | 0–227 | 684 | units.dat |
| 4 | `infestation` | u16 | 106–201 | 1140 | units.dat |
| 5 | `construction_animation` | u32 | 0–227 | 1332 | images.dat |
| 6 | `unit_direction` | u8 | 0–227 | 2244 |  |
| 7 | `shield_enabled` | u8 | 0–227 | 2472 |  |
| 8 | `shield_amount` | u16 | 0–227 | 2700 |  |
| 9 | `hit_points` | u32, 24.8 fixed point | 0–227 | 3156 |  |
| 10 | `elevation_level` | u8 | 0–227 | 4068 |  |
| 11 | `unknown_flags` | u8 | 0–227 | 4296 |  |
| 12 | `sublabel` | u8 | 0–227 | 4524 | stat_txt.tbl |
| 13 | `comp_ai_idle` | u8 | 0–227 | 4752 | orders.dat |
| 14 | `human_ai_idle` | u8 | 0–227 | 4980 | orders.dat |
| 15 | `return_to_idle` | u8 | 0–227 | 5208 | orders.dat |
| 16 | `attack_unit` | u8 | 0–227 | 5436 | orders.dat |
| 17 | `attack_move` | u8 | 0–227 | 5664 | orders.dat |
| 18 | `ground_weapon` | u8 | 0–227 | 5892 | weapons.dat |
| 19 | `max_ground_hits` | u8 | 0–227 | 6120 |  |
| 20 | `air_weapon` | u8 | 0–227 | 6348 | weapons.dat |
| 21 | `max_air_hits` | u8 | 0–227 | 6576 |  |
| 22 | `ai_internal` | u8 | 0–227 | 6804 |  |
| 23 | `special_ability_flags` | u32 | 0–227 | 7032 |  |
| 24 | `target_acquisition_range` | u8 | 0–227 | 7944 |  |
| 25 | `sight_range` | u8 | 0–227 | 8172 |  |
| 26 | `armor_upgrade` | u8 | 0–227 | 8400 | upgrades.dat |
| 27 | `unit_size` | u8 | 0–227 | 8628 |  |
| 28 | `armor` | u8 | 0–227 | 8856 |  |
| 29 | `right_click_action` | u8 | 0–227 | 9084 |  |
| 30 | `ready_sound` | u16 | 0–105 | 9312 | sfxdata.dat |
| 31 | `what_sound_start` | u16 | 0–227 | 9524 | sfxdata.dat |
| 32 | `what_sound_end` | u16 | 0–227 | 9980 | sfxdata.dat |
| 33 | `pissed_sound_start` | u16 | 0–105 | 10436 | sfxdata.dat |
| 34 | `pissed_sound_end` | u16 | 0–105 | 10648 | sfxdata.dat |
| 35 | `yes_sound_start` | u16 | 0–105 | 10860 | sfxdata.dat |
| 36 | `yes_sound_end` | u16 | 0–105 | 11072 | sfxdata.dat |
| 37 | `staredit_placement_size` | 2 × u16 (width, height) | 0–227 | 11284 |  |
| 38 | `addon_position` | 2 × u16 (x, y) | 106–201 | 12196 |  |
| 39 | `unit_extents` | 4 × u16 (left, up, right, down) | 0–227 | 12580 |  |
| 40 | `portrait` | u16 | 0–227 | 14404 | portdata.dat |
| 41 | `mineral_cost` | u16 | 0–227 | 14860 |  |
| 42 | `vespene_cost` | u16 | 0–227 | 15316 |  |
| 43 | `build_time` | u16 | 0–227 | 15772 |  |
| 44 | `requirements` | u16 | 0–227 | 16228 |  |
| 45 | `staredit_group_flags` | u8 | 0–227 | 16684 |  |
| 46 | `supply_provided` | u8, half units | 0–227 | 16912 |  |
| 47 | `supply_required` | u8, half units | 0–227 | 17140 |  |
| 48 | `space_required` | u8 | 0–227 | 17368 |  |
| 49 | `space_provided` | u8 | 0–227 | 17596 |  |
| 50 | `build_score` | u16 | 0–227 | 17824 |  |
| 51 | `destroy_score` | u16 | 0–227 | 18280 |  |
| 52 | `unit_map_string` | u16 | 0–227 | 18736 |  |
| 53 | `broodwar_unit_flag` | u8 | 0–227 | 19192 |  |
| 54 | `staredit_availability_flags` | u16 | 0–227 | 19420 |  |

## `flingy.dat`

Movement settings of every moving object. 209 entries, 3135 bytes.

| Identifier | Requirement |
| --- | --- |
| FMT-FLG-001 | The reader decodes every column of the table below, at its offset, for the entries it covers; the file is exactly 3135 bytes. |

| # | Field | Type | Entries | Offset | Refers to |
| --- | --- | --- | --- | --- | --- |
| 1 | `sprite` | u16 | 0–208 | 0 | sprites.dat |
| 2 | `speed` | u32 | 0–208 | 418 |  |
| 3 | `acceleration` | u16 | 0–208 | 1254 |  |
| 4 | `halt_distance` | u32 | 0–208 | 1672 |  |
| 5 | `turn_radius` | u8 | 0–208 | 2508 |  |
| 6 | `iscript_mask` | u8 | 0–208 | 2717 |  |
| 7 | `movement_control` | u8 | 0–208 | 2926 |  |

## `weapons.dat`

Damage, range, cooldown, targeting and projectile settings of every weapon. 130 entries, 5460 bytes.

| Identifier | Requirement |
| --- | --- |
| FMT-WPN-001 | The reader decodes every column of the table below, at its offset, for the entries it covers; the file is exactly 5460 bytes. |

| # | Field | Type | Entries | Offset | Refers to |
| --- | --- | --- | --- | --- | --- |
| 1 | `label` | u16 | 0–129 | 0 | stat_txt.tbl |
| 2 | `graphics` | u32 | 0–129 | 260 | flingy.dat |
| 3 | `unused_technology` | u8 | 0–129 | 780 | techdata.dat |
| 4 | `target_flags` | u16 | 0–129 | 910 |  |
| 5 | `minimum_range` | u32 | 0–129 | 1170 |  |
| 6 | `maximum_range` | u32 | 0–129 | 1690 |  |
| 7 | `damage_upgrade` | u8 | 0–129 | 2210 | upgrades.dat |
| 8 | `weapon_type` | u8 | 0–129 | 2340 |  |
| 9 | `weapon_behavior` | u8 | 0–129 | 2470 |  |
| 10 | `remove_after` | u8 | 0–129 | 2600 |  |
| 11 | `explosion_type` | u8 | 0–129 | 2730 |  |
| 12 | `inner_splash_range` | u16 | 0–129 | 2860 |  |
| 13 | `medium_splash_range` | u16 | 0–129 | 3120 |  |
| 14 | `outer_splash_range` | u16 | 0–129 | 3380 |  |
| 15 | `damage_amount` | u16 | 0–129 | 3640 |  |
| 16 | `damage_bonus` | u16 | 0–129 | 3900 |  |
| 17 | `weapon_cooldown` | u8 | 0–129 | 4160 |  |
| 18 | `damage_factor` | u8 | 0–129 | 4290 |  |
| 19 | `attack_angle` | u8 | 0–129 | 4420 |  |
| 20 | `launch_spin` | u8 | 0–129 | 4550 |  |
| 21 | `forward_offset` | u8 | 0–129 | 4680 |  |
| 22 | `upward_offset` | u8 | 0–129 | 4810 |  |
| 23 | `target_error_message` | u16 | 0–129 | 4940 | stat_txt.tbl |
| 24 | `icon` | u16 | 0–129 | 5200 | cmdicon.grp |

## `upgrades.dat`

Costs, research time and levels of every upgrade. 61 entries, 1281 bytes.

| Identifier | Requirement |
| --- | --- |
| FMT-UPG-001 | The reader decodes every column of the table below, at its offset, for the entries it covers; the file is exactly 1281 bytes. |

| # | Field | Type | Entries | Offset | Refers to |
| --- | --- | --- | --- | --- | --- |
| 1 | `mineral_cost_base` | u16 | 0–60 | 0 |  |
| 2 | `mineral_cost_factor` | u16 | 0–60 | 122 |  |
| 3 | `vespene_cost_base` | u16 | 0–60 | 244 |  |
| 4 | `vespene_cost_factor` | u16 | 0–60 | 366 |  |
| 5 | `research_time_base` | u16 | 0–60 | 488 |  |
| 6 | `research_time_factor` | u16 | 0–60 | 610 |  |
| 7 | `requirements` | u16 | 0–60 | 732 |  |
| 8 | `icon` | u16 | 0–60 | 854 | cmdicon.grp |
| 9 | `label` | u16 | 0–60 | 976 | stat_txt.tbl |
| 10 | `staredit_race` | u8 | 0–60 | 1098 |  |
| 11 | `max_repeats` | u8 | 0–60 | 1159 |  |
| 12 | `broodwar_only` | u8 | 0–60 | 1220 |  |

## `techdata.dat`

Costs, research time and energy cost of every technology. 44 entries, 836 bytes.

| Identifier | Requirement |
| --- | --- |
| FMT-TEC-001 | The reader decodes every column of the table below, at its offset, for the entries it covers; the file is exactly 836 bytes. |

| # | Field | Type | Entries | Offset | Refers to |
| --- | --- | --- | --- | --- | --- |
| 1 | `mineral_cost` | u16 | 0–43 | 0 |  |
| 2 | `vespene_cost` | u16 | 0–43 | 88 |  |
| 3 | `research_time` | u16 | 0–43 | 176 |  |
| 4 | `energy_required` | u16 | 0–43 | 264 |  |
| 5 | `research_requirements` | u16 | 0–43 | 352 |  |
| 6 | `use_requirements` | u16 | 0–43 | 440 |  |
| 7 | `icon` | u16 | 0–43 | 528 | cmdicon.grp |
| 8 | `label` | u16 | 0–43 | 616 | stat_txt.tbl |
| 9 | `staredit_race` | u8 | 0–43 | 704 |  |
| 10 | `researched` | u8 | 0–43 | 748 |  |
| 11 | `broodwar_only` | u8 | 0–43 | 792 |  |

### Special ability flags

Bits of `special_ability_flags` used by Build Order Studio (`game_types.rs`), checked on the game's own
entries: building 0x1 (every building), add-on 0x2 (Comsat Station), flyer 0x4 (Overlord), worker 0x8
(SCV, Drone, Probe), two units per egg 0x400 (Zergling, Scourge), resource depot 0x1000 (Command Center,
Hatchery, Lair, Hive, Nexus), requires creep 0x20000 (Zerg buildings but the Hatchery and Extractor),
requires power 0x80000 (Protoss buildings but the Nexus, Pylon and Assimilator). The "produces units"
bit 0x80000000 is not a reliable list of producers (the Bunker has it, the Starport does not) and is not
used.

## `orders.dat`

Behaviour flags and references of every order a unit can carry out. 189 entries, 4158 bytes.

| Identifier | Requirement |
| --- | --- |
| FMT-ORD-001 | The reader decodes every column of the table below, at its offset, for the entries it covers; the file is exactly 4158 bytes. |

| # | Field | Type | Entries | Offset | Refers to |
| --- | --- | --- | --- | --- | --- |
| 1 | `label` | u16 | 0–188 | 0 | stat_txt.tbl |
| 2 | `use_weapon_targeting` | u8 | 0–188 | 378 |  |
| 3 | `unused_is_secondary` | u8 | 0–188 | 567 |  |
| 4 | `unused_allow_non_subunits` | u8 | 0–188 | 756 |  |
| 5 | `changes_subunit_order` | u8 | 0–188 | 945 |  |
| 6 | `unused_allow_subunits` | u8 | 0–188 | 1134 |  |
| 7 | `interruptable` | u8 | 0–188 | 1323 |  |
| 8 | `waypoints_slowdown` | u8 | 0–188 | 1512 |  |
| 9 | `queueable` | u8 | 0–188 | 1701 |  |
| 10 | `disabled_maintain_unit_target` | u8 | 0–188 | 1890 |  |
| 11 | `obstructable` | u8 | 0–188 | 2079 |  |
| 12 | `flee_unreturnable_damage` | u8 | 0–188 | 2268 |  |
| 13 | `unused_requires_movable_unit` | u8 | 0–188 | 2457 |  |
| 14 | `targeting` | u8 | 0–188 | 2646 | weapons.dat |
| 15 | `technology_energy` | u8 | 0–188 | 2835 | techdata.dat |
| 16 | `iscript_animation` | u8 | 0–188 | 3024 |  |
| 17 | `highlight_icon` | u16 | 0–188 | 3213 | cmdicon.grp |
| 18 | `requirements` | u16 | 0–188 | 3591 |  |
| 19 | `obscured_order` | u8 | 0–188 | 3969 | orders.dat |

## `sprites.dat`

Display settings of every sprite. 517 entries, 3229 bytes.

| Identifier | Requirement |
| --- | --- |
| FMT-SPR-001 | The reader decodes every column of the table below, at its offset, for the entries it covers; the file is exactly 3229 bytes. |

| # | Field | Type | Entries | Offset | Refers to |
| --- | --- | --- | --- | --- | --- |
| 1 | `image` | u16 | 0–516 | 0 | images.dat |
| 2 | `health_bar` | u8 | 130–516 | 1034 |  |
| 3 | `unused` | u8 | 0–516 | 1421 |  |
| 4 | `is_visible` | u8 | 0–516 | 1938 |  |
| 5 | `selection_circle_image` | u8 | 130–516 | 2455 | images.dat (starting at 561) |
| 6 | `selection_circle_offset` | u8 | 130–516 | 2842 |  |

## `images.dat`

Graphic and animation settings of every image. 999 entries, 37962 bytes.

| Identifier | Requirement |
| --- | --- |
| FMT-IMG-001 | The reader decodes every column of the table below, at its offset, for the entries it covers; the file is exactly 37962 bytes. |

| # | Field | Type | Entries | Offset | Refers to |
| --- | --- | --- | --- | --- | --- |
| 1 | `grp_file` | u32 | 0–998 | 0 | images.tbl |
| 2 | `gfx_turns` | u8 | 0–998 | 3996 |  |
| 3 | `clickable` | u8 | 0–998 | 4995 |  |
| 4 | `use_full_iscript` | u8 | 0–998 | 5994 |  |
| 5 | `draw_if_cloaked` | u8 | 0–998 | 6993 |  |
| 6 | `draw_function` | u8 | 0–998 | 7992 |  |
| 7 | `remapping` | u8 | 0–998 | 8991 |  |
| 8 | `iscript_id` | u32 | 0–998 | 9990 | iscript.bin |
| 9 | `shield_overlay` | u32 | 0–998 | 13986 | images.tbl |
| 10 | `attack_overlay` | u32 | 0–998 | 17982 | images.tbl |
| 11 | `damage_overlay` | u32 | 0–998 | 21978 | images.tbl |
| 12 | `special_overlay` | u32 | 0–998 | 25974 | images.tbl |
| 13 | `landing_dust_overlay` | u32 | 0–998 | 29970 | images.tbl |
| 14 | `lift_off_dust_overlay` | u32 | 0–998 | 33966 | images.tbl |

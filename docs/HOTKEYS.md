# Hotkeys

The default English hotkeys of StarCraft: Brood War, as the print view shows them (`app/src/print.rs`, `hotkey`).

## Source

The game's own string table, `rez\stat_txt.tbl`. Each button string starts with its hotkey: in `m<1>Train <3>M<1>arine<0>` the key is `m`. The format is documented in [PyMS, TBL.md](https://github.com/poiuyqwert/PyMS/blob/master/Help/Files/TBL.md).

Two public dumps of the table were compared on 2026-12-06:

- [chenyur/patch_rt.SC2 `original/stat_txt.txt`](https://github.com/chenyur/patch_rt.SC2/blob/master/original/stat_txt.txt): the reference.
- [JasperGeurtz/JSFMPQ `src/test/resources/strings.txt`](https://github.com/JasperGeurtz/JSFMPQ/blob/master/src/test/resources/strings.txt): it matches except for 3 test edits (Hatchery, Creep Colony and Extractor changed to Q/W/E).

Liquipedia and the StarCraft Fandom wiki refuse automated reads. If you have the game installed, its `stat_txt` is the final word.

What the table does not say: which structures sit on the basic (`B`) or advanced (`V`) build menu. That split follows the game's build menus, as listed below.

## Rules

- A worker builds with `B` (basic) or `V` (advanced), then the structure's key: Pylon is `BP`.
- Units, add-ons, morphs and research take one key at the building that makes them.
- Never add a key that is not in `stat_txt`.

## Terran

| Menu | Keys |
|---|---|
| Basic (`B`) | Command Center C · Supply Depot S · Refinery R · Barracks B · Engineering Bay E · Missile Turret T · Academy A · Bunker U |
| Advanced (`V`) | Factory F · Starport S · Science Facility I · Armory A |
| Add-ons | Comsat Station C · Nuclear Silo N · Machine Shop C · Control Tower C · Covert Ops C · Physics Lab P |
| Units | SCV S · Marine M · Firebat F · Medic C · Ghost G · Vulture V · Siege Tank T · Goliath G · Wraith W · Dropship D · Science Vessel V · Valkyrie Y · Battlecruiser B · Nuke N |
| Tech | Stim Packs T · Lockdown L · EMP Shockwave E · Spider Mines M · Siege Tech S · Defensive Matrix M · Irradiate I · Yamato Gun Y · Cloaking Field C · Personnel Cloaking C · Restoration R · Optical Flare F |
| Upgrades | Infantry Armor A · Vehicle Plating P · Ship Plating H · Infantry Weapons W · Vehicle Weapons W · Ship Weapons S · U-238 Shells U · Ion Thrusters I · Burst Lasers B · Titan Reactor T · Ocular Implants O · Moebius Reactor M · Apollo Reactor A · Colossus Reactor C · Caduceus Reactor D · Charon Boosters C |

## Zerg

| Menu | Keys |
|---|---|
| Basic (`B`) | Hatchery H · Creep Colony C · Extractor E · Spawning Pool S · Evolution Chamber V · Hydralisk Den D |
| Advanced (`V`) | Spire S · Queen's Nest Q · Nydus Canal N · Ultralisk Cavern U · Defiler Mound D |
| Morphs | Lair L · Hive H · Greater Spire G · Spore Colony S · Sunken Colony U · Lurker L · Guardian G · Devourer D |
| Units (larva) | Drone D · Zergling Z · Overlord O · Hydralisk H · Mutalisk M · Scourge S · Queen Q · Ultralisk U · Defiler F · Infested Terran I |
| Tech | Burrow B · Infestation I · Spawn Broodlings B · Dark Swarm S · Plague G · Consume C · Ensnare E · Parasite R · Lurker Aspect L |
| Upgrades | Carapace C · Flyer Carapace C · Melee Attacks M · Missile Attacks A · Flyer Attacks A · Ventral Sacs V · Antennae A · Pneumatized Carapace P · Metabolic Boost M · Adrenal Glands A · Muscular Augments M · Grooved Spines G · Gamete Meiosis G · Metasynaptic Node M · Anabolic Synthesis A · Chitinous Plating C |

## Protoss

| Menu | Keys |
|---|---|
| Basic (`B`) | Nexus N · Pylon P · Assimilator A · Gateway G · Forge F · Photon Cannon C · Cybernetics Core Y · Shield Battery B |
| Advanced (`V`) | Robotics Facility R · Stargate S · Citadel of Adun C · Robotics Support Bay B · Fleet Beacon F · Templar Archives T · Observatory O · Arbiter Tribunal A |
| Units | Probe P · Zealot Z · Dragoon D · High Templar T · Dark Templar K · Archon R (merge) · Dark Archon R (merge) · Shuttle S · Reaver V · Observer O · Scout S · Corsair O · Carrier C · Arbiter A |
| Tech | Psionic Storm P · Hallucination H · Recall R · Stasis Field S · Disruption Web D · Mind Control M · Feedback F · Maelstrom E |
| Upgrades | Ground Weapons W · Ground Armor A · Air Weapons W · Air Armor A · Plasma Shields S · Singularity Charge S · Leg Enhancements L · Scarab Damage S · Reaver Capacity C · Gravitic Drive G · Sensor Array S · Gravitic Boosters G · Khaydarin Amulet K · Apial Sensors A · Gravitic Thrusters G · Carrier Capacity C · Khaydarin Core K · Argus Jewel J · Argus Talisman T |

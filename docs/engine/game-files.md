# Game files

Every data file of StarCraft: Brood War that a simulation of the game can use: what it holds, where it is
stored, and which parts of the engine read it. Formats are specified in `formats/`.

The entry counts and archive paths below are those of the game's files as documented by PyMS (see
[sources.md](sources.md)). The `sc-data` tests check each of them against a real installation.

## Where the files are

| Edition | Archive | Location |
| --- | --- | --- |
| Classic StarCraft and Brood War (up to 1.16.1) | MPQ: `Patch_rt.mpq`, then `BrooDat.mpq`, then `StarDat.mpq` (the first that holds a file wins) | The game folder |
| StarCraft: Remastered (1.18 and later) | CASC, a content-addressed store with an index of file names | The `Data` folder of the installation, described by `.build.info` |

Paths inside the archives use the classic names (`arr\units.dat`). How a name is found in a CASC store is
specified in `formats/casc.md`.

## Rules data: `arr\*.dat`

Each DAT file stores one array per setting, covering every entry. Where another file refers to an entry,
the value one past the last ID means "none".

| File | Entries | What it holds | Used by |
| --- | --- | --- | --- |
| `arr\units.dat` | 228 | Per unit: hit points, shields, armor, costs, build time, supply used and provided, size, weapons, sight and ranges, flingy, construction image, type and ability flags (building, resource container, resource depot, resource miner…), requirements index, AI settings | Every mechanic |
| `arr\flingy.dat` | 209 | Per moving object: sprite, top speed, acceleration, halt distance, turn radius, movement control (by the flingy settings or by the animation script) | Movement, projectiles |
| `arr\weapons.dat` | 130 | Per weapon: damage and bonus per upgrade, damage type, explosion type, factor, cooldown, minimum and maximum range, target flags, splash radii, projectile behaviour | Combat |
| `arr\upgrades.dat` | 61 | Per upgrade: base cost and cost per level (minerals, gas, time), maximum level, race, requirements index | Research, combat, movement |
| `arr\techdata.dat` | 44 | Per technology: research cost (minerals, gas, time), energy cost of use, research and use requirements, race | Research, spells |
| `arr\orders.dat` | 189 | Per order: flags (uses weapon targeting, can be interrupted, can be queued, obstructable…), weapon, technology, animation, order to run when obscured, requirements index | Orders, every unit behaviour |
| `arr\sprites.dat` | 517 | Per sprite: image, visibility, health bar size, selection circle image and offset | Vision, selection, display |
| `arr\images.dat` | 999 | Per image: graphic, animation script, drawing flags, overlays (attack, damage, special, landing and lift-off dust, shield) | Animation scripts |
| `arr\sfxdata.dat` | 1144 | Per sound: file, priority, flags, volume | Not used by the simulation |
| `arr\portdata.dat` | 110 | Unit portraits | Not used by the simulation |
| `arr\mapdata.dat` | 65 | The single-player campaign missions | Not used by the simulation |

### What the program keeps

`sc-data/examples/extract_tables.rs` writes `crates/replay/src/game_tables.rs` from the installation:
for each of the 228 units its name (`stat_txt.tbl`), hit points, shields, armour and armour upgrade,
sight, size, special ability flags, placement box, extent, costs, build time, supply used and provided,
weapons, scores and Brood War flag; for each of the 61 upgrades its mineral, gas and time base and factor,
race, number of levels and Brood War flag; for each of the 44 technologies its cost, time, energy, race
and Brood War flag. The rules (`tech.rs`) and the replay reader use them. The `requirements` columns of
`units.dat`, `upgrades.dat` and `techdata.dat` hold 65535 in StarCraft: Remastered: the tech tree is not
in the data files (PRD-REQ-002).

## Strings: `rez\*.tbl`

| File | What it holds | Used by |
| --- | --- | --- |
| `rez\stat_txt.tbl` | The game's basic strings: unit names (the first 228 entries), button labels with their hotkeys, error messages | Names and hotkeys shown by Build Order Studio |
| `arr\images.tbl` | Paths of the graphic files used by images | Not used by the simulation |
| `arr\sfxdata.tbl`, `arr\portdata.tbl`, `arr\mapdata.tbl` | Paths of sounds, portraits and campaign maps | Not used by the simulation |

## Animation scripts: `scripts\iscript.bin`

| File | What it holds | Used by |
| --- | --- | --- |
| `scripts\iscript.bin` | The animation scripts. Each entry has a header with its type and the entry points of its animations (28 kinds, from *Init* and *Death* to the attack, walking, working and building animations). The script decides the frames shown, waits, movement and turning, and signals the engine at the right moment: an attack hits, a worker finishes gathering, a building lands. | Gathering, attacks, construction, movement under script control |

The animation scripts set the exact timing of many actions: how long a worker spends at a mineral field,
when an attack deals damage. An exact simulation therefore needs them, and they are read from the
installation.

## Terrain: `tileset\*`

Eight tilesets, each made of the same files: `ashworld`, `badlands`, `desert`, `ice`, `install`, `jungle`,
`platform` and `twilight` (`tileset\badlands.cv5`, `tileset\badlands.vf4`…). The classic archives also
hold `-nc` variants of six of them, and `tileset\<name>\dddata.bin` for each.

| File | What it holds | Used by |
| --- | --- | --- |
| `.cv5` | Tile groups: each references 16 MegaTiles and holds their settings (walkable, buildable, creep, height) and the edge values that match neighbours; doodad groups hold doodad settings instead | Map, construction (buildability), creep |
| `.vf4` | Per MegaTile, the flags of each of its 4 × 4 MiniTiles: walkable, height, blocks view | Map walkability, pathfinding, vision |
| `.vx4` | Per MegaTile, the 4 × 4 MiniTile graphics it is drawn with | Not used by the simulation |
| `.vr4` | The 8 × 8 pixel graphics of each MiniTile | Not used by the simulation |
| `.wpe` | The tileset's palette | Not used by the simulation |
| `dddata.bin` | Placement data of the tileset's doodads | Map (doodads placed on the terrain) |

## Maps: CHK

A map is a CHK file: inside a `.scm` or `.scx` archive (an MPQ) as `staredit\scenario.chk`, and also stored
inside every replay. It holds, in named sections, the map's size and tileset, the tile of every position,
the starting units (including mineral fields and geysers), the start locations, the players' races and
forces, and the triggers. Specified in `formats/chk.md`.

## Summary by need

| Need | Files |
| --- | --- |
| Read a game's setup | The replay's CHK |
| Economy and production | `units.dat`, `upgrades.dat`, `techdata.dat`, `orders.dat`, `flingy.dat`, `sprites.dat`, `images.dat`, `iscript.bin`, the map's tileset (`.cv5`, `.vf4`) |
| Combat | The above, and `weapons.dat` |
| Names and hotkeys | `stat_txt.tbl` |
| Display only (never needed by the simulation) | `sfxdata`, `portdata`, `mapdata`, `.vx4`, `.vr4`, `.wpe`, `images.tbl` |

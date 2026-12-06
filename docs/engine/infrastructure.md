# Infrastructure

The components a simulation of the game needs, before any single mechanic: reading the game's data,
representing a game, advancing it frame by frame and checking it. Each component is specified in detail in
`formats/` or `model/`; this page says what each one is for, what it must provide and which crate holds it.

```
 installation ──► archives ──► file readers ──► rules ─────────┐
 (CASC / MPQ)     (sc-data)    (sc-data)        (engine)       │
                                    │                          v
                                    └──► cache ──► generated   world ◄── commands ◄── replay
                                         (sc-data) tables       │        (engine)     (replay crate)
                                                   (sc-tables)  v
                                                              frame loop ──► systems ──► trace
                                                              (engine)       (engine)    (engine)
```

## 1. Finding the game

| | |
| --- | --- |
| Purpose | Locate the user's installation and identify its exact version. |
| Provides | The installation folder, the edition (classic or Remastered) and a version key that changes with every game patch. |
| Crate | `sc-data` |
| Requirements | `GF` |

Remastered describes its installation and build in `.build.info`; the classic game is identified by its
archives. Without an installation, the simulator is not available and the estimator is used.

## 2. Archives

| | |
| --- | --- |
| Purpose | Read a file by its name (`arr\units.dat`) from the game's archives. |
| Provides | The bytes of a named file, or a clear error when it is missing. |
| Crate | `sc-data` |
| Requirements | `FMT` (`formats/casc.md`, `formats/mpq.md`) |

Two archive formats exist: **CASC** for Remastered (a content-addressed store: indexes, an encoding table,
a root table of names, compressed blocks) and **MPQ** for the classic game and for maps (`.scm`, `.scx`).
Only the few files the simulation needs are ever extracted.

## 3. File readers

| | |
| --- | --- |
| Purpose | Decode each data file into typed Rust structures, with every field, used or not. |
| Provides | `units.dat`, `flingy.dat`, `weapons.dat`, `upgrades.dat`, `techdata.dat`, `orders.dat`, `sprites.dat`, `images.dat`; `stat_txt.tbl`; `iscript.bin`; CHK maps; tileset `.cv5`, `.vf4` and `dddata.bin`. |
| Crate | `sc-data` |
| Requirements | `FMT` (one document per format) |

Readers decode; they hold no game logic. Each is tested against the real file: entry counts, known values.
A dump tool prints any file as text, for inspection.

## 4. Cache

| | |
| --- | --- |
| Purpose | Read the installation once per game version. |
| Provides | The decoded files in a compact form of our own, under `%APPDATA%\Build Order Studio\gamedata\<version key>\`. |
| Crate | `sc-data` |
| Requirements | `GF` |

The cache is the user's own copy on their own computer. It is rebuilt only when the version key changes.

## 5. Generated tables

| | |
| --- | --- |
| Purpose | Numeric facts available without an installation. |
| Provides | Rust constants for units, flingy, weapons, technologies, upgrades and order flags, with the game version they were generated from. |
| Crate | `sc-tables` |
| Requirements | `GF` |

A script reads the game's files and writes the tables; running it again on the same version produces the
same file. The estimator uses these tables, so it works on the game's exact numbers too.

## 6. Rules

| | |
| --- | --- |
| Purpose | One place to ask any static fact of the game: a unit's cost, a weapon's cooldown, an order's flags, an animation script. |
| Provides | Typed access to the decoded files (from the cache) or to the generated tables. |
| Crate | `engine` |
| Requirements | `MDL` |

Systems never read files; they ask the rules.

## 7. Numbers and randomness

| | |
| --- | --- |
| Purpose | Compute exactly as the game does. |
| Provides | The game's number formats (positions, speeds and directions with a fractional part, stored as integers), its rounding, and its pseudo-random generator. |
| Crate | `engine` (`core`) |
| Requirements | `MDL` (`model/numbers.md`, `model/random.md`) |

A difference of one unit in the last place, or one random draw out of order, changes the game. These are
specified and tested before any mechanic uses them.

## 8. World

| | |
| --- | --- |
| Purpose | The complete state of a game at one frame. |
| Provides | The map and its terrain, the players (resources, supply, research, upgrades), the units (type, owner, position, orders, timers, cargo, animation state) and the identifiers commands refer to. |
| Crate | `engine` (`world`) |
| Requirements | `MDL` (`model/world.md`) |

The world is plain data. Systems change it; nothing else does.

## 9. Map and terrain

| | |
| --- | --- |
| Purpose | Where units can walk and buildings can be placed. |
| Provides | Walkability and height per MiniTile, buildability and creep per tile, doodads, start locations, resources placed on the map. |
| Crate | `engine` (`map`), from the CHK and the tileset |
| Requirements | `MAP` |

## 10. Commands

| | |
| --- | --- |
| Purpose | Turn the replay's commands into actions on the world. |
| Provides | Selections and hotkey groups per player, and each command applied to the selected units at its frame. |
| Crate | `engine` (`input`), fed by the replay crate |
| Requirements | `CMD` |

## 11. Frame loop

| | |
| --- | --- |
| Purpose | Advance the world by one frame, exactly as the game does. |
| Provides | The phases of a frame in the game's order: commands, orders, animation scripts, movement, production, and the rest. |
| Crate | `engine` (`step`) |
| Requirements | `MDL` (`model/frame.md`) |

The order of the phases is part of the game's behaviour: two systems run in the wrong order give a
different result.

## 12. Systems

| | |
| --- | --- |
| Purpose | The mechanics of the game, one module each. |
| Provides | Orders, animation, movement, pathfinding, economy, production, construction, larvae, supply, research, combat, spells, vision, transport. |
| Crate | `engine` (`orders`, `anim`, `systems/…`) |
| Requirements | One area per mechanic ([requirements.md](requirements.md)) |

## 13. Trace and comparison

| | |
| --- | --- |
| Purpose | Prove the simulation right, or find the first frame where it goes wrong. |
| Provides | A frame-by-frame record of the state, and a comparison that reports the first difference. |
| Crate | `engine` (`trace`), used only by tests and development tools |
| Requirements | `VAL` ([validation.md](validation.md)) |

## 14. The bridge to the viewer

| | |
| --- | --- |
| Purpose | Give the viewer the times of a replay. |
| Provides | One interface with two implementations: the simulator when the game is installed, the estimator otherwise, and which one answered. |
| Crate | `buildorder` |
| Requirements | `VAL` |

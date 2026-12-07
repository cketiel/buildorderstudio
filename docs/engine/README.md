# Game engine specification

This folder specifies the game engine simulator of Build Order Studio: a program that replays the commands
of a StarCraft: Brood War game and computes, frame by frame, what happened in it. With it, the viewer can
show exact times instead of estimates: when each order was really accepted, when production started, how
many minerals and how much gas each player had at every moment.

The specification describes **the game**, not a program. It says what StarCraft does, with which numbers
and in which order, and where each fact comes from. The code in `crates/` implements it; every
implemented rule names the requirement it satisfies.

## Scope

The specification covers the whole game engine:

- the game's data files and the formats they are stored in;
- the model of a game: the frame, the world, players, units, numbers and randomness;
- every mechanic: orders, animation scripts, movement, pathfinding, economy, production, construction,
  larvae, supply, research, combat, spells, vision and the rest.

The simulator is built in the same order a build order needs it: the foundations (reading the game's data,
the world, the frame, the commands) and the economy and production mechanics come first. Every other
mechanic is specified here in full and implemented when a feature of Build Order Studio needs it.

## Principles

1. **Behaviour, not code.** A requirement states an observable fact of the game: an input, a state, a
   result. It never describes how another program is written.
2. **Every fact has a source.** Numbers come from the game's own data files, from public documentation of
   the formats, from public references such as BWAPI's type tables, or from our own measurements. Each
   source is listed in [sources.md](sources.md).
3. **No guessing.** A value that has not been checked is not written down. When a fact is uncertain, the
   specification says so and names the test that will settle it.
4. **Exactness.** The goal is the same result as the game, frame by frame, including its oddities. A
   "better" behaviour that changes the result is a defect.
5. **Our own design.** The simulator's structure follows this specification and the needs of Build Order
   Studio: small modules, plain data, deterministic steps, testable in isolation.
6. **The game's files stay with the game.** Blizzard's data files are read from the user's installation and
   never distributed. Numeric facts needed without an installation are kept as generated tables, with
   their origin recorded.

## Documents

| Document | Contents |
| --- | --- |
| [motivation.md](motivation.md) | Why Build Order Studio needs a simulator: what a replay holds, why exactness matters, how the data is made reliable |
| [infrastructure.md](infrastructure.md) | The components every mechanic stands on: archives, readers, cache, tables, world, frame loop, trace |
| [current-model.md](current-model.md) | What today's model approximates and infers, and what the simulator needs to compute it exactly |
| [glossary.md](glossary.md) | The terms used across the specification |
| [game-files.md](game-files.md) | Every data file of the game: what it holds, where it lives, what uses it |
| [requirements.md](requirements.md) | How requirements are written, the areas they belong to and their index |
| [validation.md](validation.md) | How the simulator is checked against the game |
| [sources.md](sources.md) | The sources of the facts in this specification |
| [formats/](formats/) | The binary formats: [dat](formats/dat.md), [tbl](formats/tbl.md), [iscript](formats/iscript.md), [chk](formats/chk.md), [tileset](formats/tileset.md), [mpq](formats/mpq.md), [casc](formats/casc.md) |
| [model/](model/) | The model of a game: [commands](model/commands.md), [frame](model/frame.md), [random](model/random.md), [world](model/world.md), [numbers](model/numbers.md) |
| [mechanics/](mechanics/) | One document per mechanic: [production](mechanics/production.md), [economy](mechanics/economy.md), [larvae](mechanics/larvae.md), [supply](mechanics/supply.md), [construction](mechanics/construction.md), [orders](mechanics/orders.md), [animation](mechanics/animation.md), [movement](mechanics/movement.md), [pathfinding](mechanics/pathfinding.md), [map](mechanics/map.md), [research](mechanics/research.md), [combat](mechanics/combat.md), [spells](mechanics/spells.md), [vision](mechanics/vision.md), [transport](mechanics/transport.md) |

Specifications are grouped in three folders as they are written:

| Folder | Contents |
| --- | --- |
| `formats/` | The binary formats: archives (MPQ, CASC), `.dat` tables, `.tbl` strings, `iscript.bin`, maps (CHK), tilesets |
| `model/` | The model of a game: frame and phases, world and entities, numbers, randomness, commands |
| `mechanics/` | One document per mechanic |

## How a mechanic is specified

Each document in `mechanics/` follows the same outline:

1. **Purpose**: the part of the game it describes.
2. **Requirements**: numbered, testable statements (see [requirements.md](requirements.md)).
3. **Data**: the files and fields it reads, such as `units.dat`, *Build Time*.
4. **Place in the frame**: the phase in which it runs, and what runs before and after it.
5. **Edge cases**: the unusual situations and what the game does in each.
6. **Validation**: the situations or replays that check it, and the expected results.
7. **Sources**: where each fact comes from.

## Relation to the rest of the project

| Crate | Role |
| --- | --- |
| `sc-data` | Reads the game's files from the installation: archives, `.dat`, `.tbl`, `iscript.bin`, CHK, tilesets, with a local cache |
| `sc-tables` | Numeric tables generated from the game's data, compiled into the application |
| `engine` | The simulator |
| `buildorder` | Asks for the times of a replay: from the simulator when the game is installed, from the estimator otherwise |

[ARCHITECTURE.md](../ARCHITECTURE.md) describes the crates that exist today.

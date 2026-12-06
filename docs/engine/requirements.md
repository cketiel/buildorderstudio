# Requirements

How the requirements of the engine specification are written and identified, the areas they belong to,
and the index that traces each one to its code and its test.

## Writing a requirement

A requirement is one testable statement about the game. Its shape:

```text
PRD-QUE-001  <statement>                                   Source: <where the fact comes from>
```

- **One fact per requirement.** If a statement has an "and" that could fail on its own, it is two
  requirements.
- **Observable.** It can be checked from the game's state: resources, units, their orders, their
  positions, the frame something happens in.
- **Exact.** Numbers are given with their unit (frames, pixels, minerals) and their source.
- **Stable identifier.** An identifier is never reused or renumbered. A requirement that turns out to be
  wrong is marked *withdrawn* and replaced by a new one.

### Identifiers

`AREA-TOPIC-NNN`: the area (below), a short topic within it, and a three-digit number.

### Traceability

- The specification document lists its requirements in a table: identifier, statement, source.
- The code that implements a requirement cites it in a comment: `// PRD-QUE-001`.
- The test that checks it names it: `fn prd_que_001_...()`.
- The index below links all three.

## Areas

| Area | Prefix | Covers | Document folder |
| --- | --- | --- | --- |
| Game files | `GF` | Finding and reading the game's files in an installation, caching them | `formats/` |
| Formats | `FMT` | MPQ, CASC, DAT, TBL, iscript, CHK, tilesets | `formats/` |
| Model | `MDL` | Frame and phases, world, entities, numbers, randomness | `model/` |
| Commands | `CMD` | Turning replay commands into actions, selections, hotkey groups | `model/` |
| Orders | `ORD` | The order system: issuing, queuing, interrupting, finishing | `mechanics/` |
| Animation | `ANI` | Running animation scripts and their signals to the engine | `mechanics/` |
| Movement | `MOV` | Acceleration, top speed, turning, collisions | `mechanics/` |
| Pathfinding | `PTH` | Regions, paths, obstacles | `mechanics/` |
| Map | `MAP` | Terrain, walkability, buildability, creep, doodads | `mechanics/` |
| Economy | `ECO` | Mineral and gas gathering, returning cargo, resource depletion | `mechanics/` |
| Production | `PRD` | Training queues, costs, refunds | `mechanics/` |
| Construction | `CON` | Placing buildings, construction by race, add-ons, morphing buildings | `mechanics/` |
| Larvae | `LRV` | Larva generation, limits, morphing | `mechanics/` |
| Supply | `SUP` | Supply used and provided, limits | `mechanics/` |
| Research | `RES` | Technologies and upgrades | `mechanics/` |
| Combat | `CMB` | Targeting, weapons, damage, armor, death | `mechanics/` |
| Spells | `SPL` | Energy and abilities | `mechanics/` |
| Vision | `VIS` | Sight, fog of war, detection, cloaking | `mechanics/` |
| Transport | `TRN` | Loading and unloading | `mechanics/` |
| Validation | `VAL` | Traces and comparison | [validation.md](validation.md) |

## Index

One row per requirement, in identifier order. *Implemented in* names the module; *Verified by* names the
test. Both stay empty until the code and the test exist.

| Identifier | Requirement | Document | Implemented in | Verified by |
| --- | --- | --- | --- | --- |

# Map travel times

Build Order Studio knows how long units take to cross the ladder maps of the current season: from a main to
another main, from a natural to another natural and from a main to its own natural. The times live in the
`maps` crate ([`crates/maps/data/`](../crates/maps/data)) and ship inside the program; nothing is computed
when you use them.

```
buildorderstudio --map-times <file.rep>     the times of the map a replay was played on
buildorderstudio --map-times --list         the maps that have times
```

In the app, a replay on one of these maps shows them in the **Map** section of the panel at the right: where
each player starts, the fastest order to look for the enemy, how the replay's first scout did, how long an
enemy scout takes to get into each main and the attack times of a 1v1 (see the
[manual](MANUAL.md#the-map)).

## The maps

| Map | Bases (clock) | A Probe sees the enemy main, fastest | Slowest |
| --- | --- | --- | --- |
| Aiolos 1.0b | 12, 8, 4 | 0:35 (844) | 0:39 (942) |
| Attitude SE 2.1 | 1, 5, 7, 11 | 0:37 (893) | 0:49 (1187) |
| Backrooms 1.1 | 1, 5, 7, 11 | 0:36 (871) | 0:47 (1139) |
| Colorless Fate 1.1 | 2, 8 | — | — |
| 투혼 1.4 (Fighting Spirit 1.4) | 1, 11, 7, 5 | 0:39 (942) | 0:49 (1188) |
| KnockOut 1.4 | 11, 7, 1, 5 | 0:34 (832) | 0:49 (1168) |
| Octagon SE 2.0 | 5, 7, 1, 11 | 0:39 (932) | 0:49 (1188) |
| Odyssey:RE 2.0 | 1, 7 | — | — |
| Radeon 1.2 | 1, 5, 7, 11 | 0:39 (940) | 0:50 (1199) |

Times are game time at Fastest speed, with frames in brackets (one frame is 42 ms), counted from the move
order of a worker that has already left the mineral line. The dashes are explained under
[Known limits](#known-limits).

## Recognising a map

A map is recognised by its **fingerprint**: the SHA-256 of the sections of its `CHK` that decide where units
can go (`DIM `, `ERA `, `MTXM`, `UNIT`), in the order of the file, each with its name and length; the first
16 hexadecimal digits are kept. A replay carries the same `CHK` as the map file, so a replay finds its map
whatever the map is called, and a new version of a map, with other terrain, does not pick up the times of the
old one. A map that is not in the table has no times; the program says so.

## What was measured

For every pair of bases, both ways:

| Route | Units |
| --- | --- |
| Main to main | SCV, Drone, Probe (a starting worker), Marine, Vulture, Siege Tank, Zealot, Dragoon, Zergling, Hydralisk, Overlord |
| Natural to natural | Marine, Vulture, Siege Tank, Zealot, Dragoon, Zergling, Hydralisk, Overlord |
| Main to its own natural | SCV, Drone, Probe |

No speed upgrades. Each trip gives:

- **sees**: the first frame any tile of the destination's town hall site is visible to the unit's owner.
  Measured for workers and Overlords going to a main: a scout rules a base out when it sees it, not when it
  gets there.
- **arrives**: the first frame the unit is within 40 pixels of the edge of the destination's town hall site.
- **pixels**: the length of the path the unit took.

A trip is a single move order, as a player's single click. Between mains, a ground unit is also sent through
both naturals and through the centre of the map; the fastest of the three is kept, and the table says which
(`via`). Between naturals: one click or through the centre.

The natural of each base is the base with a geyser nearest the main by ground. Where players were seen taking
their natural somewhere in replays, the table marks it as confirmed: every base of Backrooms, Fighting
Spirit, KnockOut, Odyssey:RE and Radeon, two of Attitude and one of Octagon. The others are not confirmed yet.

## How the times were checked

- **Against replays.** In 37 scouting trips from replays of Radeon, Fighting Spirit and KnockOut, workers sent straight to
  scout the enemy main covered 4.7 to 4.85 pixels a frame when nothing slowed them, the same as the measured
  trips (4.72 to 4.85).
- **Against the game's speeds.** Over a long trip each unit moves a little below its top speed in
  `flingy.dat`: Marine 3.9 pixels a frame, Dragoon 4.9, Vulture 6.1, Zergling 5.2.
- **Against the shortest path.** On every map but one, no ground trip was longer than 1.2 times the shortest
  path over walkable tiles.
- **By the tests of the `maps` crate**: every map has every trip, seeing never comes after arriving, and the
  three workers keep the same speed.

## Known limits

- **Odyssey:RE 2.0.** Between the two sides, every ground unit but the Zergling went to and fro for a long
  time before going on: 1.5 to 3 times the shortest path. A replay's scout crossed the map in 1200 frames
  (5389 pixels). Those trips are marked *unreliable* and have no time.
- **Colorless Fate 1.1.** Between the two sides, workers, Vultures, Siege Tanks, Dragoons and Hydralisks
  never arrived, whichever way they were sent: they stop by a mineral field that closes a gap. Zerglings,
  Marines and Zealots do get through. Those trips are marked *unreached*, to be checked in the game.
- One move order measures the path a unit finds by itself. A player who clicks along the way may be faster
  on some maps.
- The times start when the worker is ordered to move, standing by the town hall. Leaving the mineral line,
  and the moment a player sends the scout, are not included.

## The tables

Four tab-separated files; lines starting with `#` are comments.

| File | Columns |
| --- | --- |
| `maps.tsv` | `id` (fingerprint), `title` (as the map names itself), `aka` (the name players use, when the title is in another script), `width`, `height` (tiles) |
| `bases.tsv` | `map`, `base` (from 1), `clock` (1 to 12, the corners read as 1, 5, 7 and 11), `main_x`, `main_y`, `natural_x`, `natural_y` (pixels, town hall centres), `natural` (`confirmed` or empty) |
| `times.tsv` | `map`, `route` (`main-main`, `nat-nat`, `main-nat`), `from`, `to` (base numbers), `unit`, `seen`, `arrived` (frames), `length` (pixels), `via` (empty, `naturals` or `centre`), `status` (`ok`, `unreliable`, `unreached`) |
| `paths.tsv` | `map`, `from`, `to` (base numbers), `unit` (a worker), `points` (`x,y` in pixels, separated by spaces) |

`paths.tsv` keeps the way of each worker's main to main trip, simplified to at most 6 pixels from the real one.
It was recorded on 2026-12-27 by making the trips again: all 144 gave the times of `times.tsv` exactly. It has
Fighting Spirit, KnockOut, Octagon and Radeon; the other maps are still to be recorded.

The colours of the minimap are not map data: `tile_colors.bin` holds the average colour of every tile of the
game's eight tilesets, generated from the installation by `cargo run --release -p sc-data --example tile_colors`.
With it, the terrain a replay carries can be drawn on any map.

`pictures.bin` keeps the picture of the maps that have ways, one colour a tile, so that a build order can be
shown on them without a replay. The other maps are drawn with their start locations only.

When a new season comes, its maps are measured and their rows added; a map that leaves the ladder keeps its
rows, since its replays still exist.

# Map travel times

Build Order Studio knows how long units take to go between the mains and the naturals of 125 maps: those of the
current ladder season, those of past ones since 2018 and others that are often played. The times live in the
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

`--map-times --list` names them all. There are two groups:

- **The current season**: the nine of the table below, with the times under [What was measured](#what-was-measured)
  as well as every trip, the ways and the ground.
- **The other 116 maps**: every trip and way, and the ground.

A map with several versions has one entry for each, since the terrain changes the times.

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

### Every trip, unit by unit

The big map's **Distances** uses a wider set, on every map: from each main and natural to every other
one, both ways, for 21 ground units, and for five of them also with their speed upgrade (Vulture, Zergling, Hydralisk,
Ultralisk and Zealot). The way is chosen with a Zealot and a Dragoon, among one click, the naturals and the centre, and
every other unit follows the best of the same ones. The way drawn is that of the Zealot or of the Dragoon, by the size
of the unit. A trip that goes more than 1.3 times as far as the shortest one between the same two places is taken as a
fault of the simulation and left out; the application then gives the trip measured the other way round, and says so.

### Units that fly

17 flying units were measured too, four of them also with their speed upgrade (Overlord, Shuttle, Observer and Scout):
one alone with one move order, between the same places. They go in a straight line, and the time is that of the line at
top speed plus a start-up of their own, which hardly changes with the distance. So on a map without measures the
application works out the time of a flyer from the length of the line, its speed and the median start-up of its kind
(5092 trips of each, over 120 maps), and says that it is worked out.

### Naturals

The natural of each base is the base with a geyser nearest the main by ground. Where players were seen taking
their natural somewhere in replays, the table marks it as confirmed: every base of Backrooms, Fighting
Spirit, KnockOut, Odyssey:RE and Radeon, two of Attitude and one of Octagon. The others are not confirmed yet. On the maps out of the season, the first expansions of
the replays at hand were compared with them: 157 agreed, and five maps where they did not were corrected (Polypoid
1.22, 1.30 and 1.32, Death Valley 1.0 and Neo The Lost Temple 2.0).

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
- On those two maps about half of the ground trips have no time. On the other seven of the season, every one has.
- One move order measures the path a unit finds by itself. A player who clicks along the way may be faster
  on some maps.
- The times start when the worker is ordered to move, standing by the town hall. Leaving the mineral line,
  and the moment a player sends the scout, are not included.

## The tables

Five tab-separated files and two packs; lines starting with `#` are comments.

| File | Columns |
| --- | --- |
| `maps.tsv` | `id` (fingerprint), `title` (as the map names itself), `aka` (the name players use, when the title is in another script), `width`, `height` (tiles) |
| `bases.tsv` | `map`, `base` (from 1), `clock` (1 to 12, the corners read as 1, 5, 7 and 11), `main_x`, `main_y`, `natural_x`, `natural_y` (pixels, town hall centres), `natural` (`confirmed` or empty) |
| `cards.tsv` | `map`, `author` and `description` (as the map's own description gives them; line breaks as `\n`), and for the maps of the 1v1 ladder `first_season`, `last_season`, `file`, `md5` and `bytes` |
| `times.tsv` | `map`, `route` (`main-main`, `nat-nat`, `main-nat`), `from`, `to` (base numbers), `unit`, `seen`, `arrived` (frames), `length` (pixels), `via` (empty, `naturals` or `centre`), `status` (`ok`, `unreliable`, `unreached`) |
| `paths.tsv` | `map`, `from`, `to` (base numbers), `unit` (a worker), `points` (`x,y` in pixels, separated by spaces) |

A map file has no field for its author: it is taken from the description, when it is written there. The file of a ladder
map is on the game's server, named by its MD5: `https://scrassets.classic.blizzard.com/maps/S1/matchmaking/1v1/<md5>.map`.
When several files have the same terrain, the latest one is given.

`paths.tsv` keeps the way of each worker's main to main trip, simplified to at most 6 pixels from the real one.
It was recorded on 2026-12-27 by making the trips again: all 144 gave the times of `times.tsv` exactly. It has
Fighting Spirit, KnockOut, Octagon and Radeon; the ways of the other maps are in `routes.bin`.

The colours of the minimap are not map data: `tile_colors.bin` holds the average colour of every tile of the
game's eight tilesets, generated from the installation by `cargo run --release -p sc-data --example tile_colors`.
With it, the terrain a replay carries can be drawn on any map.

### The packs

`ground.bin` and `routes.bin` hold something of each map, compressed map by map: the number of maps (`u16`), an index
with the fingerprint (8 bytes) and the length (`u32`) of each, and their data, deflated. Numbers are little-endian.
Only the maps that are looked at are unpacked, so the number of maps does not slow the application down.

- **`ground.bin`** (about 15 KB a map): the size and the tileset, the number of every tile in its tileset, and the mineral
  fields, geysers, buildings nobody owns and start locations, with their positions. It has no picture, no texts, no
  triggers and nothing else of the map file.
- **`routes.bin`** (about 9 KB a map): the number of bases; for each pair of places, the turns of the small and the
  large way (a count and `x`, `y` in pixels); the frames and then the pixels of each unit on each pair (`0xFFFF`: no
  reliable trip); for each pair of mains, when each worker and the Overlord see it and arrive; and the frames of each
  flying unit on each pair of places.

With `ground.bin` a build order can be shown on a map without a replay. For a map that is not in it, the ground is kept in
`%APPDATA%\Build Order Studio\maps` when a build order is saved from a replay of that map.

## Map files

An `.scx` or `.scm` file is an MPQ archive with the map (`staredit\scenario.chk`) inside. The application reads that file
with its own reader, stored, imploded or deflated, and tolerates the archives that map protectors leave with odd headers and
tables. The map is recognised by its fingerprint like that of a replay. Nothing is written to the file.

When a new season comes, its maps are measured and added; a map that leaves the ladder keeps its
rows, since its replays still exist.

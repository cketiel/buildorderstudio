# The current model and its limits

Before the simulator, Build Order Studio computes a replay's build order with a model of the game: the
replay crate (`crates/replay/src/build_order.rs`, `scout.rs`, `tech.rs`, `data.rs`) for replays, and
`crates/buildorder/src/retime.rs` for build orders written by hand. This page lists, from that code, every
value the model **approximates** and every conclusion it **infers**, what the simulator needs to compute it
exactly, and how the result will be checked.

The two kinds are different:

- An **approximation** is a value the model knows to be inexact: a rate, an average, a convention.
- An **inference** is a conclusion drawn from the commands by a rule that is believed to match the game.
  It is usually right, but nothing in the model proves it. The simulator is needed to **verify** it, and
  to correct the cases where it is wrong.

## Approximations

### A1. Mineral and gas income

| | |
| --- | --- |
| Code | `Economy` in `build_order.rs`: `GATHER_PER_FRAME = 0.042` per worker; `FIRST_TRIP_FRAMES = 50` before a new worker's first return; past `FULL_RATE_PER_PATCH = 2` workers per patch (with `PATCHES_PER_BASE = 8`) the extra ones gather half as much; a finished refinery takes `GAS_WORKERS = 3` workers. The rate was calibrated on two professional replays. |
| Why it is inexact | Real income depends on each mineral field's distance to the town hall, on workers waiting their turn at a field, on the timing of the gathering animation and on the path each worker takes. A constant rate averages all of it. Workers sent to scout or lost in combat keep counting as miners, and so does an SCV while it builds (a Drone that becomes a building stops counting). |
| Effect | The resources at each moment are estimated, so the decision "could the player pay for this click?" can be wrong by a few frames, and every step after it moves. |
| Exact computation needs | Gathering as the game does it: the order system (`ORD`), the gathering animation scripts (`ANI`), worker movement between field and town hall (`MOV`), the map's mineral fields and their positions (`MAP`), and the gathering rules (`ECO`). |
| Verified by | Minerals and gas of each player, frame by frame, against reference traces of the corpus (`VAL`). |
| In the engine | `crates/engine/src/gather.rs` simulates each worker's trip on the replay's map: field occupancy, cargo of 8, depletion, 3 workers per refinery. Still approximate: straight-line walks, average mining time, workers spread evenly instead of following the player's clicks. Within 2 % of the reference between 1 and 2 minutes; above it later, since scouts and idle workers are not modelled. |

### A2. Time from a building's click to its start

| | |
| --- | --- |
| Code | `BUILD_WALK_FRAMES = 19` (0.8 s), the same for every building. |
| Why it is inexact | The real time is the walk of the chosen worker from where it is to the site, which depends on the distance and the path; a proxy or an expansion takes far longer. |
| Exact computation needs | Which worker was ordered (`CMD`), its position, its movement and path (`MOV`, `PTH`), and the moment construction starts on arrival (`CON`). |
| Verified by | Construction start frames against reference traces. |
| In the engine | Still the 19-frame constant. A walk computed from the distance was tried and was less accurate: players usually send the worker ahead, so the delay barely depends on the distance until the worker's own moves are simulated. |

### A3. Deaths and the supply of long games

| | |
| --- | --- |
| Code | Units are never removed: the replay records no deaths. Supply used only grows (except for cancelled orders), and a building is marked lost only when another one is placed on the same spot (`mark_lost`), with the latest frame it can have been lost. |
| Why it is inexact | Units die in combat; their supply is freed and their production stops. The longer the game, the further the supply drifts. |
| Exact computation needs | Combat (`CMB`), spells (`SPL`), and everything that removes a unit. |
| Verified by | Supply and unit counts against reference traces, over whole games. |
| In the engine | Units hold places in the game's unit table (MDL-WLD-021). A unit whose exact tag a command named is known dead when a later command names its place with a newer generation; it then leaves play and frees its supply. Only deaths whose place is reused and then selected are seen, late; combat is still not simulated. |

### A4. Times of a hand-written build order (`retime.rs`)

| | |
| --- | --- |
| Code | `MINERALS_PER_FRAME = 0.045` and `GAS_PER_FRAME = 0.036` per worker, at most `MINERS_PER_BASE = 18` miners per base and `ON_GAS = 3` per finished gas building. |
| Why it is inexact | Same as A1, without even the replay's commands to anchor it. |
| Exact computation needs | A hand-written build order turned into commands (which worker, which position) and simulated on a chosen map with the whole economy. |
| Verified by | Times against a replay that plays the same build order on the same map. |

## Inferences

These rules give results close to the real ones on the test corpus. They need the simulator to be proven,
and to fix the cases where they fail.

### I1. Which clicks the game accepted

| | |
| --- | --- |
| Code | `State::apply` turns down an order when the building's queue is full, when there is no larva, when supply is missing for the first order of the queue, when a requirement is not met, or when the estimated resources (A1) cannot pay for it. |
| What it assumes | A Protoss or Terran building makes one unit at a time and holds five orders (`QUEUE_SLOTS = 5`); an order is paid when it enters the queue; supply is checked only for the order whose turn has come. |
| Why it needs verifying | The queue rules are believed to match the game, but every acceptance also depends on the estimated resources. A wrong acceptance shifts the whole queue. |
| Verified by | Replay consistency (a unit later selected and given orders must have been trained) and the accepted orders against reference traces (`PRD`, `VAL`). |

### I2. When production really started

| | |
| --- | --- |
| Code | A queued unit starts when the one ahead finishes, or when supply is freed; the click stays in `order_frame`. |
| Why it needs verifying | It is exact only if the queue (I1), the production times (I7) and the supply (A3) are. |
| Verified by | Production start frames against reference traces. |

### I3. Zerg larvae

| | |
| --- | --- |
| Code | Up to `MAX_LARVA = 3` larvae per hatchery, a new one every `LARVA_FRAMES = 342` frames (the same in `retime.rs`). |
| Why it needs verifying | The maximum of 3 is confirmed on reference traces; the interval is not fixed but ranges from about 334 to 346 frames (LRV-GEN-001). |
| Verified by | `LRV` requirements, measured on replays and against reference traces. |

### I4. Supply

| | |
| --- | --- |
| Code | Supply providers count once finished; the starting supply comes from `data::start_supply_cap_x2`; the cap is `MAX_SUPPLY_X2 = 400` (200). |
| Why it needs verifying | Exact only with deaths (A3) and exact completion times (I2). |
| Verified by | `SUP` requirements and supply against reference traces. |

### I5. Cancellations and refunds

| | |
| --- | --- |
| Code | A cancel command does not say what it cancels. The model puts it on the last matching order (`cancel`), within `BUILD_TRAVEL_FRAMES = 600` frames for a building; `restore_needed` gives a building back when a later order proves it existed (research at an Armory "cancelled" before). A cancelled building returns `BUILDING_REFUND = 0.75` of its cost. |
| Why it needs verifying | The command's target is the unit selected when it was given; the model guesses it from the order list. The refund share is not yet checked against the game. |
| Exact computation needs | Selections tracked per player (`CMD`) and the cancel rules of each kind of order (`PRD`, `CON`, `RES`). |
| Verified by | Cancelled orders and resources after a cancel, against reference traces. |

### I6. Repeated and lost placements

| | |
| --- | --- |
| Code | A building placed again at the same position within `BUILD_REPEAT_FRAMES = 240` frames is a repeated click (`mark_repeated_placement`); later, it shows that the first one was lost (`mark_lost`). |
| Why it needs verifying | A placement can fail for other reasons (blocked site, the worker interrupted) that only the simulation sees. |
| Verified by | `CON` requirements and buildings started against reference traces. |

### I7. The game's data tables

| | |
| --- | --- |
| Code | `game_tables.rs`, generated from the installation's `units.dat`, `upgrades.dat`, `techdata.dat` and `stat_txt.tbl` by `sc-data/examples/extract_tables.rs` (every entry, every setting a build order can use). `data.rs` keeps the names and kinds the program shows; upgrade costs, gas, times and levels, and two units per order, are read from the generated tables. `tech.rs` holds the requirements. |
| Status | Done for costs, times and supply: `check_tables` finds no difference with StarCraft 1.23.10 (Lair and Hive excepted on purpose: their supply is counted once, on the Hatchery they morph from), and a test checks `data.rs` and `tech.rs` against the generated tables and flags (power, worker, two units per egg). |
| Still open | The requirements table is not in the DAT files (PRD-REQ-002); `tech.rs` stays transcribed from BWAPI and is checked against the flags it can be. |

### I8. Scouting

| | |
| --- | --- |
| Code | `scout.rs`: the first move or right click on the ground, far from the base (a quarter of the map's larger side), by a single unit that never produced anything, between 0:10 and 6:00. Zerg Overlords are told apart from Drones by indirect clues. |
| Why it needs verifying | The replay does not say which unit is a worker. The simulator knows every unit's type. |
| Verified by | The type and destination of the unit moved, in the simulation. |

## What it took to raise the precision

The current model reached its precision step by step, and each step showed why a simulator is needed:

1. **Production queues** (five orders, paid on entering) moved each unit from its click to its real start.
2. **An estimated economy** let the model turn down clicks the player could not pay for. It was calibrated
   on professional replays, and it is still a rate.
3. **The tech tree** caught cancellations attributed to the wrong order.
4. **Scouting** came from tracking selections and hotkey groups, which the simulator also needs.

Each step improved the result, and none can prove it. The simulator replaces the approximations with the
game's own rules and data, and checks every inference on the whole corpus. Until it exists, every time the
model derives is shown as an estimate.

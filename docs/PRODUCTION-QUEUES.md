# Production queues and start times (design, in progress)

A replay records clicks, not the game. A player clicks "Train Probe" many times and the game turns most clicks down for lack of minerals; the replay does not say which. This document records the game's rules, checked in source code, and the conventions the viewer will follow.

Status: implemented on 2026-12-06 (`crates/rep-core/src/build_order.rs`, `crates/rep-core/src/scout.rs`). Travel time 0.8 s by convention.

## The game's rules

- A Protoss or Terran building makes **one unit at a time**.
- Its queue holds **5 orders in total**: the one in production and 4 waiting (`static_vector<…, 5> build_queue`).
- An order **enters the queue only with its minerals and gas**, which are **paid on entering**, not when production starts. Without them, the order is turned down.
- **Supply is checked only for the first order of the queue.** When its turn comes without supply, the building waits and retries every frame until there is supply.
- Buildings are paid when construction starts (`build_queue_push` does not charge for buildings).
- Worker top speed: 4.92 pixels a frame for Probe, SCV and Drone (BWAPI `UnitType.cpp`). A tile is 32 pixels.

## Conventions

- **A step is placed when production really starts.**
  - For a queued unit, that is when the one ahead of it finishes, or when supply is free.
- **When a unit entered the queue** shows as a small mark on the right of the step of the unit being made at that moment. It can be shown or hidden.
  - Example: Probe #6 starts at 0:15. At its right, "#7 queued 0:24". Probe #7 starts at 0:28.
- **Protoss and Terran buildings:**
  - The click comes before the start: the worker has to walk to the site.
  - The step is placed at the start, and the click time shows on the right of the same step.
  - The start is the click plus **0.8 s** (the owner's convention for a nearby worker). Resources are checked at the start.
- **Research and upgrades:** no queue. One at a time per building, paid at the start.
- **Zerg:** no queue. A unit starts when there is a larva and the resources.

### Travel time of a nearby worker

By convention **0.8 s** (19 frames), decided by the owner on 2026-12-06. Possible later refinement: when the site is far from the town hall the worker comes from (a proxy, an expansion), use the distance from the replay's map (worker speed 4.92 pixels a frame).

## Scouting

Sending a worker to scout is a step of its own: when it happens (with the first Pylon, the first Gateway, at 1:30…) is part of each build order's strategy. It shows by default and can be hidden.

Detection in a replay: the commands carry selections (unit tags), hotkey groups and right clicks or moves with a map position. A scout is the first right click or move to the ground, far from the player's own base, given to a single unit that is not a producer (a town hall's right click is its rally point). In the early game the only mobile units are workers (and Zerg Overlords, which cannot be told apart from Drones without the engine simulator). Example: Krasnov (Krasnov - El_Probe - 3.rep) sends a Probe at 1:09.7 with queued waypoints to the other corners.

Refinements found on the test corpus:

- Scouting counts only from 0:10: earlier ground moves are the first Overlord or a rally point, and those units are left out afterwards.
- Zerg: a starting unit moved in the first 10 seconds is the Overlord, even when a group selection sent it to the minerals with the Drones. A larva morphed into anything but a Drone is left out.
- Only the first scout per player, before 6:00. Far means a quarter of the map's larger side from the base.
- It is a step of its own (`Item::Scout`, `Scouting` in `.bo` files): the editor adds, moves and deletes it like any step.

Display: no card. A dashed line from the axis with the worker in a dashed circle and a dashed pill "Scout · 1:10". On paper: the time takes the supply's place between dashed rules, an arrow ⇢ replaces the dash, the name in italics.


## Estimated economy (until the engine simulator exists)

Minerals and gas are estimated from the worker count and a mining rate per worker. Every time derived from the estimate is marked as estimated.

These times will become exact when the game engine simulator replaces the estimate.

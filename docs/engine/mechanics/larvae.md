# Larvae

## Purpose

How Zerg hatcheries, lairs and hives make larvae, how many they keep, and how a larva morphs into a unit.
In the current model this is inference I3 ([current-model.md](../current-model.md)).

## Data

| File | What it gives |
| --- | --- |
| `units.dat` | The Larva type, the town hall types that make larvae, the cost and `build_time` of each unit a larva becomes |
| `orders.dat` | The larva's orders and the order that produces new larvae |
| CHK, replay | The starting hatchery of each Zerg player |

## Requirements

| Identifier | Requirement | Source |
| --- | --- | --- |
| LRV-GEN-001 | A Hatchery, Lair or Hive checks its larvae once per order cycle of the unit, that is, on the frames where the unit's order timer is 0 (every 9 frames). If 3 of its larvae are present, nothing happens and the larva timer stays where it is. Otherwise the larva timer goes down by 1, or, when it is already 0, a larva is spawned: the timer is set to 37 after a spawn, or to 3 if no larva could be placed. So two spawns are 38 cycles apart, 342 frames when the cycle is regular. Every 150 frames the game gives each unit a new order timer, from 0 to 7 by its place in the unit list; this shifts the cycle and spreads the measured intervals from 328 to 355 frames, mostly 334 to 346. | Reference traces, 2 199 intervals |
| LRV-GEN-002 | A hatchery holds at most 3 larvae: after 2 264 measured spawns, never more than 3 were alive. | Reference traces |
| LRV-GEN-003 | Using a larva does not reset the larva timer: while 3 larvae are present the timer is frozen, and it resumes from the same value once one is used. | Reference traces |
| LRV-GEN-004 | A Zerg player starts with a completed Hatchery, 3 larvae and 1 Overlord (ECO-STA-001). | Reference traces, 20 games, 48 players |
| LRV-MOR-001 | Train (`0x1F`) or unit morph (`0x23`) on a selected larva turns it into an egg of the unit named. It pays the unit's cost and takes the unit's `build_time`. | Commands; PRD-CST-001 |
| LRV-MOR-002 | One train command can morph several selected larvae on the same frame, one unit each: 1 358 commands morphed 1 larva 837 times, 2 larvae 306 times, 3 larvae 204 times, and up to 11. Which larvae are chosen when not all can be paid is *to be checked*. | Reference traces |
| LRV-MOR-003 | A Zergling or Scourge egg gives two units for one order and one cost: the egg becomes one unit and a second is made on the same frame. The egg reserves the supply of both (1 for two Zerglings). | Reference traces, about 550 eggs |
| LRV-MOR-005 | A Drone just born from an egg carries a birth order for 15 frames before it can take orders. | Reference traces |
| LRV-MOR-004 | Cancelling an egg returns the full cost of the unit it was making, and the egg turns back into a larva. | Not seen in the corpus; *to be checked* |
| LRV-POS-001 | A larva that is off creep and not moving to its hatchery dies. Otherwise it wanders near its hatchery, choosing its step with a random number (MDL-RND-007). | Not seen in the corpus; *to be checked* |

## Place in the frame

Larva generation runs with the hatchery's update in each frame ([frame.md](../model/frame.md)).

## Edge cases

- Three larvae used on the same frame, then the timer.
- A hatchery that morphs into a Lair while it makes larvae.
- A hatchery destroyed with eggs nearby.

## Validation

- The frames on which larvae appear, measured on replays where a player uses every larva as soon as it
  appears, match the simulation.
- The larvae used by each order in the corpus exist in the simulation.

## Sources

`units.dat`, `orders.dat`, our measurements, and the current model's code (`build_order.rs`)
([sources.md](../sources.md)).

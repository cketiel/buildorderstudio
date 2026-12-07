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
| LRV-GEN-001 | A Hatchery, Lair or Hive makes a new larva while it has fewer than its maximum. Measured: the interval between two spawns of a hatchery ranges from about 334 to 346 frames, most often 336 to 343, whatever the number of larvae alive. The current model's 342 is close but not exact; the rule behind the spread (a timer and a random term, or the frame phase) is *to be checked*. | Reference traces, 2 199 intervals |
| LRV-GEN-002 | A hatchery holds at most 3 larvae: after 2 264 measured spawns, never more than 3 were alive. | Reference traces |
| LRV-GEN-003 | What happens to the timer when a larva is used while the hatchery is full, or when the last larva is used, is *to be checked*. | Measurement |
| LRV-GEN-004 | A Zerg player starts with a hatchery and a number of larvae that is *to be checked* (ECO-STA-001). | Measurement |
| LRV-MOR-001 | Train (`0x1F`) or unit morph (`0x23`) on a selected larva turns it into an egg of the unit named. It pays the unit's cost and takes the unit's `build_time`. | Commands; PRD-CST-001 |
| LRV-MOR-002 | When several larvae are selected and one unit is ordered, which larva morphs, and whether more than one does, is *to be checked*. | Measurement |
| LRV-MOR-003 | A Zergling or Scourge egg gives two units for one order and one cost. The supply of each unit is `supply_required` in half units. | *To be checked*; `units.dat` |
| LRV-MOR-005 | A Drone just born from an egg carries a birth order for 15 frames before it can take orders. | Reference traces |
| LRV-MOR-004 | Cancelling an egg returns its cost (share *to be checked*) and gives back the larva. | Measurement |
| LRV-POS-001 | Larvae move around their hatchery. A larva too far from its hatchery is lost or moves back; the rule is *to be checked*. | Measurement |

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

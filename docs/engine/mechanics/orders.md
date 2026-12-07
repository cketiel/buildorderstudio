# Orders

## Purpose

Every unit carries out one **order** at a time: move, attack, gather, build, train, and the others of
`orders.dat`. Commands give orders; orders run frame by frame until they finish or are replaced. Every
other mechanic runs through this system.

## Data

| File | Field | Use (PyMS) |
| --- | --- | --- |
| `orders.dat` | `interruptable` | The order can be interrupted by a new one |
| `orders.dat` | `queueable` | The order can be queued (Shift) |
| `orders.dat` | `use_weapon_targeting`, `targeting` | The order uses a weapon's targeting rules |
| `orders.dat` | `technology_energy` | The technology whose energy cost the order spends |
| `orders.dat` | `iscript_animation` | The animation played while the order runs ([iscript.md](../formats/iscript.md)) |
| `orders.dat` | `obscured_order` | The order used instead when the target is under fog of war |
| `orders.dat` | `requirements` | Index of the order's requirements |
| `orders.dat` | `waypoints_slowdown`, `obstructable`, `changes_subunit_order`, `disabled_maintain_unit_target`, `flee_unreturnable_damage` | Behaviour flags |
| `units.dat` | `return_to_idle` and the AI orders | The order a unit takes when it has nothing to do |

## Requirements

| Identifier | Requirement | Source |
| --- | --- | --- |
| ORD-RUN-001 | A unit has one current order, with its target (a position, a unit or none), and a queue of later orders. | *To be checked* |
| ORD-RUN-002 | A command turns into an order for every unit of the player's selection that can take it ([commands.md](../model/commands.md)). Which units of a mixed selection take which order is *to be checked*. | Measurement |
| ORD-RUN-003 | A queued command (Shift) adds the order to the queue when the order is `queueable`. Otherwise it replaces the current order. | `orders.dat`; *to be checked* |
| ORD-RUN-004 | An order that is not `interruptable` keeps running when a new command arrives. When the new order starts is *to be checked*. | `orders.dat`; measurement |
| ORD-RUN-005 | When an order finishes, the next queued order starts. When there is none, the unit takes its `return_to_idle` order. | `units.dat`; *to be checked* |
| ORD-RUN-006 | An order can wait for its animation: it continues when the animation script sends `sigorder`, and `orderdone` clears that signal (ANI-SIG-001). | `iscript.bin` |
| ORD-RUN-007 | An order runs in **states**. The states of each order used by the economy and production (gather, return cargo, build, train, research, morph) are specified in their mechanic's document as they are measured. | Measurement |
| ORD-RUN-008 | While an animation is between `nobrkcodestart` and `nobrkcodeend`, new orders are held until the end of that block (ANI-SIG-003). | `iscript.bin` |

## Place in the frame

Commands are applied at the start of a frame and change orders. Then each unit's order runs in the update
phase ([frame.md](../model/frame.md)).

## Edge cases

- A command on the frame an order finishes.
- A selection with units of several types.
- A target unit that dies or becomes invisible while an order runs.

## Validation

- The order of every unit in the reference traces matches the simulation, frame by frame.

## Sources

`orders.dat`, `units.dat` and `iscript.bin`, as described by PyMS ([sources.md](../sources.md)), and our
measurements.

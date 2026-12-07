# Animation scripts

## Purpose

Each image runs its script of `iscript.bin` frame by frame ([iscript.md](../formats/iscript.md)). The
scripts do more than draw: they set the timing of attacks and of gathering, move some units, and tell orders
when they may continue. The simulator runs every command that changes the game. Commands that only draw or
play sound are run for their timing and otherwise ignored.

## Data

| File | What it gives |
| --- | --- |
| `iscript.bin` | Scripts, animations and commands |
| `images.dat` | Each image's script id and whether it runs the full script (`Use Full Iscript`) |
| `sprites.dat`, `units.dat` | Which image a unit shows |
| `orders.dat` | The animation each order plays (`iscript_animation`) |

## Requirements

### Running a script

| Identifier | Requirement | Source |
| --- | --- | --- |
| ANI-RUN-001 | An image starts by running its script's `Init` animation. | PyMS |
| ANI-RUN-002 | Playing an animation means running the script from that animation's offset. | PyMS |
| ANI-RUN-003 | Only images with `Use Full Iscript` run animations other than `Init` and `Death`. | PyMS, images.dat |
| ANI-RUN-004 | A script runs commands one after another, in the same frame, until a command makes it wait (`wait`, `waitrand`) or stop (`end`, `ignorerest`). | PyMS; *to be checked* |
| ANI-RUN-005 | `wait n` makes the script resume after *n* frames. Whether the frame it is read on counts as one of the *n* is *to be checked*. | PyMS; measurement |
| ANI-RUN-006 | `waitrand a b` waits a random number of frames between *a* and *b*, drawn from the generator ([random.md](../model/random.md)). Whether *b* is included is *to be checked*. | PyMS; measurement |
| ANI-RUN-007 | `goto` jumps; `call` jumps and `return` comes back after the `call`. How deep calls can nest is *to be checked*. | PyMS |
| ANI-RUN-008 | `randcondjmp n label` jumps with a chance of *n* out of 255 (in PyMS's words). The exact comparison is *to be checked*. | PyMS |
| ANI-RUN-009 | When a new animation is played, the script leaves the current one at once. | *To be checked* |

### Signals to the game

| Identifier | Requirement | Source |
| --- | --- | --- |
| ANI-SIG-001 | `sigorder n` lets the unit's current order continue when it is waiting for its animation. `orderdone n` clears that signal. | PyMS |
| ANI-SIG-002 | `attack`, `attackwith`, `useweapon`, `attackmelee` and `castspell` fire the weapon or spell at that point of the animation. `gotorepeatattk` marks where the repeat animation may start once the weapon's cooldown is over. | PyMS |
| ANI-SIG-003 | `nobrkcodestart` holds new orders until `nobrkcodeend`. | PyMS |
| ANI-SIG-004 | `move n` moves the unit *n* pixels at the end of the frame, for units whose movement is controlled by the script. | PyMS; `flingy.dat` |
| ANI-SIG-005 | `turncwise`, `turnccwise`, `turn1cwise`, `turnrand` and `setfldirect` change the unit's direction (MDL-NUM-006). | PyMS |
| ANI-SIG-006 | `end` removes the image, and the sprite with its last image. | PyMS |

### Drawing commands

`playfram`, `playframtile`, the overlay and sprite commands, `setflipstate`, `playsnd` and the like change no
game state that the simulation needs. They are decoded and skipped. If a sprite they create has game effects
(such as a weapon's flingy), that effect is specified with its mechanic.

## Place in the frame

Animation scripts run in their own phase of each frame ([frame.md](../model/frame.md)). Which runs first,
orders or scripts, is part of the phase order (MDL-FRM-021).

## Validation

- The frames on which workers drop cargo and units fire match the reference traces.
- The wait lengths of measured animations match the simulation.

## Sources

PyMS (`iscript.bin.md`, `CodeCommands.py`, PyDAT Images) ([sources.md](../sources.md)) and our
measurements.

# Why a game engine simulator

## What a replay contains

A StarCraft replay (`.rep`) is not a recording of the game. It holds the game's setup (the map, the
players, their races and colours) and the list of **commands** each player gave, with the frame of each:
the units selected, a unit to train, a building to place, a right click on the map, a hotkey group recalled.

When StarCraft plays a replay, it does not read what happened: it **plays the game again**. It starts from
the map, applies each command at its frame and lets its own rules decide the rest, exactly as in the
original game. Because the engine is deterministic, the same commands on the same map always give the same
game.

So a replay says what the players **asked for**, and never what the game **did** with it:

| The replay records | The replay does not record |
| --- | --- |
| "Train Probe" clicked at frame 360 | Whether the Nexus had the minerals, so whether the Probe was trained or the click was turned down |
| A Gateway placed at a position at frame 1950 | When the Probe reached the site and the Gateway really started |
| Workers sent to the minerals | How much each worker gathered, and when |
| A unit ordered to attack | Whether it hit, and when units died |
| A cancel command | Which of the player's orders it cancelled |

A player who clicks "Train Probe" five times in two seconds leaves five commands in the replay; the game
may have accepted one, three or all five, depending on the minerals and the queue at each moment. The
replay itself cannot tell.

## What Build Order Studio needs

Build Order Studio is a precision tool. A build order is a sequence of timings: *Pylon at 8 supply, 0:18;
Gateway at 10, 0:52*. Players study them to the second, compare their games against professional ones, and
contribute corrections to a shared database. A timing that is a few seconds off teaches the wrong build.

The viewer needs, for every step of every player:

- the moment production **really started**, not the click;
- which clicks the game **accepted** and which it turned down;
- the **resources** and **supply** of the player at that moment;
- when each order **finished**, and what was cancelled or lost.

All of these are results of the game's rules applied to the commands. They cannot be read from the replay;
they have to be **computed**, and computing them exactly means doing what StarCraft does: playing the game
again.

## Why an estimate is not enough

Today the replay crate computes these values with a model of the game: production queues, larvae, supply
and an economy estimated from the number of workers. It is close in the early game, and every value it
produces is marked as estimated. [current-model.md](current-model.md) lists, from the code, what it
approximates and what it infers.

An estimate has two limits that no amount of tuning removes:

1. **It drifts.** Gathering depends on things a rate per worker cannot see: the distance from each
   mineral field to the town hall, workers waiting their turn at a field, the timing of each gathering
   animation. A rate averages all of that away, and small errors add up: an order accepted a few frames
   too early or too late moves every step after it.
2. **It cannot verify itself.** Even where the estimate is right, nothing proves it. A precision tool needs
   a reference to check its own numbers against.

## The answer: simulate the game with its own data

The simulator plays the replay's commands through a model of the game's rules, frame by frame, using the
game's **own data**: the costs, times, speeds and flags of `units.dat` and the other tables, the animation
scripts of `iscript.bin` that time each action, and the terrain of the map's tileset. With the same data and
the same rules, it reaches the same state as the game, and every value the viewer shows becomes exact.

It also turns the current model into something that can be checked: every estimate and every inference can
be compared with the simulated result on the whole test corpus.

## How the data is made reliable

Precision depends on the data as much as on the rules. Every fact used by the simulator goes through the
same process:

1. **From the source.** Numbers are read from the game's files in the user's installation, not typed in.
   Where Build Order Studio needs a value without an installation, it uses a table **generated** from those
   files by a script, which records the game version it came from.
2. **Documented formats.** Files are decoded following public documentation of their formats
   ([sources.md](sources.md)), and every reader is tested against real files.
3. **Cross-checked.** Values are compared with independent public references, such as BWAPI's type tables.
   A disagreement is investigated, never averaged.
4. **Written down.** Each rule of the game is a numbered requirement with its source
   ([requirements.md](requirements.md)). Nothing is implemented that is not specified.
5. **Proven.** Each requirement has a test. The simulation is checked against the replays of the test
   corpus ([validation.md](validation.md)), and the first frame where it differs from the reference is the
   one to fix.

When the game is not installed, Build Order Studio keeps working with the estimator, and says that its
times are estimates.

# The frame

The game advances in discrete steps called **frames**. Every time in the simulation is a frame number:
a command's frame, a unit's build time, an animation's wait. Seconds are only a way to show frames to
people.

Sources: BWAPI's `Game.h` documentation (`setLocalSpeed`), screp's header reader and its speed enum, and
our replay reader ([sources.md](../sources.md)).

## Frames and time

| Identifier | Requirement |
| --- | --- |
| MDL-FRM-001 | The simulation counts time in whole frames, starting at frame 0. No mechanic uses a fraction of a frame. |
| MDL-FRM-002 | The replay header gives the length of the game in frames: a `u32` at offset `0x01`. |
| MDL-FRM-003 | The replay header gives the game speed: a `u8` at offset `0x3A`. The values are 0 Slowest, 1 Slower, 2 Slow, 3 Normal, 4 Fast, 5 Faster, 6 Fastest. |
| MDL-FRM-004 | The speed changes only how long a frame lasts in real time, never what happens in a frame. The simulation's result is the same at every speed. |
| MDL-FRM-005 | To show a frame as a time, Build Order Studio uses the real duration of a frame at the game's speed (table below). |

| Speed | Milliseconds per frame |
| --- | --- |
| Fastest | 42 |
| Faster | 48 |
| Fast | 56 |
| Normal | 67 |
| Slow | 83 |
| Slower | 111 |
| Slowest | 167 |

At Fastest, one second is about 23.81 frames (1000 / 42).

## Commands and latency

| Identifier | Requirement |
| --- | --- |
| MDL-FRM-010 | A command in a replay carries the frame on which the game executed it, not the frame on which the player clicked ([commands.md](commands.md)). The simulation applies it on that frame. |
| MDL-FRM-011 | The delay between a click and its execution depends on the game's latency setting. The simulation does not need it, since the replay already records the execution frame. Build Order Studio may show it. The number of frames per latency setting is *to be checked*. |

## Phases of a frame

| Identifier | Requirement |
| --- | --- |
| MDL-FRM-020 | Within a frame, the simulation runs fixed phases in a fixed order, the same on every frame. It applies the frame's commands, then updates the game: orders, animation scripts, movement, production, resources and the rest. |
| MDL-FRM-021 | The exact order of the phases, and the order in which units are updated within a phase, decide the result to the frame. They are determined by measurement against reference traces ([validation.md](../validation.md)) and recorded here, phase by phase, as each mechanic is specified. Until they are recorded, they are *to be checked*. |

## Validation

- The game length computed by the simulation equals the header's frame count.
- The phase order is confirmed when the reference traces of the corpus match frame by frame.

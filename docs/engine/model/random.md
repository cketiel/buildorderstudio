# Randomness

Some of the game's behaviour is random: `waitrand` and `randcondjmp` in animation scripts
([iscript.md](../formats/iscript.md)), some damage and some unit choices. The game is deterministic all the
same: every player's computer, and the replay, produce the same game, so the random numbers follow a fixed
rule from a starting state.

## Requirements

| Identifier | Requirement |
| --- | --- |
| MDL-RND-001 | The simulation has a single pseudo-random generator, deterministic from its starting state. |
| MDL-RND-002 | Every consumer of random numbers draws from it in the same order as the game. This order is part of the phase order ([frame.md](frame.md)). |
| MDL-RND-003 | The generator is a linear congruential generator: `state = state × 22695477 + 1` (32-bit, wrapping), and each draw returns `(state >> 16) & 0x7FFF`, a value from 0 to 32767. Source: neobrood (`src/random.rs`, MIT or Apache-2.0), which states that it matches the game's generator. Checked against reference traces: in 19 games, the state after the map is loaded is reached from the seed (MDL-RND-005) by this formula alone, after 280 to 1 382 draws; and changing one bit of the seed makes the replayed commands lose track of their units (MDL-RND-006). |
| MDL-RND-005 | The generator's state is set when the map is loaded, before the starting units are made. Its value is the 32-bit number at offset `0x08` of the replay header, the field screp decodes as the start time (seconds since the Unix epoch). The game's start time is therefore also its seed. Each starting unit of the map that is invalid draws one number as it is skipped. Source: reference traces. |
| MDL-RND-004 | The numbers are drawn in the order the game runs its consumers (MDL-RND-007) inside the phase order ([frame.md](frame.md)). A simulator that skips a consumer, even a sound, shifts every later number; until all of them are modelled, results that depend on a random number are marked uncertain. |
| MDL-RND-006 | A simulation that does not reproduce the generator exactly drifts from the real game: in 13 games where a bit of the seed was changed, selections naming units that no longer exist rose from 0 to 10 per game to 29 to 9 402. Source: reference traces. |
| MDL-RND-007 | The game draws a number in these places, one draw each unless stated: every unit made (also while the map loads, and one per invalid starting unit); the heading of a new unit that can face any of 32 directions; the repulse field of a ground unit; `waitrand`, `randcondjmp`, `turnrand`, `playsndrand` and `playsndbtwn` in iscript (so a random sound changes the sequence); each weapon cooldown, which is the weapon's cooldown + (draw & 3) − 1, that is −1 to +2 frames; the miss chance of a bullet and the side of a bouncing one; the target of air splash and of random acquisition; the guard order timer (0–15 frames) of an idle unit; the timer (30–93 frames) and the spot of a worker constructing a building; the wander of a larva; path delays (0–2 frames) and steps around an obstacle; creep spread and recession; damage overlays; Stim Packs' sound; spells' cooldown; Recall's sound; interceptor targets; hallucination placement; critters; the remove timer of interceptors when their carrier dies. This list is not measured: *to be checked* against reference traces. |

## Effect on the economy and production

The first mechanics to implement depend on randomness only through animation scripts. Whether gathering
uses `waitrand` or `randcondjmp` is read from the real `iscript.bin` and recorded in
`mechanics/economy.md`. If it does, exact income needs MDL-RND-003; if it does not, the economy can be exact
first.

## Validation

- Random outcomes (wait lengths, choices) in reference traces match the generator over whole games.

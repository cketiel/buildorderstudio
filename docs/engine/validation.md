# Validation

How the simulator is shown to reproduce the game. A requirement is only satisfied when a test proves it.

## Levels of evidence

| Level | Checks | Example |
| --- | --- | --- |
| Unit test | One rule in isolation, with a hand-made state | A worker returning cargo adds it to its player's minerals |
| Format test | A reader against a real game file | `units.dat` has 228 entries and the Probe's build time matches the game |
| Replay consistency | The simulation agrees with what the replay itself proves | Every building the replay shows the player using exists, finished, by that frame |
| Reference trace | The simulated state, frame by frame, against a reference trace of the same replay | Minerals of each player at every frame |

## Traces

A trace records the state of a game at each frame, in plain text, one line per item that changed:

```text
frame  player  item       value
1024   1       minerals   62
1024   1       supply     9/9
1031   1       unit       Probe#12 order=Gather target=Mineral#3
```

- The simulator writes traces with a development option; the application never does.
- A comparison reports the **first frame** where two traces differ and the items that differ. Everything
  after the first difference is a consequence of it, so the first one is the one to fix.

## Replay consistency

A replay proves facts that the simulation must agree with, without any reference:

- an order the game accepted (a building that is later used, a unit that is later selected and given
  orders) must be accepted by the simulation, at a frame where the player could pay for it;
- a structure placed must be on buildable ground, and on creep or in pylon power where the race needs it;
- a research or upgrade used later must have finished before.

A disagreement points to a rule the simulation gets wrong.

## The test corpus

The replays of [CORPUS.md](../CORPUS.md), downloaded locally, cover every replay version and the three
races. Each mechanic adds the replays that exercise it to its own *Validation* section.

## When a requirement is satisfied

1. The requirement is in its document, with its source.
2. The code that implements it cites its identifier.
3. A test names it and passes.
4. The traces of the corpus show no new first difference in the area it belongs to.

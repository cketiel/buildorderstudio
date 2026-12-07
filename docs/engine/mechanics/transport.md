# Transport

## Purpose

Loading units into transports and bunkers, and unloading them.

## Data

| File | Field | Use (PyMS hints) |
| --- | --- | --- |
| `units.dat` | `space_provided` | Loading space a transport has |
| `units.dat` | `space_required` | Loading space a unit takes |

## Requirements

| Identifier | Requirement | Source |
| --- | --- | --- |
| TRN-LOD-001 | A unit can be loaded only if its `space_required` fits in the transport's free space. | PyMS hints |
| TRN-LOD-002 | Loading happens when the unit reaches the transport. Its timing is *to be checked*. | Measurement |
| TRN-UNL-001 | Unload all (`0x28`) and unload (`0x29`, `0x62`) take units out. The time between two units unloaded, and where they appear, are *to be checked*. | Commands; measurement |
| TRN-UNL-002 | Units inside a transport that dies are lost, and their supply is freed. *To be checked*. | Measurement |

## Validation

- Load and unload frames in reference traces match the simulation.

## Sources

PyMS ([sources.md](../sources.md)), screp, and our measurements.

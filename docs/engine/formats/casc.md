# CASC storage

StarCraft: Remastered keeps its data files in CASC storage, under the installation's `Data` folder. The
simulator reads the same files from it as from the classic MPQ archives ([mpq.md](mpq.md)).

| Identifier | Requirement |
| --- | --- |
| FMT-CASC-001 | The reader finds a file of the game by its path, as listed in [game-files.md](../game-files.md), and returns its bytes. |
| FMT-CASC-002 | The reader works on the installation in place, read-only, and caches what it extracts per game version ([infrastructure.md](../infrastructure.md)). |
| FMT-CASC-003 | The bytes it returns equal those of the same file extracted by an independent tool. |

The binary layout of CASC (build info, indexes, encoding and root files, data archives, BLTE encoding) is
specified here from public documentation before the reader is written. Until then this page states only
what the reader must deliver.

## Validation

- Every file the simulator needs is read from a Remastered installation.
- Their bytes match an independent extraction.

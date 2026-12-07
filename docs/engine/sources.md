# Sources

Where the facts of the engine specification come from. Each document cites the sources it uses; this page
describes them and what each is trusted for.

## The game's own files

The data files of the user's installation are the final word on every number they hold: costs, times,
speeds, ranges, flags, animation timings, terrain. Generated tables record the game version they were
produced from.

## Public documentation

| Source | License | Trusted for |
| --- | --- | --- |
| [PyMS documentation](https://github.com/poiuyqwert/PyMS/tree/master/Help) (`Help/Files`, `Help/Programs`) | MIT | Formats of DAT, TBL, iscript, tilesets and MPQ; entry counts; the meaning of each setting; archive paths (`PyMS/Data/Listfile.txt`) |
| [StormLib](https://github.com/ladislav-zezula/StormLib) source code (`StormLib.h`, `SBaseCommon.cpp`) | MIT | MPQ header, hash and block tables, hashing, encryption, file flags and compression methods |
| [CascLib](https://github.com/ladislav-zezula/CascLib) source code (`CascStructs.h`, `CascFiles.cpp`, `CascIndexFiles.cpp`, `CascReadFile.cpp`, `CascRootFile_Text.cpp`) | MIT | CASC storage of StarCraft: Remastered: build info, configuration, index files, ENCODING, StarCraft's ROOT, BLTE |
| [neobrood](https://github.com/tec27/neobrood) (`src/random.rs`) | MIT or Apache-2.0 | The game's pseudo-random generator |
| [BWAPI](https://github.com/bwapi/bwapi) type tables (`UnitType`, `WeaponType`, `TechType`, `UpgradeType`) and `Game.h` documentation | LGPL-3.0, used as a reference for facts only | Unit, weapon, technology and upgrade values, cross-checked against the game's files; milliseconds per frame at each speed |
| [screp](https://github.com/icza/screp) | Apache-2.0, used as a reference for facts only | Replay format, header fields (frame count, speed) and command payloads |

Facts are taken from these sources and written in our own words; no code is copied.

## Our own measurements

Observations made for this project on the game and on the test corpus. Each records how it was measured
and on which replays, so it can be repeated.

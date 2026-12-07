# CASC storage

StarCraft: Remastered, the current version of the game and the main target of the simulator, keeps its
data files in CASC storage inside the installation folder. This page specifies how the reader finds a file
by its path and returns its bytes. Classic installations use MPQ archives instead ([mpq.md](mpq.md)).

Source: the CascLib source code by Ladislav Zezula, MIT licence (`CascStructs.h`, `CascFiles.cpp`,
`CascIndexFiles.cpp`, `CascReadFile.cpp`, `CascRootFile_Text.cpp`), listed in [sources.md](../sources.md).
Facts the sources read so far do not settle are marked *to be checked*. The reader's tests on a real
installation settle each one before the reader relies on it.

## Overview

Finding a file takes six steps. Each step's output is the next step's key.

1. `.build.info` names the active build and its **build key**.
2. The build configuration, found by that key, gives the content key (CKey) of the **ROOT** and **ENCODING**
   files.
3. **ROOT** turns a file path into the file's CKey.
4. **ENCODING** turns a CKey into an encoded key (EKey).
5. The **index files** turn the first 9 bytes of an EKey into a data file number, an offset and a size.
6. The bytes there are **BLTE**-encoded, and decoding them gives the file.

## Files of the storage

| Identifier | Requirement |
| --- | --- |
| FMT-CASC-001 | `.build.info`, at the root of the installation, is a table of text lines with columns separated by `\|`. The header line names each column as `Name!TYPE:size`, for example `Build Key!HEX:16`. The reader takes the build key from the line of the active product. Which line is active, when the file has more than one, is *to be checked*. |
| FMT-CASC-002 | Configuration files are stored at `Data\config\<k[0..2]>\<k[2..4]>\<k>`, where `<k>` is the key in lower-case hex. |
| FMT-CASC-003 | The build configuration is a text file of `name = value` lines. `root` gives the ROOT CKey. `encoding` gives the ENCODING CKey (and its EKey, as a second value). Whether the first `encoding` value is the CKey is *to be checked*. |
| FMT-CASC-004 | The index files are `Data\data\XXYYYYYYYY.idx`: `XX` is the bucket (00 to 0F, 16 buckets) and `YYYYYYYY` the version, both in hex. For each bucket the reader uses the highest version. |
| FMT-CASC-005 | The data files are `Data\data\data.NNN`, where `NNN` is the decimal archive number in three digits. |

## Index files

| Identifier | Requirement |
| --- | --- |
| FMT-CASC-010 | An index file of the current format starts with a guarded block: a `u32` block size and a `u32` hash, followed by the header (revision 7). |
| FMT-CASC-011 | The header holds, in order: `u16` revision, `u8` bucket, `u8` flags, `u8` size bytes, `u8` offset bytes, `u8` key bytes, `u8` segment bits, and `u64` maximum data file size. |
| FMT-CASC-012 | The entries follow in another guarded block. Each entry is the first 9 bytes of an EKey, then a 5-byte big-endian storage offset, then a 4-byte encoded size. The offset is big-endian. The size is **little-endian**, measured on 1.23.10.13515 (CascLib's structure comment says big-endian). The size covers the 30-byte header, the BLTE header and every frame. |
| FMT-CASC-013 | Of the storage offset, the lowest *segment bits* bits are the offset within the data file and the rest is the archive number. |
| FMT-CASC-014 | The padding between the header and the entries, and the exact field widths, are taken from the header. They are never assumed. |

## ENCODING

| Identifier | Requirement |
| --- | --- |
| FMT-CASC-020 | ENCODING starts with the magic `EN`, then: version (`u8`), CKey length, EKey length, CKey page size in KB (`u16` big-endian), EKey page size in KB (`u16` big-endian), CKey page count (`u32` big-endian), EKey page count (`u32` big-endian), one byte that must be 0, and the size of the ESpec string block (`u32` big-endian). |
| FMT-CASC-021 | The ESpec string block follows. After it come the CKey page table (first key and MD5 of each page, 32 bytes per page) and then the CKey pages. |
| FMT-CASC-022 | A CKey page entry is `u16` EKey count, a 4-byte big-endian content size, the CKey (16 bytes) and the EKeys (16 bytes each). The reader uses the first EKey. Whether the EKey count is little-endian or big-endian is *to be checked*. |
| FMT-CASC-023 | ENCODING is itself found through the indexes, by the EKey that the build configuration gives. |

## ROOT of StarCraft

| Identifier | Requirement |
| --- | --- |
| FMT-CASC-030 | StarCraft's ROOT is a text file. Each line is `path\|CKey`, with the CKey in 32 hex characters, and a line can have a third column. Example paths: `locales/enUS/Assets/...`, `HD2/portraits/...`. |
| FMT-CASC-031 | The path under which the game's data files are listed (for example `arr/units.dat` or `SD/arr/units.dat`) is *to be checked* on a real installation and recorded in [game-files.md](../game-files.md). |

## Data files and BLTE

| Identifier | Requirement |
| --- | --- |
| FMT-CASC-040 | At the storage offset, a data file holds a 30-byte header: the EKey (16 bytes, byte-reversed), the encoded size (`u32` little-endian), two flag bytes, a Jenkins hash (4 bytes) and a checksum (4 bytes). The BLTE data follows it. |
| FMT-CASC-041 | BLTE data starts with `BLTE`, then a `u32` big-endian header size. When that size is 0, the rest is a single frame. Otherwise a byte `0x0F` and a 3-byte big-endian frame count follow, then one entry per frame: encoded size and content size (`u32` big-endian each) and an MD5 of 16 bytes. |
| FMT-CASC-042 | Each frame starts with a mode byte: `N` stored as is, `Z` zlib, `E` encrypted, `F` nested frames. The reader supports `N` and `Z` and rejects the others. Every file the simulator reads is checked to use only these two. |
| FMT-CASC-043 | The file is the concatenation of its decoded frames. Its length equals the content size given by ENCODING. |

## Access and cache

| Identifier | Requirement |
| --- | --- |
| FMT-CASC-050 | The reader opens the installation read-only and never writes to it. |
| FMT-CASC-051 | The files it extracts are cached per game version ([infrastructure.md](../infrastructure.md)). The version is the build key. |
| FMT-CASC-052 | When the game is running, the reader still reads the storage, or reports clearly why it cannot. This is checked on a running installation. |

## Validation

- Every file the simulator needs is read from a current Remastered installation.
- Each file's MD5 equals its CKey (the CKey is the MD5 of the content).
- The bytes match the same files extracted by an independent tool.

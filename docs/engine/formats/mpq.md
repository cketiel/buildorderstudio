# MPQ archives

Classic StarCraft (up to 1.16.1) keeps its data files in MPQ archives (`StarDat.mpq`, `BrooDat.mpq`,
`patch_rt.mpq`), and every map file (`.scm`, `.scx`) is an MPQ. The simulator reads MPQ for maps and for
classic installations. StarCraft: Remastered, the main target, uses CASC ([casc.md](casc.md)); its map
files are still MPQ archives.

Sources: the PyMS documentation (load order) and the StormLib source code by Ladislav Zezula, MIT licence
([sources.md](../sources.md)). Facts the sources read so far do not state are marked *to be checked*; each
is settled by the reader's tests on real archives before it is relied on.

## Load order

| Identifier | Requirement |
| --- | --- |
| FMT-MPQ-001 | A file is looked up in `patch_rt.mpq`, then `BrooDat.mpq`, then `StarDat.mpq`; the first archive that holds it wins. |

## Header

| Identifier | Requirement |
| --- | --- |
| FMT-MPQ-010 | The header starts with the signature `0x1A51504D` (`MPQ\x1A`). A user-data block with signature `0x1B51504D` can precede it and gives the header's offset. Where the reader searches for the header is *to be checked*. |
| FMT-MPQ-011 | Format version 0 has a 32-byte header. Later versions (headers of 0x2C, 0x44 and 0xD0 bytes) extend it; StarCraft's archives are expected to be version 0, which the tests check. |

| Offset | Type | Field |
| --- | --- | --- |
| 0x00 | `u32` | signature |
| 0x04 | `u32` | header size |
| 0x08 | `u32` | archive size |
| 0x0C | `u16` | format version |
| 0x0E | `u16` | sector size shift: sectors are `512 × 2^shift` bytes |
| 0x10 | `u32` | hash table offset, from the start of the archive |
| 0x14 | `u32` | block table offset |
| 0x18 | `u32` | hash table entries (a power of two) |
| 0x1C | `u32` | block table entries |

## Hash table

| Identifier | Requirement |
| --- | --- |
| FMT-MPQ-020 | An entry is 16 bytes: `u32` name hash A, `u32` name hash B, `u16` locale, `u8` platform, `u8` flags, `u32` block index. |
| FMT-MPQ-021 | Block index `0xFFFFFFFF` is a free entry and ends a search; `0xFFFFFFFE` is a deleted entry and does not. |
| FMT-MPQ-022 | A lookup starts at `hash(name, 0x000) & (entries − 1)` and moves forward one entry at a time, wrapping, until it finds an entry whose hashes A (`0x100`) and B (`0x200`) both match, or a free entry, or comes back to the start. |
| FMT-MPQ-023 | The table is encrypted with the key `0xC3AF3770`, the hash of `(hash table)` with type `0x300`. |

## Block table

| Identifier | Requirement |
| --- | --- |
| FMT-MPQ-030 | An entry is 16 bytes: `u32` file offset (from the start of the archive), `u32` stored size, `u32` file size, `u32` flags. |
| FMT-MPQ-031 | The table is encrypted with the key `0xEC83B3A3`, the hash of `(block table)` with type `0x300`. |

| Flag | Meaning |
| --- | --- |
| `0x00000100` | Imploded (PKWARE) |
| `0x00000200` | Compressed (a compression byte per sector) |
| `0x00010000` | Encrypted |
| `0x00020000` | Key adjusted by the file's position and size |
| `0x01000000` | Single unit: not split in sectors |
| `0x04000000` | Sector checksums follow |
| `0x80000000` | File exists |

## Hashing and encryption

| Identifier | Requirement |
| --- | --- |
| FMT-MPQ-040 | The crypt table has 0x500 `u32` values. With `seed = 0x00100001`, for each `i` in 0..0xFF and each of 5 slots `i, i+0x100, …`: `seed = (seed × 125 + 3) mod 0x2AAAAB`, high = `(seed & 0xFFFF) << 16`; again, low = `seed & 0xFFFF`; the slot is `high | low`. |
| FMT-MPQ-041 | `hash(name, type)`: `s1 = 0x7FED7FED`, `s2 = 0xEEEEEEEE`; for each byte `c` of the name in upper case, with `/` read as `\`: `s1 = table[type + c] ^ (s1 + s2)`, `s2 = c + s1 + s2 + (s2 << 5) + 3`. The result is `s1`. |
| FMT-MPQ-042 | Decrypting `u32` values with key `k1`: `k2 = 0xEEEEEEEE`; for each value: `k2 += table[0x400 + (k1 & 0xFF)]`, `v = value ^ (k1 + k2)`, `k1 = ((!k1 << 21) + 0x11111111) \| (k1 >> 11)`, `k2 = v + k2 + (k2 << 5) + 3`. |
| FMT-MPQ-043 | A file's key is `hash(file name without its path, 0x300)`; with flag `0x00020000` it becomes `(key + file offset) ^ file size`. |

## Sectors and compression

| Identifier | Requirement |
| --- | --- |
| FMT-MPQ-050 | A compressed file starts with a table of sector offsets, relative to the file's start. Its exact layout and its encryption key are *to be checked*. |
| FMT-MPQ-051 | A compressed sector starts with a byte that lists the methods applied: `0x01` Huffman, `0x02` zlib, `0x08` PKWARE, `0x10` bzip2, `0x20` sparse, `0x40` ADPCM mono, `0x80` ADPCM stereo, `0x12` LZMA (a value, not flags). The order of decompression and the rule for a sector stored uncompressed are *to be checked*. |
| FMT-MPQ-052 | The data files need only zlib and PKWARE; the reader rejects other methods until a file needs them. This is checked on every file the simulator reads. |

## Special files

`(listfile)` lists the archive's file names; `(attributes)` and `(signature)` hold metadata. File names can
also be taken from PyMS's `Listfile.txt`.

## Validation

- Every file the simulator needs is found and decompressed from the archives of a classic installation.
- `staredit\scenario.chk` is read from map files of the corpus.

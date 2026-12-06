# TBL files

String tables. The simulation does not need them; Build Order Studio reads `rez\stat_txt.tbl` for unit
names and the hotkeys of command buttons ([HOTKEYS.md](../../HOTKEYS.md)).

Source: the PyMS documentation and file format definition ([sources.md](../sources.md)).

## Layout

| Identifier | Requirement |
| --- | --- |
| FMT-TBL-001 | A TBL file starts with a `u16` (little-endian): the number of strings, *n*. |
| FMT-TBL-002 | It follows with *n* `u16` values: the offset of each string from the start of the file. |
| FMT-TBL-003 | A string runs from its offset to the next larger offset of the table, or to the end of the file for the last one. Several entries can share one offset. |
| FMT-TBL-004 | Within a string, the byte 0 ends a substring. Some entries hold several substrings: a unit's entry in `stat_txt.tbl` holds its name, a subunit name and a list heading. |
| FMT-TBL-005 | Text is decoded as UTF-8, as PyMS does; the encoding of each edition's files is checked by the reader's tests. |

## Special characters

| Byte | Meaning |
| --- | --- |
| 0 | End of substring |
| 9 | Tab |
| 10 | New line |
| 18 | Right align |
| 19 | Centre align |
| 1–8, 11–17, 20–31 (except the above) | Colour codes: they change the colour of the text that follows. Some of them hide the rest of the string or stop later colour codes. |

## Command button strings

| Identifier | Requirement |
| --- | --- |
| FMT-TBL-010 | A command button string starts with two characters: the button's hotkey, then a byte that says which costs the tooltip shows: 0 none, 1 minerals, gas and supply, 2 upgrade research, 3 spell, 4 technology research, 5 minerals and gas. |
| FMT-TBL-011 | Unit names are the first 228 entries of `stat_txt.tbl`, one per `units.dat` entry, in order. |

## Validation

- The number of strings and the first entries of `rez\stat_txt.tbl` read from a real installation.
- Every hotkey in [HOTKEYS.md](../../HOTKEYS.md) matches the first character of its button string.

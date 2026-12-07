# Commands

A replay records each player's commands: what the player clicked and typed, and on which frame the game
executed it. This page specifies how the command stream is decoded and what each command carries. What a
command does to the world (which units receive which order) is specified in the `CMD` requirements of
the mechanics and in `mechanics/orders.md`.

Sources: our replay reader (`crates/replay/src/commands.rs`, `container.rs`), checked on the replay corpus.
The payload layouts follow screp ([sources.md](../sources.md)).

## The stream

| Identifier | Requirement |
| --- | --- |
| CMD-STR-001 | The command stream is the second section of a replay, after the 633-byte game header. It is preceded by a section that gives its size. |
| CMD-STR-002 | The stream is a sequence of blocks. Each block is a `u32` frame, a `u8` length, and that many bytes of commands. Every command of a block was executed on that frame. |
| CMD-STR-003 | A command is a `u8` player, a `u8` opcode and a payload whose length depends on the opcode (table below). |
| CMD-STR-004 | The player byte is the player slot that issued the command. |
| CMD-STR-005 | When an opcode is unknown, or a command runs past the end of its block, the rest of the block is skipped and counted. The simulation reports a replay with skipped blocks as not exactly reproducible. |
| CMD-STR-006 | Commands are applied in stream order. Within a frame, the order of commands in the stream is the order in which the game applied them. This is *to be checked* against reference traces. |

## Unit references

| Identifier | Requirement |
| --- | --- |
| CMD-REF-001 | A command names a unit by a **unit tag** built from the unit's index in the unit table (MDL-WLD-020) and its slot's generation, the number of units that slot has held. With a 1,700-unit table the tag is index + 1 in bits 0–10 and the generation modulo 32 in bits 11–15, in 2-byte and 4-byte tags alike. With a larger table (an `LMTS` extension, [ARCHITECTURE.md](../../ARCHITECTURE.md)) the 4-byte tag is index + 1 in bits 0–12 and the generation from bit 13 up. | Reference traces: 43 659 of 43 785 selected tags of melee games name a unit alive at that frame |
| CMD-REF-002 | The tag `0xFFFF` means no unit. |
| CMD-REF-003 | From version 1.21, the selection, right-click, targeted-order and unload commands have their own opcodes (`0x60` to `0x65`), whose unit tags take 4 bytes (CMD-REF-001). |

## Commands that change the game

Positions are `u16` x and y in pixels. *Unit type* is a `units.dat` entry (`u16`), *order* an `orders.dat`
entry (`u8`), *tech* a `techdata.dat` entry (`u8`), *upgrade* an `upgrades.dat` entry (`u8`). *Queued* is a
`u8`: non-zero when the player held Shift.

| Opcode | Name | Payload |
| --- | --- | --- |
| `0x09` | Select | `u8` count *n*, *n* unit tags |
| `0x0A` | Select add | as Select |
| `0x0B` | Select remove | as Select |
| `0x0C` | Build | order, position, unit type. With the order Building Land (`0x47`) it is a landing, not a construction. |
| `0x13` | Hotkey | `u8` action (0 assign, 1 select, 2 add), `u8` group |
| `0x14` | Right click | position, unit tag, unit type, queued |
| `0x15` | Targeted order | position, unit tag, unit type, order, queued |
| `0x18` | Cancel build | none |
| `0x19` | Cancel morph | none |
| `0x1A` | Stop | queued |
| `0x1B` | Carrier stop | none |
| `0x1C` | Reaver stop | none |
| `0x1E` | Return cargo | queued |
| `0x1F` | Train | unit type |
| `0x20` | Cancel train | unit tag |
| `0x21` | Cloak | queued |
| `0x22` | Decloak | queued |
| `0x23` | Unit morph | unit type |
| `0x25` | Unsiege | queued |
| `0x26` | Siege | queued |
| `0x27` | Train fighter (Interceptor or Scarab) | none |
| `0x28` | Unload all | queued |
| `0x29` | Unload | unit tag |
| `0x2A` | Merge Archon | none |
| `0x2B` | Hold position | queued |
| `0x2C` | Burrow | queued |
| `0x2D` | Unburrow | queued |
| `0x2E` | Cancel nuke | none |
| `0x2F` | Lift off | position |
| `0x30` | Tech | tech |
| `0x31` | Cancel tech | none |
| `0x32` | Upgrade | upgrade |
| `0x33` | Cancel upgrade | none |
| `0x34` | Cancel add-on | none |
| `0x35` | Building morph | unit type |
| `0x36` | Stim | none |
| `0x57` | Leave game | `u8` reason |
| `0x5A` | Merge Dark Archon | none |
| `0x60` | Right click (1.21) | position, unit tag, 2 bytes, unit type, queued |
| `0x61` | Targeted order (1.21) | position, unit tag, 2 bytes, unit type, order, queued |
| `0x62` | Unload (1.21) | unit tag, 2 bytes |
| `0x63`–`0x65` | Select, add, remove (1.21) | `u8` count *n*, *n* × (unit tag, 2 bytes) |

## Commands that do not change the world

These are decoded only to skip them: keep alive (`0x05`), save and load game (`0x06`, `0x07`, a `u32`
length and its data), restart (`0x08`), shared vision (`0x0D`), alliance (`0x0E`), game speed (`0x0F`),
pause and resume (`0x10`, `0x11`), cheat (`0x12`), order nothing (`0x1D`), sync (`0x37`), voice (`0x38` to
`0x3B`), lobby commands (`0x3C` to `0x48`), briefing start (`0x54`), latency (`0x55`), replay speed
(`0x56`), minimap ping (`0x58`), make game public (`0x5B`) and chat (`0x5C`). The payload length of every
opcode is in `payload_len` of `commands.rs`.

Some of them still matter: vision and alliance change what players see and whom they attack, and leave
game removes a player. Each is specified with its mechanic.

## Selections

| Identifier | Requirement |
| --- | --- |
| CMD-SEL-001 | Each player has a current selection. Select replaces it, select add adds to it, select remove takes units out of it. |
| CMD-SEL-002 | A command that acts on units (train, right click, stop and the others) acts on the issuing player's current selection. |
| CMD-SEL-003 | Each player has hotkey groups, numbered by the group byte. Assign stores the current selection in a group, select makes a group the current selection, and add adds a group to the current selection. |
| CMD-SEL-004 | The number of groups, the maximum number of units in a selection, and what happens to units that died or cannot be selected together, are *to be checked* and specified in `mechanics/orders.md`. |

## Validation

- Every replay of the corpus decodes with no skipped block.
- The units the commands refer to exist in the simulation at the command's frame.

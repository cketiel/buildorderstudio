# `iscript.bin`

`scripts\iscript.bin` holds the animation scripts. Every image of `images.dat` names a script, and the script
drives what the image does frame by frame: which graphic frame it shows, when it waits, when a weapon
fires, when a worker's gathering animation ends, when an order may continue. The timing of attacks,
gathering and many orders comes from these scripts, so the simulator runs them exactly.

The file is read from the user's installation and never distributed ([infrastructure.md](../infrastructure.md)).

Source: the PyMS documentation and file format definition ([sources.md](../sources.md)). The opcode
descriptions below summarise PyMS's; the behaviour each command has in the simulation is specified in
`mechanics/animation.md` (area `ANI`).

## Layout

| Identifier | Requirement |
| --- | --- |
| FMT-ISC-001 | The file starts with a `u32` (little-endian): the offset of the **script table**. Every offset in the file is from its start. |
| FMT-ISC-002 | The script table is a list of pairs of `u16`: a script id and the offset of its header. The pair whose id is `0xFFFF` ends the table. |
| FMT-ISC-003 | A header starts with the 4 bytes `SCPE`, then a `u16` type, then 2 unused bytes, then one `u16` offset per animation of the type (table below). |
| FMT-ISC-004 | An animation offset of 0 means the script lacks that animation. The first animation, `Init`, is always present. |
| FMT-ISC-005 | An animation offset points into the **code**: a sequence of commands, each a `u8` opcode followed by its parameters, little-endian. Blocks of code can be shared by several scripts and animations. |
| FMT-ISC-006 | The file is at most 65 535 bytes, since every offset inside it is a `u16`. |
| FMT-ISC-008 | Remastered also ships `scripts\iscriptx.bin`, whose script table starts at offset 0 with no leading offset. Some of its scripts (378, 392) do not decode with the opcodes below. `iscript.bin` decodes completely (398 scripts). Which file the game uses is *to be checked*. Measured on 1.23.10.13515. |
| FMT-ISC-007 | A header with a type missing from the table below, a missing `SCPE` mark or an offset outside the file makes the file invalid. |

## Header types

| Type | Animations |
| --- | --- |
| 0, 1 | 2 |
| 2 | 4 |
| 12, 13 | 14 |
| 14, 15 | 16 |
| 20, 21 | 22 |
| 23 | 24 |
| 24 | 26 |
| 26, 27, 28, 29 | 28 |

A script with *n* animations has the first *n* of this list, in this order: `Init`, `Death`, `GndAttkInit`,
`AirAttkInit`, `Unused1`, `GndAttkRpt`, `AirAttkRpt`, `CastSpell`, `GndAttkToIdle`, `AirAttkToIdle`,
`Unused2`, `Walking`, `WalkingToIdle`, `SpecialState1`, `SpecialState2`, `AlmostBuilt`, `Built`, `Landing`,
`LiftOff`, `IsWorking`, `WorkingToIdle`, `WarpIn`, `Unused3`, `StarEditInit`, `Disable`, `Burrow`,
`UnBurrow`, `Enable`.

## Commands

| Identifier | Requirement |
| --- | --- |
| FMT-ISC-010 | The reader decodes the 69 opcodes below, with the parameters listed, in that order. An unknown opcode makes the file invalid. |
| FMT-ISC-011 | `goto`, `end` and `return` end a block: the next byte is not part of the same flow. |
| FMT-ISC-012 | In `playsndrand` and `attackmelee`, the first parameter is a count *n*, followed by *n* sound ids. |

Parameter types: `u8`, `u16` unsigned; `s8` signed; *offset* is a code offset; *image*, *sprite*, *flingy*,
*sound*, *weapon* are entry indexes of `images.dat`, `sprites.dat`, `flingy.dat`, `sfxdata.dat` and
`weapons.dat`. *p1*, *p2*, *p3* name the parameters in order.

| Opcode | Name | Parameters | Description (from PyMS) |
| --- | --- | --- | --- |
| 0 | `playfram` | u16 | Display *p1*, adjusted for direction. |
| 1 | `playframtile` | u16 | Display *p1* dependant on tileset. |
| 2 | `sethorpos` | s8 | Set the horizontal offset of the current image overlay to *p1*. |
| 3 | `setvertpos` | s8 | Set the vertical position of an image overlay to *p1*. |
| 4 | `setpos` | s8, s8 | Set the horizontal and vertical position of the current image overlay to *p1* and *p2* respectively. |
| 5 | `wait` | u8 | Pauses script execution for a *p1* number of ticks. |
| 6 | `waitrand` | u8, u8 | Pauses script execution for a random number of ticks between *p1* and *p2*. |
| 7 | `goto` | u16 offset | Unconditionally jumps to code block *p1*. |
| 8 | `imgol` | u16 image, s8, s8 | Display *p1* as an active image overlay at an animation level higher than the current image overlay at offset position (*p2*,*p3*). |
| 9 | `imgul` | u16 image, s8, s8 | Display *p1* as an active image overlay at an animation level lower than the current image overlay at offset position (*p2*,*p3*). |
| 10 | `imgolorig` | u16 image | Display *p1* as an active image overlay at an animation level higher than the current image overlay at the relative origin offset position. |
| 11 | `switchul` | u16 image | Only for powerups, this is hypothesised to replace the image overlay that was first created by the current image overlay with *p1*. |
| 12 | `__0c` | — | Unknown. |
| 13 | `imgoluselo` | u16 image, s8, s8 | Displays an active image overlay at an animation level higher than the current image overlay, using a LO* file to determine the offset position. |
| 14 | `imguluselo` | u16 image, s8, s8 | Displays an active image overlay at an animation level lower than the current image overlay, using a LO* file to determine the offset position. |
| 15 | `sprol` | u16 sprite, s8, s8 | Spawns *p1* one animation level above the current image overlay at offset position (*p2*,*p3*). |
| 16 | `highsprol` | u16 sprite, s8, s8 | Spawns *p1* at the highest animation level at offset position (*p2*,*p3*). |
| 17 | `lowsprul` | u16 sprite, s8, s8 | spawns *p1* at the lowest animation level at offset position (*p2*,*p3*). |
| 18 | `uflunstable` | u16 flingy | Create *p1* with restrictions; supposedly crashes in most cases. |
| 19 | `spruluselo` | u16 sprite, s8, s8 | Spawns *p1* one animation level below the current image overlay at offset position (*p2*,*p3*). The new sprite inherits the direction of the current sprite. Requires LO* file for unknown reason. |
| 20 | `sprul` | u16 sprite, s8, s8 | Spawns *p1* one animation level below the current image overlay at offset position (*p2*,*p3*). The new sprite inherits the direction of the current sprite. |
| 21 | `sproluselo` | u16 sprite, u8 | Spawns *p1* one animation level above the current image overlay, using a specified LO* file for the offset position information. The new sprite inherits the direction of the current sprite. |
| 22 | `end` | — | Destroys the current active image overlay, also removing the current sprite if the image overlay is the last in one in the current sprite. |
| 23 | `setflipstate` | u8 | Sets the flip state of the current image overlay to *p1*). |
| 24 | `playsnd` | u16 sound | Plays *p1*. |
| 25 | `playsndrand` | u8 count, count × u16 sound | Plays a random sound from a list containing *p1* number of *p2*'s. |
| 26 | `playsndbtwn` | u16 sound, u16 sound | Plays a random sound between *p1* and *p2* inclusively. |
| 27 | `domissiledmg` | — | Causes the damage of a weapon flingy to be applied according to its weapons.dat entry. |
| 28 | `attackmelee` | u8 count, count × u16 sound | Applies damage to target without creating a flingy and plays a random sound from a list containing *p1* number of *p2*'s.. |
| 29 | `followmaingraphic` | — | Causes the current image overlay to display the same frame as the parent image overlay. |
| 30 | `randcondjmp` | u8, u16 offset | Randomly jump to *p2* with a chance of *p1* out of 255. |
| 31 | `turnccwise` | u8 | Turns the flingy counterclockwise by *p1* direction units. |
| 32 | `turncwise` | u8 | Turns the flingy clockwise by *p1* direction units. |
| 33 | `turn1cwise` | — | Turns the flingy clockwise by one direction unit. |
| 34 | `turnrand` | u8 | Turns the flingy by *p1* direction units in a random direction, with a heavy bias towards turning clockwise. |
| 35 | `setspawnframe` | u8 | in specific situations, performs a natural rotation to the direction *p1*. |
| 36 | `sigorder` | u8 | Allows the current unit's order to proceed if it has paused for an animation to be completed. |
| 37 | `attackwith` | u8 | Attack with either the ground or air weapon depending on *p1*. |
| 38 | `attack` | — | Attack with either the ground or air weapon depending on target. |
| 39 | `castspell` | — | Identifies when a spell should be cast in a spellcasting animation. The spell is determined by the unit's current order. |
| 40 | `useweapon` | u8 weapon | Makes the unit use *p1* on its target. |
| 41 | `move` | u8 | Sets the unit to move forward *p1* pixels at the end of the current tick. |
| 42 | `gotorepeatattk` | — | Signals to StarCraft that after this point, when the unit's cooldown time is over, the repeat attack animation can be called. |
| 43 | `engframe` | u8 | Plays *p1*, often used in engine glow animations. |
| 44 | `engset` | u8 | Plays the frame set *p1*, often used in engine glow animations. |
| 45 | `__2d` | — | Hypothesised to hide the current image overlay until the next animation. |
| 46 | `nobrkcodestart` | — | Holds the processing of player orders until a nobrkcodeend is encountered. |
| 47 | `nobrkcodeend` | — | Allows the processing of player orders after a nobrkcodestart instruction. |
| 48 | `ignorerest` | — | Conceptually, this causes the script to stop until the next animation is called. |
| 49 | `attkshiftproj` | u8 | Creates the weapon flingy at a distance of *p1* in front of the unit. |
| 50 | `tmprmgraphicstart` | — | Sets the current image overlay state to hidden. |
| 51 | `tmprmgraphicend` | — | Sets the current image overlay state to visible. |
| 52 | `setfldirect` | u8 | Sets the current direction of the flingy to *p1*. |
| 53 | `call` | u16 offset | Calls the code block *p1*. |
| 54 | `return` | — | Returns from call. |
| 55 | `setflspeed` | u16 | Sets the flingy.dat speed of the current flingy to *p1*. |
| 56 | `creategasoverlays` | u8 | Creates gas image overlay *p1* at offsets specified by LO* files. |
| 57 | `pwrupcondjmp` | u16 offset | Jumps to code block *p1* if the current unit is a powerup and it is currently picked up. |
| 58 | `trgtrangecondjmp` | u16, u16 offset | Jumps to code block *p2* depending on the distance to the targe compared to *p1*. |
| 59 | `trgtarccondjmp` | u16, u16, u16 offset | Jumps to code block *p3* depending on the current angle of the target being between *p1* and *p2*. |
| 60 | `curdirectcondjmp` | u16, u16, u16 offset | Only for units. Jump to code block *p3* if the current sprite is facing a particular direction between *p1* and *p2*. |
| 61 | `imgulnextid` | s8, s8 | Displays an active image overlay at the shadow animation level at a offset position (*p1*,*p2*). The image overlay that will be displayed is the one that is after the current image overlay in images.dat. |
| 62 | `__3e` | — | Unknown. |
| 63 | `liftoffcondjmp` | u16 offset | Jumps to code block *p1* when the current unit is a building that is lifted off. |
| 64 | `warpoverlay` | u16 | Hypothesised to display *p1* from the current image overlay clipped to the outline of the parent image overlay. |
| 65 | `orderdone` | u8 | Most likely used with orders that continually repeat, like the Medic's healing and the Valkyrie's afterburners (which no longer exist), to clear the sigorder flag to stop the order. |
| 66 | `grdsprol` | u16 sprite, s8, s8 | Spawns *p1* one animation level above the current image overlay at offset position (*p2*,*p3*), but only if the current sprite is over ground-passable terrain. |
| 67 | `__43` | — | Unknown. |
| 68 | `dogrddamage` | — | Applies damage like domissiledmg when on ground-unit-passable terrain. |

## Commands that matter first

The economy and production mechanics depend above all on: `wait` and `waitrand` (time), `sigorder` and
`orderdone` (when an order may continue), `nobrkcodestart` and `nobrkcodeend` (when new orders are held),
`goto`, `call`, `return` and the conditional jumps (flow), and `move` and the turn commands (movement within
an animation). Their exact behaviour is specified in `mechanics/animation.md`.

## Validation

- The `iscript.bin` of a real installation decodes completely: every script, every reachable block, no
  unknown opcode.
- Every script id named in `images.dat` exists in the table.
- Decoding, encoding and decoding again gives the same scripts.

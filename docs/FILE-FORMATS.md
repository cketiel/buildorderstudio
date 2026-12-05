# File formats and workspace

> **Status:** `.bo` version 1 is implemented: BuildBase saves a player's build order from a replay
> (**File → Save as…**), opens `.bo` files in a tab, edits them and creates them from scratch. Studies
> (`.bos`) and variations are still a design that later versions will follow.

BuildBase works with three kinds of files:

| Extension | What it is | BuildBase |
| --- | --- | --- |
| `.rep` | A StarCraft replay | Reads it, never changes it |
| `.bo` | One build order: one player's sequence of orders, with notes | Creates, edits and saves it |
| `.bos` | A study: a repertoire of build orders organised in folders | Creates, edits and saves it |

## How the window is organised

The window follows Visual Studio (the IDE, not Visual Studio Code), with a few ideas from VS Code:

| Area | Visual Studio | BuildBase |
| --- | --- | --- |
| Activity bar, far left | VS Code's activity bar | Explorer and Study buttons; clicking the active one hides the side bar |
| Side bar, resizable | Solution Explorer, with its **Folder view** and **Solution view** | **Explorer**: folders and files on disk. **Study**: the open study's tree |
| Details below the tree | Properties window | The selected file: map, matchup, length, date, players, and **Open in viewer** |
| Document tabs | Editor tabs | One tab per open replay or build order; `Ctrl+Tab` switches, middle click closes |
| Start page | Start window | Recent files and the first actions: open a replay, browse the replays folder, new build order, studies |
| Status bar | Status bar | Hints, notices and timings |

The splitter between the side bar and the viewer can be dragged, and `Ctrl+B` hides or shows the side
bar: wide to look for files, narrow or hidden to read a build order. Its width, its visibility and the
chosen panel are remembered between sessions.

### Opening a replay

A replay is never opened just because it was selected. Selecting it shows its details; it opens in the
viewer when the user asks for that:

- double click or `Enter` on the file in the explorer;
- the **Open in viewer** button in the details (and the button next to it opens it in a new window);
- `Ctrl+O`, whose dialog says **Open in viewer** on its button;
- dropping files on the window, or the command line (each file in its own tab).

The explorer starts in StarCraft's replays folder, `Documents\StarCraft\Maps\Replays`. The path comes
from Windows (`SHGetKnownFolderPath` with `FOLDERID_Documents`), so it is right whatever the user
name, and also when Documents lives in OneDrive or on another drive. **File → Change the replays
folder…** picks another one, which is remembered. The tree is read again with `F5` and whenever the
window comes back to the front, so a game just played shows up at once.

## Why a study works like a Visual Studio solution

Two designs were weighed:

1. **One file holding everything**, like a `.docx` or a `.zip`. Easy to send, but a build order could not
   belong to two studies or be shared on its own, every change would rewrite the whole file, and
   version control would see one opaque blob.
2. **A manifest that refers to separate files**, like a `.sln` that lists `.csproj` files. Every build
   order is a file of its own, usable alone and in several studies, and changes stay small. Its weak
   point is that references break when files move.

BuildBase takes the second design and removes its weak point with four rules:

- **The study keeps its build orders next to it.** `PvZ repertoire.bos` lives beside a folder of the same
  name, `PvZ repertoire\`, and refers to the files in it by relative paths. Moving, copying or zipping the
  two together keeps the study working.
- **Adding a build order copies it into that folder** by default. Referring to a file somewhere else is
  an explicit choice, shown with a link icon.
- **Folders inside a study are real folders** inside that one (`PvZ repertoire\PvZ\`), so saving a
  build order into a study is saving it into a folder, and the study can be browsed in Windows Explorer.
  Studies made before this keep working: their copies are moved into their folders the next time the
  study is saved.
- **One file for sharing**: *Export study* packs the `.bos` and its folder into a single `.bosz` (a zip
  file), and *Import* unpacks it. A reference that cannot be found shows greyed out, with *Locate…*.

The user's library defaults to `Documents\BuildBase\` (`Build orders\` and `Studies\`), shown as a second
root of the explorer once it exists.

## `.bo`: a build order

UTF-8 text, one fact per line, readable and easy to compare between versions:

```text
BuildBase build-order 1
origin = replay
title = 2 Gate Zealot
race = Protoss
matchup = PvZ
player = sSs)Krasnov
map = Apolo
replay = Krasnov - Apolo - 1.rep
length = 16320
tags = early, aggressive
notes = Pressure before the natural finishes.
color = blue
opponent = Zerg X
opponent-race = Zerg
opponent-color = red

[steps]
# time  frame  supply  item  | note
0:50    1197   8/9     Pylon
1:22    1954   9/17    Gateway
1:47    2566   11/17   Gateway
2:03    2941   12/17   Zealot  | First Zealot to the natural
2:04    2950   13/17   Zealot [supply blocked]
5:23    7786   25/33   Nexus [lost 14520]

[opponent-steps]
0:11    260    4/9     Drone
```

- The first line names the format and its version, so later versions can read older files.
- `origin` says where the build order comes from: `replay` (saved from a replay and untouched: the
  game's own orders), `edited` (saved from a replay and changed since, so it no longer holds the game's
  original values) or `scratch` (written by hand). BuildBase turns `replay` into `edited` on the first
  change. A file without the key is `replay` if it names a replay, `scratch` otherwise.
- Header keys: `title`, `race`, `matchup`, `player` (whose orders they are), `map`, `replay` (the file
  the build order comes from), `length` (that game's length in frames), `tags` and `notes`. Values are
  one line each; a line break is written `\n` and a backslash `\\`. Empty keys are left out.
- `color` is the player's colour, by the game's slot colour names (`red`, `blue`, `teal`, `purple`,
  `orange`, `brown`, `white`, `yellow`, `green`, `pale-yellow`, `tan`, `azure`).
- **Two players**: a build order can also hold the other player of the game. `opponent`,
  `opponent-race` and `opponent-color` describe them, and `[opponent-steps]` holds their steps, written
  like `[steps]`. Files without them hold one player, as before; older versions keep the section as an
  unknown one.
- Each step is `time frame supply/cap item`, optionally followed by `| note` (a `|` inside a note is
  written `\|`). `frame` is the exact moment; `time` is there for people reading the file and is
  recomputed on save. A single zergling's half supply is written `.5`. A `*` after the supply
  (`12/17*`) means the user typed it: it is kept, and the steps after it count from it.
- What happened to an order in the game follows its item in brackets: `[cancelled <frame>]`,
  `[lost <frame>]` (a building placed again on the same spot later, so it was gone by that frame),
  `[rejected]`, `[supply blocked]` or `[impossible]`. Steps without brackets went through.
- Items use the game's English names; a 3-level upgrade carries its level after the name
  (`Protoss Ground Weapons 2`). Completion times are not stored: they come from the game's
  production times. Saving from a replay keeps every order, with what happened to it, so the file shows
  the same as the replay.
- **Variations** (the ChessBase-like tree of the roadmap) will be blocks such as
  `[variation "vs 9 pool" from 4]`, whose steps replace the main line from step 4 on, and which can nest.
- Unknown keys and sections are kept when the file is saved again, so a newer version's additions are
  not lost by an older one.

## `.bos`: a study

```text
BuildBase study 1
title = PvZ repertoire
notes = What to play against each Zerg opening.

[folder "Openings"]
build-order = PvZ repertoire/2 Gate Zealot.bo
build-order = PvZ repertoire/Forge FE.bo

[folder "Openings/Against 9 pool"]
build-order = PvZ repertoire/1 Gate Core vs 9 pool.bo

[folder "Games"]
replay = ../Replays/Krasnov - Apolo - 1.rep
```

- `[folder "a/b"]` declares a folder (also a folder on disk inside the study's own one); the order of the lines is the order shown in the tree.
- Paths are relative to the `.bos` file. A study can also refer to replays, the professional games each
  line comes from.

## Order of work

1. ✅ Save a player's build order from a replay as `.bo` (**File → Save as…**), and open `.bo` files in
   a tab.
2. ✅ Edit a build order (steps, notes) and create one from scratch.
3. ✅ Studies: create, open, add build orders, virtual folders; the Study panel shows the tree.
4. ✅ Export and import `.bosz`; missing references show greyed out (*Locate…* is still to come).
5. Variations.

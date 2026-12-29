<div align="center">

<img src="assets/app-icon-preview.png" width="96" alt="Build Order Studio icon">

# Build Order Studio

**A fast, lightweight build order tool for StarCraft: Brood War and StarCraft: Remastered.**

[![CI](https://github.com/cketiel/buildorderstudio/actions/workflows/ci.yml/badge.svg)](https://github.com/cketiel/buildorderstudio/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platform: Windows 10/11](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6)
![Rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-orange)

**English** · [Español](README.es.md)

<img src="docs/images/screenshot-en.png" width="820" alt="Build Order Studio showing a PvP replay in the shared timeline view">

</div>

## Contents

- [About](#about)
- [Manual](docs/MANUAL.md)
- [Features](#features)
- [Getting started](#getting-started)
- [Usage](#usage)
- [The `.bo` format](#the-bo-format)
- [How it works](#how-it-works)
- [Building from source](#building-from-source)
- [Development tools](#development-tools)
- [Project structure](#project-structure)
- [Testing](#testing)
- [Roadmap](#roadmap)
- [Contributing](#contributing)
- [Acknowledgements](#acknowledgements)
- [License](#license)

## About

**Build Order Studio is a tool built for StarCraft: Brood War and StarCraft: Remastered build orders.**
It brings everything a player needs to study them into one application: open, create, edit, save and
print them.

It opens four kinds of file:

- **Replays (`.rep`)**: the recordings of games. Build Order Studio reads each player's build order from
  a replay and draws it on a timeline, so you can see exactly what was built and when.
- **Build orders (`.bo`)**: the application's own format. A `.bo` is written from scratch or taken from
  a replay, and edited step by step, with variations to answer what the opponent does. It is plain text, and
  [its structure is explained below](#the-bo-format).
- **Maps (`.scx`, `.scm`)**: StarCraft's map files. Build Order Studio draws the map with its start positions and,
  when it is one of the 125 it knows, tells the distances between them and how long each unit takes.
- **Studies (`.bos`)**: repertoires of build orders organised by race and matchup, like a chess player's
  opening repertoire. A whole study is shared as a single `.bosz` file.

The **official database**,
[Build Order Base](https://github.com/cketiel/buildorderbase), puts the known build orders within reach,
with their aliases, their counters and a help page on how to play them.

Use it to learn a new build order, compare your game with a pro's, prepare a repertoire for each
matchup and take a printed sheet of the steps to your game.

Two more areas complete it: the **Maps space**, with 125 known maps, their distances and how long each unit takes
to cross them, and the **Players space**, with the rankings of the professionals and their latest games, ready to open.

It is a native Windows application written in Rust: a single executable, no installer. The
[manual](docs/MANUAL.md) explains every part of the application step by step.

## Features

- **Every replay version**: classic up to 1.16 (PKWARE DCL), Remastered 1.18–1.20 (zlib) and 1.21 or
  later (`seRS`).
- **Shared timeline**, vertical or horizontal, with one player on each side of the axis. It starts at
  0:00 with no empty space before the first order, marks every minute with a dashed line, and shows
  each order's exact moment on the axis as game time and frame, such as `0:50 (1197)`.
- **Separate columns**, one per player (also for games with more than two players).
- **An organised, clear workspace**, with every task in a fixed place: a file explorer that opens on StarCraft's replays
  folder (wherever Windows keeps your Documents, OneDrive included), the details of the selected replay
  with an **Open in viewer** button, a resizable side bar that can be hidden, one tab per open replay
  and a start page with the recent files.
- **Compact cards**, all as wide as the replay's longest text needs, in their player's colour, with a
  small shape for the kind of item (ring = worker, dot = unit, square = building, outlined square =
  technology, chevron = upgrade) and **a number on the icon** that tells which one it is: the second
  Gateway, the third Zealot. The starting units count, so the first Nexus ordered is number 2.
- **Durations** on demand, in the colour of the kind of item: a dashed line while it is being made and a
  diamond where it is done. A cancelled or lost order shows its full planned time, an ✕ where it stopped
  and the rest in grey.
- **The map of the game**: the other half of each tab. Every building on the tile where it was placed, the scouts
  on their way and a time bar to play it, drawn with the graphics of the StarCraft installed on your PC (a
  simplified map without it). Units wait at their rally points and everything carries its step number. **Distances**
  tells how far every main and natural is from any start position, and how long any unit takes, walking or flying.
  Map files (`.scx`, `.scm`) open too. Timeline and map share the moment and the selection, and fit side by side.
- **The Maps space**: a gallery of the 125 known maps, or a table that sorts by any column, with a search by name or
  author and filters by players, ladder and terrain. Each map opens large, beside its measured distances and its
  information: author, description, start positions and ladder seasons. Its file is not needed, and ladder maps are
  downloaded from the game's server without StarCraft open.
- **The Players space**: the Korean professionals and the players of the Bombastic Starleague, with their country's flag,
  ratings, all their nicks and their latest games on ShieldBattery and Battle.net: 1v1 at first, or 2v2, 3v3 and 4v4. A click opens the replay of a game, ready to read its build
  order, or saves its `.rep`. Battle.net games need StarCraft open; everything else does not.
- **The game's own data**: every useful setting of `units.dat`, `upgrades.dat` and `techdata.dat`
  (costs, times, supply, hit points, shields, armour, sizes, flags such as power, creep or two units per
  egg, upgrade levels, energy) is read from the installation into the program's tables, and the rules
  and the replay reader use them.
- **Smart replay reading**: a command is checked against what is finished at that moment; one that
  needs something proves it was made, which corrects the economy estimate, a cancel meant for something
  else or a shorter walk to the site. Step numbers beside each card follow the filters.
- **Production queues**: a step is placed when production really starts. A building's queue holds 5
  orders, paid on entering; supply is checked only for the one in production. Minerals and gas are
  estimated from the workers. Beside a step, "#7 queued 0:24" says when the next unit entered the
  queue, and a Protoss or Terran building shows its click (the worker walks 0.8 s, by convention).
  View → Show queues and clicks. Times are estimates until our own game engine simulator is in place.
- **Scouting**: a step of its own for the worker sent to scout, read from the replay's selections and
  right clicks. No card: the worker in a dashed ring and "Scout · 1:20 (1916)" in a dashed pill, in a
  place of its own so it covers no card, joined to its moment on the axis by a dashed line. On paper
  the time takes the supply's place between dashed rules. In the editor it is the last cell of the
  Units palette, and is moved, edited and deleted like any step. View → Show scouting. A second scout
  is marked when the first did not find the enemy; the worker sent to the natural is not a scout.
- Queue marks name the unit ("#9 Zealot queued 2:10"), for Nexus and Gateways alike, and a building's
  click gives its frame ("click 1:18 (1882)").
- **Lost buildings**: a building placed again on the same spot shows the first one was destroyed; it
  stays, dimmed, with when it was gone by.
- **Filters** for workers (hidden by default), units, buildings, research, cancelled orders and failed
  attempts (orders the game turned down, shown as ghost cards, with `×N` for identical attempts in a
  row), plus a time limit. When the toolbar is short of room it groups its controls into drop-down buttons, so they
  are all always there.
- **Order details** on hover: time and frame, duration, estimated completion, supply, cost and source
  command.
- **Build order files (`.bo`)**: **Save as build order…**, at the top right of a replay, keeps one
  player's build order, or both players', as a small text file you can read, compare and share. The
  Save dialog opens in the middle of the window and saves to a folder of the PC, a folder of the open
  study or your database. `.bo` files open in their own tab like replays.
  They are saved by default in your library, `Documents\Build Order Studio\Build orders`, which the explorer
  shows below the replays folder. [The `.bo` format](#the-bo-format) is explained below.
- **A build order editor**: next to an open `.bo`, a panel with three tabs. **Steps**, open by default, holds the players, the selected step as a card (its
  icon large, in the player's colour, beside its time, supply and note) and a palette with the race's
  units, buildings and research; clicking an item adds it after the selected step. **Properties** holds
  the title, matchup, tags and notes, the database's keys (type, difficulty and era are chosen from a
  list) and the credits: author and contributors. **Help** previews the help page. The supply is worked out from the steps and can be typed by hand; a supply that looks wrong is
  pointed out, never blocked. Drag a card to move its step to another moment. Moving a step later pushes
  back what depends on it by as much; every step is checked against the game's rules (requirements
  finished, warp-in included; a building of its kind finished and free; a larva) with the exact frame
  that would fix it, and the panel says whether the whole build order follows them. Nothing is ever
  refused. A frames ⇄ seconds calculator sits at the end of the tab. Undo and Redo, and a dot on the tab until
  it is saved. **Save** sits in the header, next to the title. **File → New** (`Ctrl+N`) starts a build
  order from scratch with one or two players (name, race and colour; the names can stay generic, such as
  "Protoss X"), and **+ Opponent** adds the second player to a one-player build order. The editor edits
  one player at a time, in their colour. Its palette shows what can be ordered at that moment: in colour
  when it can, with an hourglass when what it needs is under way but not finished, and with a padlock
  when a requirement is missing, with the reason and how to make it possible.
- **Faithful, edited or written step by step**: a replay is never edited (its tab explains why and offers to save
  it as `.bo`). A `.bo` saved from a replay is faithful to it, keeps every order with what happened to
  it, and says it was edited from its first change; one written by hand says so too.
- **Print**: a black-and-white page that puts the supply first, the target most players can keep,
  with each item's icon, its hotkey (`Pylon (BP)`) and the pro's time as a reference, in as many columns as it needs (up to three), filling the A4 or Letter page.
  It prints what the viewer shows and opens in the browser to print or save as PDF. You choose whose
  build order (one player, the opponent or both), how far (up to a time or the first steps) and, from
  the main line, whether to add its variations; inside a variation, only that variation is printed. The hotkeys come from the game's own string table ([docs/HOTKEYS.md](docs/HOTKEYS.md)).
- **How far to show**: up to any time (`m:ss`) or the first steps of each player, one or the other so
  they never contradict each other. Each player's chip shows how many steps are on screen.
- **Studies**: a repertoire of build orders for your race, with a folder per matchup (real folders on
  disk). Create one, add build orders (an existing one, a new one, or one from a replay), open them from the Study panel, and share the whole
  study as one `.bosz` file that anyone can open in Build Order Studio.
- **Build order databases**: the Database panel lists the official database
  ([buildorderbase](https://github.com/cketiel/buildorderbase)) and your own, grouped by race and
  matchup, with search by name, alias or matchup and the counters of each build order. The official
  one is downloaded and updated only when you ask (its checksum is verified); your additions are marked
  as not official. Proposing build orders to the official database is paused for now.
- **Menus** for files, editing, studies, databases, view, language and help; a command that cannot
  apply is greyed out.
- **The game's look**: unit and building cards show the game's HD sprite in the player's colour,
  research is drawn in the console's yellow with its level on the badge, and each player can take any
  of the game's 16 colours (the colour dot in the Steps tab). Races are shown by their worker's icon.
- **Remembers** the language, the replays folder, the side bar and the recent files between sessions.
- **A single executable**, with the sprites, the maps and their distances included: no installer, no runtime and no DLLs of its own.
- **Fast**: a replay on screen in under 100 ms, parsed in about half a millisecond, and smooth
  scrolling on every replay tested. See [docs/METRICS.md](docs/METRICS.md).
- **Multilingual**: English and Spanish, with more languages on the way.

## Getting started

Download the latest `buildorderstudio-…-windows-x64.zip` from the
[Releases](https://github.com/cketiel/buildorderstudio/releases) page, unzip it and run `buildorderstudio.exe`, or
[build it from source](#building-from-source).

> [!NOTE]
> The executable is not signed yet, so Windows SmartScreen may warn the first time: choose
> **More info → Run anyway**. Each release lists its SHA-256 checksum.

Requirements to run it: Windows 10 or 11, 64-bit. Nothing else needs to be installed.

## Usage

Build Order Studio opens on a start page, with the explorer on the left showing StarCraft's replays folder.
Selecting a replay shows its details (map, matchup, length, date and players); double click it, press
`Enter` or use **Open in viewer** to open it in a tab. **File → Change the replays folder…** shows
another folder.

To keep a player's build order, use **File → Save as…** (`Ctrl+Shift+S`) and choose the player: it is
saved as a `.bo` file, which opens like a replay, from the explorer, `Ctrl+O` or the command line.

A `.bo` opens with the editor on the right (`F4` hides or shows it). Click a card to select its step,
change its time (`m:ss`) or write a note, add steps from the palette, and press `Ctrl+S` to save.
`Ctrl+N` starts an empty build order: choose the race and add its steps one by one.

You can also press `Ctrl+O` to open a replay or a map (`.scx`, `.scm`) from anywhere, drag files onto the window, use
**Open with…** from File Explorer, or pass them on the command line:

```powershell
buildorderstudio.exe "C:\Replays\game.rep"
```

### Keyboard and mouse

| Action | Shortcut |
| --- | --- |
| Switch between the shared and separate views | `V` |
| Vertical or horizontal timeline | `O` |
| Show or hide workers, units, buildings, research | `W`, `U`, `B`, `R` |
| Show cancelled orders, failed attempts | `C`, `F` |
| Show durations | `D` |
| Time limit (4, 6, 8, 10 or 15 minutes) | `T` |
| Show or hide a player | `1`–`8` |
| Keep only that filter or player | `Ctrl` + click |
| Zoom | `Ctrl` + wheel, `+`, `-`, `0` |
| Scroll | Wheel, arrows, `Page Up`, `Page Down`, `Home`, `End` |
| Open a replay, build order or map, close its tab | `Ctrl+O`, `Ctrl+W` |
| Save a player's build order as `.bo` | `Ctrl+Shift+S` |
| New build order, save it | `Ctrl+N`, `Ctrl+S` |
| Undo, redo | `Ctrl+Z`, `Ctrl+Y` |
| Delete the selected step, clear the selection | `Del`, `Esc` |
| Show or hide the build order editor | `F4` |
| Next or previous tab | `Ctrl+Tab`, `Ctrl+Shift+Tab` |
| Show or hide the explorer | `Ctrl+B` |
| Move in the explorer, open the file | Arrows, `Enter` (or double click) |
| Refresh the explorer | `F5` |
| Open the menus | `F10`, `Alt` + the menu's letter |
| List of shortcuts | `F1` |

### Language

The interface follows the Windows display language when it is available and falls back to English.
The **Language** menu changes it at any time. To choose one at startup:

```powershell
buildorderstudio.exe --lang es "C:\Replays\game.rep"
```

| Code | Language |
| --- | --- |
| `en` | English (default) |
| `es` | Español |

## The `.bo` format

A `.bo` file holds a build order as plain text (UTF-8). It can be read and edited with any text editor, compared between
versions and shared in a message. This one shows its main parts:

```text
BuildOrderStudio build-order 2
origin = edited
title = 2 Gate Zealot
race = Protoss
matchup = PvZ
player = Protoss X
map = Fighting Spirit
tags = early, aggressive
notes = Pressure before the natural finishes.

[steps]
# time  frame  supply  item  | note
0:50    1197   8/9     Pylon @at(main)
1:20    1916   9/17    Scouting
1:22    1954   9/17    Gateway @at(main)
1:47    2566   11/17   Gateway @at(main)
2:03    2941   12/17   Zealot @done(Gateway)  | First Zealot to the natural
2:13    3190   14/17   Zealot [cancelled 3300]

[variation 1 "vs 9 Pool" from 4]
trigger = 1:30 | Spawning Pool seen at 9 supply
1:47    2566   11/17   Forge @at(natural)
```

| Part | What it holds |
| --- | --- |
| First line | The name of the format and its version |
| Header | One `key = value` per line. `origin` says whether the build order is faithful to a replay (`replay`), was changed afterwards (`edited`) or was written by hand (`scratch`) |
| `[steps]` | The steps, one per line: time, frame, supply used and available, item and, after a `\|`, an optional note |
| `[opponent-steps]` | The steps of the other player, when the file holds both |
| `[flights]`, `[opponent-flights]` | The Terran buildings that lifted off and landed |
| `[variation …]` | Another line of play: its number, its name and the step it branches from, with what is seen of the opponent in `trigger` |
| `[help en]` | The explanation of the build order in Markdown, one section per language |

The `frame` is the exact moment of a step; the time beside it is for people and is written again on every save. Other
details can follow the item:

| Mark | Meaning |
| --- | --- |
| `@done(Gateway)`, `@pct(50 Lair)`, `@gas(100)`, `@min(300)` | What the step waits for: something finished or half done, or an amount of gas or minerals |
| `@at(natural)` | Where the building goes, in words that are good on any map |
| `@tile(8,37)`, `@rally(1184,3300)` | The exact tile of a building and the rally point of a unit, saved from a replay |
| `[cancelled 3300]`, `[lost 14520]`, `[supply blocked]`… | What happened to that order in the game |

The format has grown without leaving older files behind. **Version 1** has the steps, both players, the variations and the
help; **version 2** adds the places, tiles and rally points. Build Order Studio reads both and writes the oldest version
that holds everything in the file. It also keeps the keys and sections it does not know, so nothing is lost on saving.

[docs/FILE-FORMATS.md](docs/FILE-FORMATS.md) has the complete reference, together with studies (`.bos`) and proposals (`.bop`).

## How it works

A replay does not store what happened in the game, only the commands each player issued. Build Order Studio
reads those commands and filters out the ones the game would have rejected, using lightweight
heuristics:

- full production queues;
- missing larvae;
- missing supply;
- repeated placements;
- orders cancelled later (kept, but marked);
- buildings placed again on the same spot (the first one was lost);
- orders that break the tech tree (BWAPI's requirements, in `crates/replay/src/tech.rs`).

The game is not simulated, so supply and completion times are **estimates**, exact in the early game.
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) describes the reader pipeline, the rendering and the
design decisions.

## Building from source

### Requirements

| Tool | Version | Purpose |
| --- | --- | --- |
| Windows | 10 or 11, 64-bit | Target platform |
| [Rust](https://rustup.rs) (via `rustup`) | 1.88 or later | Compiler, Cargo, Clippy and rustfmt |
| [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) | 2019 or later | MSVC linker and Windows SDK (workload **Desktop development with C++**) |
| [Git](https://git-scm.com) | Any recent | Cloning the repository |

With [winget](https://learn.microsoft.com/windows/package-manager/winget/), from a terminal:

```powershell
winget install Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install Git.Git
```

### Build and run

```powershell
git clone https://github.com/cketiel/buildorderstudio.git
cd buildorderstudio
cargo build --release
.\target\release\buildorderstudio.exe
```

The release profile is tuned for size and speed (LTO, a single codegen unit, `panic = "abort"`,
stripped symbols). For day-to-day work, `cargo run` builds a debug version with symbols.

### Checks

These are the same checks the CI runs on every push and pull request:

```powershell
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Development tools

This is the toolset used to develop Build Order Studio. None of it is required beyond the build requirements
above, but it makes reading, debugging and profiling the code much easier.

| Purpose | Tool | Notes |
| --- | --- | --- |
| Editor | [Visual Studio Code](https://code.visualstudio.com) with [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer) | The most common Rust setup. The repository recommends its extensions on first open (`.vscode/extensions.json`). |
| Alternative IDE | [RustRover](https://www.jetbrains.com/rust/) | JetBrains' Rust IDE, free for non-commercial use. |
| Reading the code | rust-analyzer, `cargo doc --open` | Go to definition, inferred types, find references. `cargo doc` renders the `///` comments as HTML documentation. |
| Debugging | [CodeLLDB](https://marketplace.visualstudio.com/items?itemName=vadimcn.vscode-lldb) or [C/C++](https://marketplace.visualstudio.com/items?itemName=ms-vscode.cpptools) (`cppvsdbg`) in VS Code; [Visual Studio](https://visualstudio.microsoft.com); [WinDbg](https://learn.microsoft.com/windows-hardware/drivers/debugger/) | With the MSVC toolchain, the Visual Studio debugger is the most comfortable for Win32 code. Debug builds include `.pdb` symbols. |
| Linting and formatting | Clippy, rustfmt | Style is set in `rustfmt.toml` and `.editorconfig`. |
| Graphics debugging | [PIX on Windows](https://devblogs.microsoft.com/pix/), Direct3D debug layer | Frame captures of the Direct2D/Direct3D work. |
| Profiling | [Windows Performance Recorder/Analyzer](https://learn.microsoft.com/windows-hardware/test/wpt/), [Superluminal](https://superluminal.eu) | CPU time per function and per frame. `scripts\bench-render.ps1` measures frame times. |
| Binary size | [`cargo bloat`](https://github.com/RazrFalcon/cargo-bloat) | What takes space in the executable. |
| Windows and messages | Spy++ (ships with Visual Studio), [Process Explorer](https://learn.microsoft.com/sysinternals/downloads/process-explorer) | Inspect the window, its messages and its resources. |
| API reference | [Microsoft Learn](https://learn.microsoft.com/windows/win32/), [docs.rs/windows](https://docs.rs/windows) | The `windows` crate uses the same names as the C API. |
| Replay inspection | [screp](https://github.com/icza/screp) (optional) | Only to regenerate the test reference output. |

## Project structure

```
buildorderstudio/
├─ crates/
│  ├─ replay/            Replay reader and build order extraction (no Windows dependencies)
│  ├─ buildorder/        Build order files, studies, proposals, retiming and corrections
│  ├─ buildorder-store/  Build orders on disk: databases, study folders, replay identification
│  ├─ engine/            Game simulator, in development
│  ├─ maps/              Known maps: recognising them, their cards, ground and measured distances
│  ├─ players/           Known players and their accounts, rankings and recent games
│  ├─ sc-data/           Reader of the game's own files, for the development tools
│  └─ support/           Utilities: zip, SHA-256, JSON, text merge, message templates
├─ app/               Windows application: Win32 + Direct2D + DirectWrite
│  ├─ build.rs        Icon, version information and manifest embedded in the executable
│  └─ src/            app, platform (window, graphics, dialogs, network), ui, document, services, i18n
├─ assets/            Application icon, unit icon atlas, sprites and flags
├─ docs/              Manual, architecture, file formats, maps, engine notes, Rust guide, metrics and screenshots
├─ worker/            Key service for contributors without a GitHub account
├─ scripts/           Asset generation, benchmarks and screenshots (PowerShell and Python)
├─ .github/           Continuous integration, releases and issue templates
└─ tests/             Test corpus, downloaded locally (not versioned)
```

The reader also ships with command-line tools that are handy for debugging:

```powershell
cargo run --release -p replay --example build -- tests\corpus\scr121_1v1_pvz_polypoid.rep --all
cargo run --release -p replay --example header -- tests\corpus\scr121_1v1_pvz_polypoid.rep
```

### Scripts

| Script | What it does |
| --- | --- |
| `scripts\fetch-corpus.ps1` | Downloads the test replays from their original sources |
| `scripts\measure.ps1` | Measures size, startup time, memory and replay parsing |
| `scripts\bench-render.ps1` | Measures frames per second while scrolling through the whole corpus |
| `scripts\capture-window.ps1` | Opens a replay (or the start page) and saves a screenshot of the window |
| `scripts\make-icons.ps1` | Rebuilds the icon atlas and `app/src/ui/icon_map.rs` |
| `scripts/make-flags.py` | Packs the flags of `assets/flags` into the file the executable embeds |
| `scripts/match-icon.py` | Adapts an image to the style of the game icons (needs Pillow; see docs/ICONS.md) |
| `scripts\make-app-icon.ps1` | Draws the application icon |
| `scripts\make-reference.ps1` | Regenerates screp's reference output for the tests |

## Testing

`cargo test --workspace` runs:

- **differential tests** that compare the header and every command with the output of
  [screp](https://github.com/icza/screp) for 31 replays covering every format and many edge cases;
- **invariant tests** on the build order and the timeline layout across the whole corpus;
- **unit tests** for decompression, text decoding, heuristics and translations.

The test replays are not stored in the repository. Download them from their original sources and
generate the reference output before running the tests; without them, the tests that need them are
skipped:

```powershell
scripts\fetch-corpus.ps1      # downloads the replays and checks their SHA-256
scripts\make-reference.ps1    # needs screp on the PATH
cargo test --workspace
```

[docs/CORPUS.md](docs/CORPUS.md) lists what each replay covers and where it comes from.

## Roadmap

- [x] Replay reader for every version, from 1.08 to Remastered 1.21+
- [x] Shared and separate timeline views, filters, zoom and order details
- [x] Horizontal timeline, exact moments on the axis, minute grid and durations
- [x] Menu structure for build orders, studies, printing and language
- [x] English and Spanish interface, with a language menu
- [ ] Korean interface and README
- [x] Workspace: file explorer, details of the selected replay, tabs and start page
- [x] Remember the language, the replays folder and the side bar between sessions
- [ ] Remember the view settings between sessions
- [ ] Translated unit and upgrade names
- [x] Prebuilt releases
- [x] Save and open build orders in Build Order Studio's own `.bo` format
- [x] Edit build orders, and create them from scratch
- [x] Print view
- [ ] Print preview inside the app (today the browser prints)
- [x] Studies: repertoires of build orders organised by race and matchup, shared as `.bosz`
- [x] Build order databases: the official one (downloaded from GitHub) and your own
- [ ] Smart replay search to build a repertoire from a set of replays
- [x] Replay identifier (`--identify`, or Database → Identify replays…)
- [x] Correction suggestions from replays (`--suggest`, or Database → Suggest corrections from replays…)
- [x] Proposals to the official database as GitHub pull requests, signing in from the app
- [x] Proposals with a key for contributors without a GitHub account (key service in `worker/`)
- [ ] Player search across Battle.net, ShieldBattery and Liquipedia
- [x] Variant trees of build orders (variations with what is seen of the opponent, and **Recalculate times**)
- [x] Database keys in the editor panel, checked as they are kept, with id suggestions as you type and the Weak vs worked out from the other build orders
- [x] Help pages opened from the Database menu
- [x] Help tab with preview in the editor panel
- [x] Maps, checkpoints, scouting, professional games and credits in the editor panel
- [x] Travel times of the season's ladder maps: main to main, natural to natural and main to natural, by unit (`--map-times`, see [MAPS.md](docs/MAPS.md))
- [x] Map section in the replay viewer: start positions, scouting order, the replay's scout against the straight trip, where the enemy scout comes from, attack times
- [x] Minimap in the Map section, on any map: start positions and, on the maps whose ways are recorded, the scouts' ways
- [x] A build order on the map you choose: scouting and arrival times, and buildings by place
- [x] The big map: every building on its exact tile, drawn with the installed game's graphics, with a time bar and side by side with the timeline
- [x] Distances from any start position to every main and natural, for any unit, on 125 maps, with the units at their rally points
- [x] Open map files (`.scx`, `.scm`) to see the map and its distances
- [x] Maps space: gallery and table of the known maps, each with its distances and information, and the download of the ladder's
- [x] Players space: rankings, cards with every nick, and the latest games with their replays
- [ ] Map analyzer: work out the ground ways of any map in the application
- [x] Editing the variation tree from the Edit menu: add, move the branch point, promote, delete
- [x] Editing the steps of a variation in its own column
- [x] Changing an id everywhere from the editor panel
- [ ] References to professional games in each variation
- [ ] Strategy guide based on build orders
- [x] Production queues: when each order was queued and when it really started
- [ ] Replay analyzer: which build order was attempted, mistakes with their time, a precision score and an approximate rating
- [ ] Coach mode: analyse a player's recent replays, suggest build orders and the skills to work on
- [ ] Timeline simulation of the variant tree, with minerals, gas, supply and queues
- [x] Game engine foundation: replays played frame by frame, with simulated gathering and exact unit tags
- [ ] Our own game engine simulator in Rust: exact times in replays, replacing today's estimates

The roadmap is a direction, not a promise: items change as the design matures.

Ideas and requests are welcome in the [issues](https://github.com/cketiel/buildorderstudio/issues).

## Contributing

Contributions are welcome: bug reports, replays that are read incorrectly, translations and code. Please
read [CONTRIBUTING.md](CONTRIBUTING.md) first; it explains the workflow, the coding conventions and how
to add a language.

Build orders for the official database, [Build Order Base](https://github.com/cketiel/buildorderbase),
go through its own guide. Without a GitHub account, pack the changed files into a proposal file
(**Database → Export proposal…** or `buildorderstudio --export-proposal`, see [FILE-FORMATS.md](docs/FILE-FORMATS.md)) and send it to the
maintainers. Maintainers import it with `--import-proposal`, change an id everywhere with
`--rename-id` and list missing help with `--missing-help`. `--identify <folder> --db <root>` tells which
build order and line each player of a folder of replays followed (`--csv` for a spreadsheet), and
`--suggest <folder> --db <root> --build <id>` lists corrections to a line backed by those replays.
`--map-times <file.rep>` shows the travel times measured on the map a replay was played on. In the app, the
same times appear in the **Map** section of a replay's panel.

## Acknowledgements

### Original code, with a few well-defined dependencies

Everything specific to StarCraft (reading the replay format, decoding commands, extracting the build
order, the timeline and the whole interface) is written from scratch in this repository. Only three
crates are used, for tasks that have nothing to do with StarCraft:

| Crate | Used for |
| --- | --- |
| [`miniz_oxide`](https://crates.io/crates/miniz_oxide) | zlib decompression (Remastered replays, the icon atlas and the minimap's colours) |
| [`explode`](https://crates.io/crates/explode) | PKWARE DCL decompression (classic replays) |
| [`windows`](https://crates.io/crates/windows) | Microsoft's official bindings to the Windows API (Win32, Direct2D, DirectWrite) |

### References

These projects were consulted as **documentation**. None of their code, libraries or executables is
part of Build Order Studio:

- **[BWAPI](https://github.com/bwapi/bwapi)**: reference for game data such as the costs, build times,
  supply and requirements of units, buildings, techs and upgrades (the tech tree). We transcribed those
  values into our own tables; Build Order Studio does not use BWAPI's DLLs or link to it in any way.
- **[screp](https://github.com/icza/screp)**: reference for the replay file format and the command
  table, which guided our own reader. The screp executable is used only during development, optionally,
  to generate the reference output that our tests compare against. It is not part of the application.

### Test replays

The test replays come from the public repositories of [broodrep](https://github.com/ShieldBattery/broodrep),
[jssuh](https://github.com/ShieldBattery/jssuh), [screp](https://github.com/icza/screp),
[bw-engine](https://github.com/broodwar-live/bw-engine),
[headless-bwsim](https://github.com/Gooseheaded/headless-bwsim) and
[lmnst/starcraft-replays](https://github.com/lmnst/starcraft-replays), plus two from the author.
They are not redistributed: `scripts\fetch-corpus.ps1` downloads them from those repositories, and
[docs/CORPUS.md](docs/CORPUS.md) gives the exact origin of each file.

## License

Build Order Studio is released under the [MIT License](LICENSE).

> [!IMPORTANT]
> StarCraft, Brood War and the icons of their units are trademarks and property of Blizzard
> Entertainment. This project is not affiliated with or endorsed by Blizzard Entertainment.

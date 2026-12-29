# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.0] - 2026-12-29

Build orders move onto the map: every building, unit and scout on the tile where it was, exact distances on 125 maps, and two
new spaces, Maps and Players.

**Note on files:** a build order that keeps places on the map (such as one saved from a replay) is written as version 2 of the
`.bo` format, which versions up to 0.4.0 do not open. Files without places do not change, and 0.5.0 opens both.

### Added

#### The map of a game

- **The big map**: every open replay or build order has two halves in its tab, the timeline and the **Map**. The map shows each
  building on the tile where it was placed, at its size and in its player's colour, from the moment it is started: under
  construction it is translucent, with its progress. It also shows the resources, the start locations and the scouts on their
  way. The wheel zooms and dragging moves it; players, scouting, names and grid can be turned off.
- With StarCraft: Remastered installed, the map is drawn with the game's own ground and buildings, read from the
  installation. Without it, it is a simplified map.
- A **time bar** under the map: play, pause, speed, and a mark for each building. The moment and the selection are shared with
  the timeline, and **Side by side** shows both halves at once.
- Terran buildings that lift off and land are followed, and buildings made from another one or added to it (Lair, Sunken
  Colony, Comsat Station, Machine Shop...) are placed by the one they belong to.
- **Units**: soldiers, casters, transports and Overlords appear at the rally point of the building that made them.
- **Every scout**, the second one too. Once it arrives it leaves the map; clicking its line shows it again at the end of the
  way, with its times and how far it went.
- **Step numbers**, the same as on the cards of the timeline.
- A **Map** section in the panel of a replay, with a **minimap** of any map. On a known one it also tells how the players lie,
  how long a worker takes to see each main, the fastest order to look for the enemy, how the replay's first scout did against
  going straight, how long an enemy scout takes to get into each main, and the attack times of a 1v1.

#### Distances and maps

- **125 known maps**, with their trips and their ground: the ladder's since 2018 and others that are often played. A replay
  finds its map by the terrain. [docs/MAPS.md](docs/MAPS.md) explains how the times were measured and checked.
- **Distances**: choose a start position and its main or natural, and see how far every other main and natural is and how long
  a unit takes, with its speed upgrade or without it. Units that walk and units that fly are told apart by colour and line. The
  time is exact (starting, speeding up and turning) or at top speed only. Times also tell their frames, and places their
  coordinates in pixels.
- **The Maps space**, the fourth of the side bar: the known maps in a gallery, drawn with the installed game's graphics, or in a
  table that sorts by any column, with a search by name or author, filters by players, ladder and terrain, and the maps seen
  recently.
- **A map opened from the Maps space** is shown large beside its distances, whose places are chosen on the map itself (click:
  destination; right click: origin), and its information: the author and the description the map gives, its facts, the
  coordinates of its places and its link. A ladder map is downloaded with a button, without StarCraft, and any map can be left
  in a tab without its file.
- **Map files**: `.scx` and `.scm` files open in a tab, from the Explorer, **Open…** or by dragging them, and show the map, its
  start positions and its distances.
- `buildorderstudio --map-times <file.rep>` shows the times of a replay's map.

#### Build orders on a map

- The editor's new **Map** tab puts a `.bo` on any known map, with the start location you choose for each player. It shows when
  each scout sees the enemy's main, when the first unit of each kind can be there, and the buildings by place.
- **Places**: a building can say where it goes (main, natural, middle, enemy natural, enemy main), in its step's Place field or
  in the file (`@at(natural)`). Saving a 1v1 replay on a known map fills them in.
- A build order saved from a replay keeps the **exact tiles** (`@tile(x,y)`), the rally points (`@rally(x,y)`) and the map they
  are for. One written by hand shows its buildings near the place each one names, marked as approximate.
- The Steps tab tells the **speed and size** of each unit, and **what each research improves** and where it ends: the Zealot's
  speed with Leg Enhancements, or the attack of each unit with its weapons at level 3.

#### Players

- **The Players space**, the fifth of the side bar: the Korean professionals by their ShieldBattery rating, and the active
  players of the Bombastic Starleague by theirs, 25 a page, with the flag of their country, filters by race and region, a search
  by name, real name or any known nick, and the players seen recently. Rankings are kept on the PC and can be read without a
  connection.
- **The card of a player**: their ratings, every nick of their Battle.net account and their latest games on both servers,
  filtered by type of game (1v1 at first), by server and by the rival's race. Each game opens in the application with one click,
  or its `.rep` is saved where you choose. Any other nick can be looked for too.
- Battle.net games are read through StarCraft while it is open; the card says so when it is needed.

#### Documentation

- The README explains the structure of the [`.bo` format](README.md#the-bo-format), with an example.
- [docs/RUST-GUIDE.md](docs/RUST-GUIDE.md): the rules of architecture, naming, types, errors, documentation, tests and lints the
  code follows.

### Changed

- The code follows the Rust guide: everything that reads or writes folders of build orders moved to a new crate,
  `buildorder-store`; unit, tech and upgrade ids are types of their own; every library returns typed errors;
  large modules are split by concept; every `unsafe` block explains why it is sound; Clippy's pedantic lints are
  on for the whole workspace. New crates: `maps` and `players`.

### Fixed

- A build order saved from a replay before files kept the tiles showed its buildings in made-up places. It now takes
  the exact ones from its replay, if it is on this computer, and otherwise says which one is missing.
- Steps are numbered as they are seen: cancelled, failed and filtered out ones take no number, and the viewer, the
  editor, the map and the printed sheet give each step the same one.
- The simulator gives the same result on every run: the workers sent to gas were picked in a random order.

## [0.4.0] - 2026-12-16

### Added

- User manual in English and Spanish: [docs/MANUAL.md](docs/MANUAL.md), [docs/MANUAL.es.md](docs/MANUAL.es.md).
- Rule checks in the editor, for each step: its requirements finished (warp-in included), a building of its kind finished and free (any of them; one thing at a time, the next order a frame after the previous ends), a larva for Zerg units. Each warning says how many frames (and seconds) too early, and the exact frame to give the earlier step that holds it back, or this one.
- `BoFile::fix_rules` and the `fix_rules` example: every step that breaks a game rule moves to its first legal frame, only by the frames it lacks (main line, opponent and variations).
- Moving a step later pushes back, by the same amount, every step that depends on it, and the notice lists them.
- The Steps tab says whether the build order follows the game's rules, and names the steps that do not.
- Step numbers in the viewer, beside each card; they count the cards shown, so they follow the filters.
- A frames ⇄ seconds calculator at the end of the Steps tab (frames, seconds or a time; 1 frame = 42 ms).
- The game's own tables (`game_tables.rs`), generated from the installation by `sc-data/examples/extract_tables.rs`: every entry of `units.dat` (name, hit points, shields, armour, sight, size, flags, placement box, extent, costs, time, supply, weapons, scores), `upgrades.dat` (cost and time per level, race, levels) and `techdata.dat` (cost, time, energy, race).
- A test that checks the rules against the game's flags: power for Protoss buildings, the worker of each race, two units per egg, costs and times.

### Changed

- Upgrade costs, gas and times per level, and the number of levels, come from `upgrades.dat`; two units per order comes from the flags of `units.dat`.
- Edits are never refused for breaking a rule: the problem is told and marked on the step.
- Replays: a command is checked against what is finished at that moment (buildings, tech, the previous upgrade level), and a research building does one research at a time. A command that needs something proves it was made: an attempt the economy estimate turned down, a cancel meant for something else, a shorter walk to the site, are corrected from it.

### Fixed

- Upgrade names with a level ("Terran Infantry Armor 2") were not recognised.
- Scout detection could overflow on large distances.

## [0.3.0] - 2026-12-08

### Added

- Player colours: the game's 16 colours, chosen from the colour dot of each player in the Steps tab.
  The Steps tab lists every player of the view, the read-only opponent line included.
- Race icons take the player's colour everywhere and name the race when pointed at.
- Printing from the File menu; printing the main line offers its variations too, and only the
  chosen players are printed. The printed page shows the app's icon by its name.
- Dialog titles and buttons carry their icon; new About and Keyboard shortcuts windows, and the
  unsaved-changes question is now a window of the app (Yes, No, Cancel).
- Research and upgrade icons are yellow and a little smaller, as in the game; an upgrade's level is
  shown on its badge (always, also level 1) instead of in its name.
- The Steps tab uses the sprites in the player's colour.
- Steps editor: each step's time and frame can both be edited; changing one updates the other.
- The step tooltip ends with the step's note.
- The editor panel's divider can be dragged to change its width.
- Scouting: a second scout is detected when the first did not find the enemy (within 3:00), and a
  scout must go at least half of the map away, so the worker sent to the natural is not one.
- Worker timing: units complete 1 frame after their time, the next order of a queue starts 1 frame
  later, Protoss buildings add the 71-frame warp-in and Terran ones 2 frames; a queued worker enters
  the queue when half of the previous one's time remains; the worker sent to the natural walks 8 s.
- The palette's availability box shows each item's build time and its end animation.
- The `main-vs` key names the build the main line is played against; the viewer shows that build
  order, read from the database, on the left in red.
- A variation's opponent can be written as the id of a database build order (`id = zvp-9-pool`);
  it is shown on the left, in red, and cannot be edited there.
- Variations: the shared steps are faded, a line from the axis marks where the variation's own steps
  begin, and the player is named "Variation 1 (vs 9 Pool)". Branch badges sit between the last
  shared step and the next one.
- Scout cards are numbered (1, 2).
- Unit and building cards show the game's HD sprite in the player's colour.
- Races are shown by their worker's icon, with the race's name on hover.
- The step tooltip's duration matches the Steps tab, with its frames.
- The game engine specification in [docs/engine](docs/engine/README.md): its principles, glossary, the
  catalogue of the game's data files, how requirements are written and traced, validation and sources.
- Why the simulator is needed, the infrastructure it stands on, and the limits of the current model:
  every value it approximates or infers, what computing it exactly takes and how it will be checked.
- The binary formats the simulator reads: DAT tables, TBL strings, `iscript.bin`, maps (CHK), tilesets,
  MPQ archives and CASC storage.
- The replay commands: the stream, unit references, every command's payload and selections.
- The frame and game speeds, and the requirements on randomness.
- The world (space, tiles, players, units) and the integer arithmetic of the simulation.
- The production and economy mechanics: costs, times, queues, cancels, morphs and the gathering cycle.
- The larvae, supply and construction mechanics.
- The orders, animation scripts and movement.
- Pathfinding, map, research, combat, spells, vision and transport.
- The `engine` crate: replays are played frame by frame from their commands, with production queues,
  larvae, construction, cancels and refunds following the documented rules. Income is simulated worker by
  worker on the replay's map, from its mineral fields and geysers. Units are kept in the game's unit table,
  so every command names the exact unit it was given to, and a unit is known dead when the game gives its
  place to a new one. Each result says whether it is exact or which approximation it rests on.
- The `sc-data` crate reads the game's own data files (CASC storage, DAT tables, TBL strings, iscript).
- The replay reader decompresses the map and reads the unit table size of Remastered 1.21 replays.

### Changed

- Collaborator commands (proposals, GitHub sign-in, keys) and Print preview are disabled for now; the
  Database panel no longer shows the buttons to add to the study or suggest to the official database.
- Menu commands are disabled when they cannot apply (nothing open, or a read-only reference line).
- The code is organised in crates with one responsibility each: `replay` (the replay reader, formerly
  `rep-core`), `buildorder` (build order files, studies, databases and replay analysis) and `support`
  (zip, SHA-256, JSON, text merge, message templates). The application is split into `platform`, `ui`,
  `document` and `services`, and its command-line tools live in `cli.rs`. Nothing changes for users.
  [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) describes every crate and module.
- Replays are now analysed by the engine. Build orders keep the same times in the early game; income,
  unit tags and deaths follow the game more closely as the game goes on.

### Fixed

- Typing 0:15 in the steps editor no longer turns into 0:14.
- Printing printed the wrong player when an opponent line was shown; it now prints what was chosen.
- Selecting a step of the opponent's line no longer shows the other race's items in the editor.
- The right panel's divider can be dragged.

## [0.2.0] - 2026-12-06

### Added

- **Print**, in the header of a build order or replay: a black-and-white page for players who are
  not pros, supply first. Each step reads `8/9 - [icon] Pylon (BP) → 0:50`: the supply large, the
  item with the game's default hotkey, and the time small, as a pro's reference. Each column holds as
  many steps as the paper (A4 or Letter, chosen on the page) has room for, filled top to bottom, and a
  section takes one, two or three columns as it needs, centred, so long names are not cut; the steps are those the viewer shows, then each variation with its trigger.
  It opens in the browser, which prints it or saves it as PDF. A dialog first chooses whose build
  order (one player of a replay, or all) and how far: to the end, up to a time or the first steps.
  The hotkeys are the game's own, taken from its `stat_txt.tbl` (see `docs/HOTKEYS.md`).
- **How far to show**: the viewer's time button opens a dialog to show up to any time (`m:ss`) or
  the first steps of each player, one or the other. Each player's chip shows how many steps are
  shown, and the time button shows the time a step limit reaches.
- **Production queues and estimated economy**: steps are placed when production really starts, not
  at the click. A building's queue holds 5 orders, paid on entering; supply is
  checked only for the order in production. Minerals and gas are estimated from the workers, so
  orders the player could not pay for are shown as turned down. Marks beside a step show when the
  next unit entered the queue ("#7 queued 0:24") and a building's click (start = click + 0.8 s, the walk of
  a nearby worker). View → Show queues and clicks. The times are estimates.
- **Scouting**: a step of its own (`Scouting` in `.bo` files), the first time each player sent a
  worker to scout, detected from selections, hotkey groups and right clicks. No card: the worker in a
  dashed ring and "Scout · 1:20 (1916)", in a place of its own so it covers no card, joined to its
  moment on the axis by a dashed line; on paper the time takes the supply's place between dashed
  rules. The editor adds it from the last cell of the Units palette. View → Show scouting.
- Queue marks name the unit ("#9 Zealot queued 2:10"), Gateways included, and a building's click
  carries its frame ("click 1:18 (1882)").

- The editor panel has three tabs: **Steps** (open by default: players, the selected step and the
  palette), **Properties** (fields, database keys and the build order's credits) and **Help**. It scrolls
  with a scroll bar, and is a little wider.
- The selected step is a card: its icon large and in the player's colour, with its name, kind, time,
  supply and note beside it.
- Type, difficulty and era are chosen from a list, in capitals, instead of typed.
- Empty fields say what they are for (tags, notes, checkpoints…).
- **Help → About** shows who created Build Order Studio and how to reach them.

- Variations in `.bo` files: numbered lines that branch off the main one (`1`, `2`, `1.1`…), each with
  what is seen of the opponent (`trigger`) and the opponent's steps. In the viewer, numbered badges mark
  where they branch off; hovering shows the first steps, clicking opens the line beside the main one,
  aligned in time.
- Anchors on hand-written steps (`@done`, `@pct`, `@gas`, `@min`) and **Edit → Recalculate times**,
  which works out each step's frame from the game's costs, supply, larvae, requirements and one unit at a
  time per building (also `buildorderstudio --retime`). It knows the tech requirements of Terran mech and air
  (Vulture, Wraith, Dropship, Valkyrie, Irradiate, Charon Boosters, vehicle upgrades).
- `.bo` files hold their help in Markdown (`[help <lang>]` sections) and their credits
  (`contributor = name | what | date | link`), kept on save.
- Proposal files (`.bop`): changes to the official database packed for contributors without GitHub,
  with `buildorderstudio --export-proposal` and `--import-proposal` (checks every path and build order;
  `--dry-run` lists the changes), and in the **Database** menu: **Export proposal…** and **Import
  proposal…** (shows the changes and asks before writing). **Missing help…** lists build orders without
  help in a copy of the database.
- Maintainer tools for a clone of the official database: `buildorderstudio --rename-id <old> <new>`
  changes an id in the file name, the help pages and every `counters`, `counters-soft` and `parent`;
  `--missing-help` lists build orders without help per language.
- Replay identifier: `buildorderstudio --identify <folder> --db <root> [--build <id>] [--min-score 0.7] [--csv]`
  tells which build order and line each player of each replay followed, with a score from 0 to 1. It
  aligns the first six minutes with every line (workers left out; tech and expansions weigh more than
  supply; time differences cost part of a step; a variation's opponent steps separate close lines),
  reports every line within 0.05 of the best, and keeps an index in the folder so replays are read
  once and a changed build order is the only one scored again.
- **Database → Identify replays…** does the same from the app: it asks for the replay folder and the
  database copy, saves `identify.csv` in the folder, shows the build orders found most and opens the CSV.
- Correction suggestions: `buildorderstudio --suggest <folder> --db <root> --build <id> [--line <id>] [--min-score 0.7]`
  compares a line with the replays that follow it and lists steps whose time is 15 s or more from the
  replays' median (with the median supply), orders most replays add, steps most replays lack, pairs of
  steps usually done the other way round, and groups of replays that leave the line the same way
  (candidates for a new variation). Each suggestion shows how many replays back it, and which.
- **Database → Suggest corrections from replays…** reviews them in the app for the line being edited
  (the main line, or the open variation's column): each suggestion is shown with its evidence and
  accepted or turned down; the accepted ones are applied as one undo step. A new variation is only
  pointed out: it is made with Edit → Add variation.
- **Database → Propose to the official database…** sends the open build order (with its help pages) to
  Build Order Base as a pull request: Build Order Studio signs the contributor in to GitHub with a code
  (device flow, OAuth app `Ov23liyygOvwYDj3YoDt`, scope `public_repo`), makes a fork of the database
  in their account once, writes the files to a new branch and opens the pull request, which then opens
  in the browser. The sign-in is kept in the Windows Credential Manager; **Sign in to GitHub…** and
  **Sign out of GitHub** are in the same menu. HTTPS through WinHTTP and a small JSON reader of our own:
  no new library.
- **Database → My proposals…** lists the signed-in user's pull requests to Build Order Base with their
  state (waiting for review, published, closed without publishing) and the maintainers' last comment.
- When the database changed since the contributor started, the proposal is put over the newest version:
  lines changed by only one side are kept, and the contributor chooses where both changed the same lines.
- A suggested variation is made in one step from the suggestions review: a new branch of the line at
  that step, with the steps of the replays that take it.
- **Identify replays…** also saves `identify.bos` in the replay folder and opens it: a study with a
  folder per build order (and per variation) and its replays one click away.
- Build Order Base has its first release, **2026.12.05** (142 build orders): **Database → Download or
  update the official database** installs it and the Database panel shows it; proposals made from it
  carry that version, which is what changes are merged against.
- Key service (`worker/`): a Cloudflare Worker for contributors without a GitHub account. A maintainer
  creates, suspends and revokes keys on its `/admin` page; **Database → Propose with a key…** sends the
  open build order with one, and the service checks the files and opens the pull request with a bot
  account, naming the contributor. **My proposals…** also lists the proposals sent with a key.
- The editor panel shows the keys of the official database (id, type, difficulty, era, aliases, what it
  beats) and checks each value with the database's rules before keeping it. The id fields suggest ids
  of the loaded databases (and of the database copy the file is in) as you type: every word typed can
  be anywhere in the id, the title or another name, so "muta" finds `zvt-2-hatch-muta`. Arrows choose,
  Enter or Tab takes one, and a comma starts the next.
- The editor panel also edits the maps where the build order is strong or weak, checkpoints, scouting,
  professional games and credits. Values that are sentences are separated with `;` (`3:30 | 3 Hatch,
  Pool; 4:45 | Lair`), and each is checked like the database does.
- Changing the id in the editor panel of a build order inside a copy of the database asks first, then
  renames the file and its help pages and updates every `counters`, `counters-soft` and `parent` that
  names it (the same as `--rename-id`), and opens the renamed file.
- **Weak vs** in the editor panel: what beats the build order, worked out from the other build orders'
  `counters` (clear first, then those with an edge). It is not written in the file, so the two sides
  never disagree; it stays empty when nothing is known.
- **Database → Edit help page** opens `help/<lang>/builds/<id>.md` of the database copy in the
  interface language, created with the title when missing, in the program Windows has for `.md` files
  or Notepad.
- The editor panel has two tabs, **Properties** and **Help**. Help previews the build order's help
  (the database copy's page in the interface language, else its `[help]` section) and has a button to
  edit the page; clicking the tab again reloads it.
- The steps of an open variation are edited like the main line's: click a card in its column to select
  it, then add, delete, move or change it. The steps it shares with the line it leaves are changed in
  that line.
- **Edit** menu commands for variations: **Add variation here** (after the selected step, opened beside
  the main line), **Variation starts here**, **Promote variation to main line** (the old main line
  becomes a variation) and **Delete variation** (with its sub-variations). Ids are renumbered; Undo
  brings back any of them.

### Changed

- The palette's icons are centred, and units and buildings are larger.
- A build order's header names its author and its main contributor instead of "hand-made"; the
  checkpoint key is labelled "Hitos" in Spanish.
- The credits (`contributor`) are shown read-only under Properties instead of as a field.

- The project is now **Build Order Studio** (it was BuildBase) and the official database **Build Order
  Base**. The executable is `buildorderstudio.exe`, files start `BuildOrderStudio build-order 1`, and
  the database is downloaded from `cketiel/buildorderbase`. Files of the old name are not read.

- Studies in the Study panel: **Study → New study** for a race (a folder per matchup) or any race, open
  (`.bos`, or a shared `.bosz` that is copied into `Documents\Build Order Studio\Studies`), add build orders
  (the open one, or one chosen; copied next to the study and filed under their matchup), open them with
  a double click or `Enter`, take them out with `Del`, save as, and export as one `.bosz` file. The
  study open last is opened again at start; files a study cannot find show greyed out.
- The Database panel: the official database and the user's own (**My build orders**), grouped by race
  and matchup, with a search box (name, alias, id, matchup), and the selected build order's type,
  difficulty, era, other names, what it beats and what beats it.
- **Database → Download or update the official database** asks GitHub for the latest release of
  buildorderbase, downloads it on a background thread, checks its SHA-256 and installs it in
  `%APPDATA%\Build Order Studio\Databases`. Nothing is sent unless the user asks.
- **Add this build order to my database**, **Add the selected build order to the study** and **Suggest
  this build order for the official database** (opens the GitHub form filled in, or with the build
  order on the clipboard when it is too long).
- A build order opened from the official database is never written to: saving it asks where to keep a
  copy.
- The viewer header in three rows: the title with **Save** and **Save as…** (a replay: **Save as build
  order…**), the folder with the players, and the toolbar on a band of its own with its groups apart.
- A Save dialog in the middle of the window: what to save from a replay (one player or **both**), where
  (a folder of the PC, a folder of the open study, or My database) and under which name. A build order
  saved from a replay opens in a tab of its own, ready to edit.
- Build orders with two players (`opponent`, `opponent-race`, `opponent-color` and `[opponent-steps]`)
  and a colour per player (`color`). **New build order** asks for one or two players, with name, race
  and colour (the name can stay generic, such as "Protoss X"); a one-player build order can get its
  opponent with **+ Opponent**. The editor edits one player at a time, in their colour.
- The editor's palette tells what can be ordered at the moment the new step would get: in the player's
  colour when it can, grey with an hourglass when what it needs is under way but not finished (a click
  adds it at the first moment it can go), and faint with a padlock when a requirement is missing. A box
  under the palette says why and how to make it possible ("Stargate is locked: it requires Cybernetics
  Core").
- **Add** in the Study panel opens a menu next to the button: an existing build order, a **new** one, or
  one **from a replay**, into the folder selected.

- The folders of a study are real folders inside the study's own folder. Older studies are reorganised
  the next time they are saved.

## [0.1.0] - 2026-12-04

First version.

### Added

- Replay reader for every version: classic up to 1.16 (PKWARE DCL), Remastered 1.18–1.20 (zlib) and
  1.21+ (`seRS`), checked against screp on a 31-replay corpus.
- Build order extraction with heuristics for full queues, missing larvae or supply, repeated
  placements and cancelled orders.
- Shared timeline and separate column views, filters, time limit, zoom and order details on hover.
- English and Spanish interface, chosen from the Windows display language or `--lang`.
- Single executable with its own icon and version information.
- Menu bar with File, Study, View, Language and Help. New, Save, Print and the study commands have
  their place and show a notice until they are implemented. The language can be changed from the menu.
- Horizontal orientation of the shared timeline (`O`), with several rows of cards per side.
- Exact moment of each order on the axis, as game time and frame: `0:50 (1197)`.
- A dashed line and a highlighted mark at every minute, and a 0:00 origin mark.
- Optional duration bars from each order to its estimated completion (`D`), and the duration in the
  order details.
- Shortcuts `Ctrl+W` (close), `F1` (list of shortcuts) and `F10` or `Alt` + letter (menus).
- An organised workspace: activity bar, a file explorer on StarCraft's replays
  folder (found through Windows, OneDrive included, and changeable from the File menu), details of the
  selected replay with **Open in viewer** and **Open in a new window**, a resizable side bar that hides
  with `Ctrl+B`, one tab per open replay (`Ctrl+Tab`, middle click to close) and a start page with
  the recent files.
- The Open dialog says **Open in viewer** on its button and starts in the replays folder.
- A number on each card's icon tells which one of its kind the item is (the second Gateway), counting
  the starting units.
- The language, the replays folder, the side bar and the recent files are remembered between sessions
  (`%APPDATA%\Build Order Studio\settings.ini`).
- Design of the build order (`.bo`) and study (`.bos`) files: docs/FILE-FORMATS.md.
- **File → Save as…** (`Ctrl+Shift+S`) saves a player's build order from a replay as a `.bo` text file,
  in `Documents\Build Order Studio\Build orders` by default; with several players, a menu asks whose.
- `.bo` files open in a tab of their own (explorer, details, `Ctrl+O`, drop and command line), with
  their title, matchup and steps in the details panel.
- The explorer shows the library (`Documents\Build Order Studio`) as a second root once it exists.
- A build order editor next to `.bo` documents (`F4`): title, matchup, tags and notes; the selected
  step's time and note; and a palette of the race's units, buildings and research that adds steps after
  the selected one. The supply is worked out from the steps, and a step of a hidden kind shows its filter.
- **File → New** (`Ctrl+N`) starts a build order from scratch for a race; **Save** (`Ctrl+S`) writes
  it, asking where the first time.
- An Edit menu with Undo (`Ctrl+Z`), Redo (`Ctrl+Y`) and Delete the step (`Del`).
- A dot on the tab of a changed build order, and a question before closing it unsaved.
- Where a build order comes from: a `.bo` saved from a replay is **faithful** to it and keeps every
  order with what happened to it (cancelled, lost, turned down); its first change marks it **edited**
  (Undo brings it back); a build order written by hand says so. The editor shows a banner and the
  heading a badge. A replay is never edited: its tab explains why and offers **Save as .bo…**.
- The tech tree (`rep-core/src/tech.rs`, following BWAPI): an edit that breaks it, such as a Gateway
  before any Pylon is finished or a Citadel of Adun without a Cybernetics Core, is not made, and the
  status bar says why. The editor also points out the selected step's problems.
- The supply of a step can be typed in the editor (`12/17`; empty works it out again). The steps after
  it count from it, and a supply that is not what the steps give is pointed out, never blocked.
- Drag a step's card along the timeline to move it to another moment; a line shows the time, red when
  the tech tree does not allow it.
- A filter of failed attempts (`F`, off by default): orders the game turned down show as ghost cards
  (dashed outline, the reason), and identical attempts in a row make one card with `×N`.
- Buildings that were lost: a building placed again on the same spot shows the first one was destroyed
  (or never placed). It stays, dimmed, with its number and when it was gone by.
- Durations of cancelled and lost orders: the full planned time, an ✕ where it stopped, the rest in
  grey up to a hollow diamond, and both times on hover.
- A Lurker icon (the game's icon set has none; it showed Lurker Aspect's), made from the Remastered
  wireframe to match the others: docs/ICONS.md.

### Changed

- Replays: buildings marked as cancelled that a later order needed (research at an Armory) are given
  back, and morphs repeated with nothing left to morph from are marked as turned down.
- The timeline starts at 0:00 with a short dashed lead to the first order, instead of empty space.
- Cards use their player's colour for the outline and stripe; the kind of item is a small shape.
- Workers are hidden by default.
- Cards are only as wide as the replay's longest text needs, the same width for all.
- Durations use the colour of the kind of item: a dashed line while it is being made and a diamond
  where it is done, with its completion time when the pointer is on the card.
- When the toolbar is short of room it groups the filters, and then the view and orientation, into
  drop-down buttons, so every control is always there.
- Selecting a replay no longer opens it: it shows its details, and opens on request.
- The toolbar buttons no longer show their shortcut letter; the menus do.

[Unreleased]: https://github.com/cketiel/buildorderstudio/compare/v0.5.0...HEAD
[0.5.0]: https://github.com/cketiel/buildorderstudio/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/cketiel/buildorderstudio/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/cketiel/buildorderstudio/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/cketiel/buildorderstudio/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/cketiel/buildorderstudio/releases/tag/v0.1.0

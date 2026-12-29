# Architecture

This document explains how Build Order Studio is put together and why. It is meant for contributors; the
[README](../README.md) covers usage and building.

## Design goals

| Goal | Consequence |
| --- | --- |
| A single executable | No installer, no runtime, no DLLs of its own. |
| Instant startup | A replay on screen in under 100 ms. |
| Smooth scrolling | 60 fps or more on every replay of the corpus. |
| Our own code | Everything specific to StarCraft is written in this repository. Third-party crates are limited to decompression and the Windows API bindings. |
| Every replay version | Classic 1.00–1.16 (PKWARE DCL), Remastered 1.18–1.20 (`reRS` + zlib) and 1.21+ (`seRS` + extensions). |
| Clear boundaries | Each crate has one responsibility and depends only on the crates below it, so it can be read, tested and changed on its own. |

## Repository layout

```
buildorderstudio/
├── crates/
│   ├── replay/           Replay (.rep) reader and build order extraction
│   ├── buildorder/       Build order domain: .bo files, studies, proposals, analysis (no disk access)
│   ├── buildorder-store/ Build orders on disk: databases, study folders, identification, maintainer tools
│   ├── engine/           Game simulator: a replay's build order frame by frame
│   ├── maps/             Ladder maps: their fingerprint, bases and measured travel times (data/*.tsv)
│   ├── players/          Known players and their accounts, rankings and recent games (data/players.tsv)
│   ├── sc-data/          Reader of StarCraft's own game files (CASC, DAT, TBL, iscript, tilesets, sprites)
│   └── support/          Self-contained utilities: zip, SHA-256, JSON, text merge, templates
├── app/                  The Windows application
│   ├── build.rs          Windows resources (icon, version information, manifest)
│   └── src/
│       ├── app/          Application state: commands, input, files, drawing a frame
│       ├── platform/     Windows: window, Direct2D/DirectWrite, dialogs, clipboard, credentials, WinHTTP
│       ├── ui/           Panels, views, editor, menus, dialogs, printing, theme, icons
│       ├── document/     Editing and saving open documents
│       ├── services/     Library, official database, GitHub, collaborator keys
│       └── i18n/         Interface languages
├── assets/icons/         The embedded icon atlas and the extra icons it is built from
├── assets/flags/         The flags of the players' countries, and the file with them all that is embedded
├── scripts/              Development scripts (corpus, references, icons, captures, benchmarks)
├── worker/               Key service for contributors without a GitHub account (Cloudflare Worker)
├── docs/                 Documentation
└── tests/                Replay corpus and reference output (downloaded, not committed)
```

### Dependency direction

Dependencies point one way only; there are no cycles:

| Crate | Depends on |
| --- | --- |
| `app` | `buildorder-store`, `buildorder`, `maps`, `players`, `replay`, `sc-data`, `support` |
| `buildorder-store` | `buildorder`, `replay`, `support` |
| `buildorder` | `replay`, `support` |
| `engine` | `replay` |
| `maps` | `replay`, `support` |
| `players` | `replay`, `support` |
| `replay`, `sc-data`, `support` | no crate of the workspace |

### Invariants

These are the rules the code keeps; they are hard to see by reading it, so they are written here.

- `replay` knows nothing about build order files, databases or windows.
- `buildorder` reads and writes text, never the disk: everything it does is tested without files.
- `buildorder-store` is the only crate that walks folders of build orders.
- `engine` and `sc-data` know nothing about the application.
- `maps` simulates nothing: it reads the measured tables it ships with, recognises a map by its terrain,
  never by its name. It only adds trips up (a scout going from base to base) and marks such times as
  approximate.
- `players` never reaches the network: it gives the address of each question and reads the answer. The application asks.
- `support` knows nothing about StarCraft or Windows.
- `app` is the only crate that depends on the `windows` crate, and inside it only `platform/` and a few
  drawing and menu modules call Win32 directly.
- Game data is never typed from memory: it comes from the game's own files (`game_tables.rs`) or from a
  documented source.
- Readers never panic on bad input: they return a typed error.

## Dependencies

| Crate | Used by | Used for | Why not our own code |
| --- | --- | --- | --- |
| [`miniz_oxide`](https://crates.io/crates/miniz_oxide) | `replay`, `support`, `maps`, `app` | zlib and deflate (Remastered replays, zip entries, icon atlas, tile colours) | A standard, well-tested format with nothing StarCraft-specific. |
| [`explode`](https://crates.io/crates/explode) | `replay` | PKWARE DCL decompression (classic replays) | Same reason. |
| [`windows`](https://crates.io/crates/windows), `windows-numerics` | `app` | Microsoft's official Rust bindings to Win32, Direct2D, DirectWrite and WinHTTP | They are declarations of the operating system's API, not functionality. |

Both decompressors sit behind our own functions (`decompress_zlib`, `decompress_dcl` in
`replay/src/decompress.rs`), so either can be replaced without touching the rest of the reader.

### External references

Two projects were used as **documentation**, never as code dependencies:

- **[BWAPI](https://github.com/bwapi/bwapi)**: unit, building, tech and upgrade data (costs, build times,
  supply, requirements) was looked up in BWAPI's sources and transcribed into `data.rs` and `tech.rs` as
  our own tables. The costs, times and supply are now checked against the game's own files
  (`game_tables.rs`). The application does not load, link or ship any BWAPI library.
- **[screp](https://github.com/icza/screp)**: its documentation of the replay format and command table
  guided our own reader. The screp executable is only used, optionally, by `scripts/make-reference.ps1`
  to produce the reference output that the tests compare against. It is not part of the application.

## `crates/replay`: the replay reader

Reads a `.rep` file and returns each player's build order. It has no Windows dependency.

```
bytes ─► container ─► header ─► commands ─► build_order ─► BuildOrder
          │             │          │            │
          │             │          │            └─ queues, estimated economy, heuristics, times
          │             │          └─ opcode length table, selective decoding
          │             └─ game info, players, names (UTF-8 / CP949 / CP1252)
          └─ format detection, compressed chunks, sections
```

| Module | Responsibility |
| --- | --- |
| `lib.rs` | `parse()`, the single entry point, and the typed `Error`. The reader never panics on bad input. |
| `container.rs` | Detects the format (`reRS` DCL, `reRS` zlib, `seRS`), reads the compressed chunks and returns the sections: header, commands, map (CHK), long names and, from the 1.21 extensions, the unit table size (`LMTS`: an identifier, a size and a 28-byte section whose fourth `u32` is the unit limit). |
| `decompress.rs` | `decompress_zlib` and `decompress_dcl`, the only contact with the decompression crates. |
| `header.rs` | The 633-byte header: engine, frames, date, title, map, speed, game type and the 12 player slots. Long Remastered names come from the extended name table. |
| `text.rs` | Text decoding: UTF-8, CP949 (Korean) and CP1252, with StarCraft colour codes removed. |
| `commands.rs` | The length of **every** known opcode, including Remastered variants, so unneeded commands are skipped. Only build-related commands are decoded. No allocation per command. |
| `data.rs` | Static tables of units, buildings, techs and upgrades for the three races (names and kinds shown by the program; upgrade costs, times and levels read from `game_tables.rs`). |
| `game_tables.rs`, `game_types.rs` | The game's own data, generated from the installation by `sc-data/examples/extract_tables.rs`: every entry of `units.dat`, `upgrades.dat` and `techdata.dat`, and what their flags mean. |
| `build_order.rs` | Turns commands into a build order: production queues, an estimated economy and the filtering of what the game would have rejected. |
| `scout.rs` | Finds the first worker each player sent to scout, from selections, hotkey groups and orders, and the places each one was sent to. `build_order::scouting` runs it over a whole replay. |
| `selection.rs` | The units each player has selected and its hotkey groups, from the commands. |
| `effects.rs` | What units are like and what each research changes: speeds (measured), size, damage, range, armour and the rest. |
| `build_order/rally.rs` | The rally point of each building, and where the units it makes are sent. |
| `build_order/sites.rs` | Where every building of a player stands and when: its tile, what it is made from or added to, and the lifts and landings. |
| `tech.rs` | The tech tree, a check of a build order against it, and `bounds`: for each order the earliest legal frame (requirements finished, a building of its kind finished and free, a larva) and the event that decides it. Used by the editor's warnings, by `BoFile::move_step_pushing` to push dependent steps, and by the replay reader. |

`examples/` holds small command-line tools for development (`build`, `header`, `bench`, `techcheck`), and
`tests/` the differential and invariant tests over the corpus.

### How a build order is derived

A replay stores the players' commands, not what happened in the game. The build order is derived from
those commands with the game's production rules, described in [PRODUCTION-QUEUES.md](PRODUCTION-QUEUES.md):

- a building's queue holds five orders, paid on entering; supply is checked only for the first;
- a step is placed when production really starts, and the click is kept beside it;
- minerals and gas are estimated from the workers, so orders the player could not pay for are turned down;
- missing larvae, missing supply, repeated placements and requirements not met are detected;
- orders cancelled or lost later are kept and marked.

Times are estimates: commands do not record mining or deaths. They are close in the early game, which is
what a build order is about. Time is `frame × 42 ms` (Fastest speed), and the frame is always kept.

## `crates/buildorder`: the build order domain

Everything Build Order Studio knows about build orders, independent of the window and of the disk. The
application and the command-line tools are thin layers over it.

| Module | Responsibility |
| --- | --- |
| `bo.rs`, `bo/` | `.bo` files: reading (`read`) and writing (`write`), steps, supply, variations and lines, credits, the names of items, conversion from a replay player (`from_replay`), the map its exact tiles are for (`tile_map`), moving steps with the game's rules (`rules`) and the view the viewer shows. Format in [FILE-FORMATS.md](FILE-FORMATS.md). |
| `retime.rs`, `retime/` | Recalculate times: the frame of each step of a hand-written build order, from the game's costs, supply, larvae and the steps' anchors. |
| `variations.rs` | Edits the variation tree: add, delete, move the branch point and promote to main line, renumbering ids. |
| `study.rs` | `.bos` studies: virtual folders of build orders, copied into the study's folder or linked. |
| `proposal.rs` | Proposal files (`.bop`): changes to the official database packed in a zip, with their checks. |
| `similarity.rs` | How much a replay's orders look like a line of a build order. |
| `corrections.rs` | Correction suggestions for a line from the replays that follow it: times, missing and rare steps, changes of order, new variations. |
| `field.rs` | Values written on one line of a file. |
| `suggest.rs` | Id suggestions while an id is typed. |

## `crates/buildorder-store`: build orders on disk

Everything that reads or writes folders of build orders. See [STUDIES-AND-DATABASE.md](STUDIES-AND-DATABASE.md).

| Module | Responsibility |
| --- | --- |
| `database.rs` | Build order databases (a folder with `database.txt` and `builds/`): loading, checks (ids, counter links), search, reverse counter links, saving to a local database. |
| `study_folder.rs` | The files a study keeps in its own folder. |
| `identify.rs` | Which build order (and which line of it) each player of each replay followed, with a score, and an index so a folder is read once. |
| `corrections.rs` | Correction suggestions for a line of a database, from a folder of replays. |
| `checkout.rs` | Proposals and a copy of the official database on disk. |
| `maintainer.rs` | Tools for a clone of the official database: change an id everywhere, list missing help pages. |
| `files.rs` | Finding files in folders. |

## `crates/engine`: the game simulator

Plays a replay's commands frame by frame to compute its build order with the game's own rules. It is
specified in [docs/engine](engine/README.md).

| Module | Responsibility |
| --- | --- |
| `game.rs`, `game/` | The frame loop: the start of a game (`setup`), the commands that make or cancel something (`orders`, `cancel`) and what happens on each frame (`systems`). |
| `world.rs` | The state of a game: players and units. |
| `map.rs` | The map a replay was played on: its size, resources and start locations. |
| `economy.rs`, `gather.rs` | Income: a rate model, and gathering worker by worker. |
| `select.rs`, `slots.rs` | Selections and hotkey groups; the game's unit table and the tags commands name units by. |
| `rules.rs` | Rules about types of units that several systems share. |
| `rng.rs` | The game's random number generator. |
| `build_order.rs` | The simulated build order, in the types the application shows. |

## `crates/maps`: ladder maps

The ladder maps the program knows, recognised by the fingerprint of their terrain, with their bases and the
travel times measured on them beforehand ([MAPS.md](MAPS.md)). The data is in `data/`, embedded in the program: five
tab-separated tables and the colours of the game's tiles, read once, and the ground and the trips of each map, packed
map by map and unpacked only for the maps that are looked at.

| Module | Responsibility |
| --- | --- |
| `chk.rs` | Walking the sections of a `CHK`. |
| `terrain.rs` | `Terrain`: the ground of any map, tile by tile, with the average colour of each, its resources and start locations. |
| `fingerprint.rs` | `MapId`: the SHA-256 of a `CHK`'s `DIM `, `ERA `, `MTXM` and `UNIT` sections, first 16 hexadecimal digits. |
| `table.rs` | `Table`: the known maps, their bases (clock position, main, natural), the trips and the ways of the workers, with lookups by map, route, bases and unit. |
| `routes.rs` | `Routes`: every trip between the mains and the naturals of a map, unit by unit, with its way on the ground or straight for the ones that fly. |
| `map_file.rs`, `mpq.rs` | `MapFile`: the title and the ground of an `.scx` or `.scm` file, and reading a file out of the archive (MPQ) it is. |
| `card.rs` | `Card`: the author and the description a known map gives, its ladder seasons and the address of its file. |
| `pack.rs` | A file with something of many maps, each compressed on its own. |
| `table/parse.rs` | Reading the tables, with the file, line and reason of the first error. |
| `game.rs` | `Game`: a replay on its map. Each player's base and scouts, how two bases lie, the fastest order to look at every other base (by the average time until the enemy is known), and a scout's path against the straight trip. |

## `crates/sc-data`: the game's files

Reads StarCraft's own files from the user's installation: to generate and check our tables, and to draw the big
map with the game's graphics when it is installed. The application works without them.

| Module | Responsibility |
| --- | --- |
| `casc.rs` | CASC storage of StarCraft: Remastered. |
| `dat.rs` | DAT tables (`units.dat`, `upgrades.dat`, `techdata.dat`…). |
| `tbl.rs` | TBL string tables. |
| `iscript.rs` | `iscript.bin`, the animation scripts. |
| `tileset.rs` | The ground tiles of a tileset. |
| `sprite.rs`, `anim.rs`, `dds.rs` | The picture of a unit or building, with its team colour mask. |
| `md5.rs` | MD5, which CASC names files by. |

## `crates/players`: players, rankings and games

| Module | Responsibility |
| --- | --- |
| `person.rs` | The table of known players (`data/players.tsv`): name, race, accounts on each server and how each one is known. |
| `bsl.rs` | The ranking of the Bombastic Starleague. |
| `shieldbattery.rs` | The 1v1 ladder of ShieldBattery, the games of an account and the address of a replay. The site looks for a part of the name, so games of other accounts are left out here. |
| `battlenet.rs` | An account of Battle.net and its games, through the server the running game opens on this PC. The game gives the latest 25 games of the nick asked for, not of the account: every nick has to be asked for. |
| `game.rs` | A game, whichever server it was played on: its rivals and allies, and its format (1v1 to 4v4). |
| `country.rs`, `time.rs` | Countries and their regions; dates. |

## `crates/support`: utilities

Small, general tools written for this project so that it needs no extra library. None of them knows
about StarCraft or Windows.

| Module | Responsibility |
| --- | --- |
| `zip.rs` | Zip reading and writing (stored or deflated entries), with path checks. |
| `sha256.rs` | SHA-256, to check downloads against their published checksum. |
| `json.rs` | A minimal JSON reader and writer, enough for GitHub's API. |
| `merge.rs` | Three-way merge of text files by lines, asking only where both sides changed the same lines. |
| `text.rs` | `fill()`, which replaces numbered placeholders (`{0}`, `{1}`) so translations can reorder values. |

## `app`: the Windows application

### Root modules

| Module | Responsibility |
| --- | --- |
| `main.rs` | Entry point: command-line tools, language, window, graphics, message loop. |
| `app.rs`, `app/` | Application state (`App`): commands (`commands`), opening and saving files (`files`), mouse and keyboard (`input`), the big map (`map`), the Maps and Players spaces (`maps_space`, `players_space`) and drawing a frame (`render`). |
| `cli.rs` | Command-line tools that run without a window (`--retime`, `--identify`, `--suggest`, `--rename-id`, `--missing-help`, `--export-proposal`, `--import-proposal`, `--map-times`). |
| `settings.rs` | Settings kept between sessions (`%APPDATA%\Build Order Studio\settings.ini`) and the folders used, found through `SHGetKnownFolderPath`. |
| `strings.rs` | The text API the interface uses (see [Languages](#languages)). |
| `bench.rs` | The rendering benchmark mode (`--bench`). |

### `platform/`: the Windows layer

Everything that calls Win32, Direct2D, DirectWrite or WinHTTP directly.

| Module | Responsibility |
| --- | --- |
| `window.rs`, `window/` | Window creation and the window procedure; the work run once the application state is released (`deferred`), proposals to the official database (`proposals`) and the maintainer's tools (`reviews`). |
| `gfx.rs`, `gfx/` | Direct2D and DirectWrite resources, the text layout cache, and the painter every frame draws with (`painter`). |
| `dialogs.rs` | Message boxes and the system's file and folder dialogs (`IFileOpenDialog`). |
| `clipboard.rs` | The clipboard, as text. |
| `credentials.rs` | Secrets kept in the Windows Credential Manager. |
| `launch.rs` | Opening things outside: the browser, Explorer, an editor, a new window. |
| `net.rs` | HTTPS requests through WinHTTP (part of Windows), with a typed error, and questions to the game running on this PC. |
| `game_port.rs` | The ports the running game listens on; they change each time it starts. |

### `ui/`: what the window shows

The window keeps every task in a fixed place, so the work stays organised and the build order being read
has as much room as it needs: an activity bar on the far left, a resizable side bar (explorer, study,
databases) with the details of the selected file, document tabs, the viewer with the editor panel at its
right, and a status bar.

| Module | Responsibility |
| --- | --- |
| `shell.rs`, `shell/` | The frame around the documents: activity bar, side bar (`sidebar`), splitter, tabs, start page (`start`) and status bar. |
| `menu.rs`, `menu/` | Commands, the menus that hold them, their shortcuts and their native popup menus, dark through `uxtheme` (`native`). |
| `explorer.rs` | The folder tree of the side bar, with one or more roots (replays folder, library): folders read when expanded, refresh, keyboard movement. |
| `panels.rs` | The Study and Database panels: commands, clicks, keys, the search box, downloading the official database on a background thread, the suggestion form. |
| `layout.rs`, `layout/` | Card positions in both orientations, computed once per change (replay, filters, zoom, size), never per frame (`build`). No drawing. |
| `view.rs`, `view/` | Painting of the viewer, in its own coordinates: toolbar (`toolbar`), header (`header`), timeline (`timeline`), cards and tooltips (`cards`). |
| `maps.rs`, `maps/` | The Maps space: the known maps as a gallery or a table, their search, filters and order, and one open beside its distances and information; where everything goes (`place`) and painting (`paint`). |
| `players.rs`, `players/` | The Players space: the rankings, their search and filters, what has been read of each player (`sheet`), where everything goes (`place`) and painting (`paint`). |
| `flow.rs`, `table.rs` | Placing things one after another, and tables whose columns share the width. Used by the Maps and Players spaces. |
| `map_view.rs`, `map_view/` | The big map: what it shows and its mouse areas, zoom and position (`camera`), buildings, units and scouts at a moment (`scene`), the form of distances and the way it draws (`distances`) and painting (`paint`). |
| `editor.rs`, `editor/` | The build order editor panel (Steps, Properties, Help): the text field drawn by the application (`field`), the database keys (`keys`), positions (`layout`), painting (`paint`) and the item palette. For a replay, the map section (`map_section`) and its minimap (`minimap`); for a build order, the Map tab (`plan`). |
| `dialog.rs`, `dialog/` | Dialogs drawn in the middle of the window: saving a build order, the players of a new build order, how far to show (`layout`, `paint`). |
| `print.rs` | The printable page of a build order or replay, opened in the browser. |
| `theme.rs` | Colour palette. |
| `flags.rs` | The flags of the countries, packed by `scripts/make-flags.py`. A country without one shows its code. |
| `icons.rs`, `icon_map.rs`, `sprites.rs` | The embedded icon atlas, the id → slot table (generated by `scripts/make-icons.ps1`) and unit sprites. |

### `document/`: open documents

| Module | Responsibility |
| --- | --- |
| `editing.rs`, `editing/` | The changes the editor and the Edit menu make to a `.bo` document: steps (`steps`), fields (`fields`), work on a database copy (`database`), variations, Undo and Redo (`history`). |
| `scene.rs` | What the big map shows of a document: the tile of each building, exact or approximate, the units at their rally points and the scouts' ways. |
| `source.rs` | Finds the replay a build order came from, to give their exact places back to files saved without them. |
| `saving.rs` | Saving to a folder of the PC, a study folder or My database, and creating build orders with one or two players. |

### `services/`: library and online services

| Module | Responsibility |
| --- | --- |
| `game_art.rs` | The ground and the buildings of the installed StarCraft, read on a background thread, and the pictures of whole maps made from them; nothing is copied to disk. |
| `library.rs` | The open study, the loaded databases and the rows the panels show; importing and exporting `.bosz`. |
| `players.rs` | The rankings and games of players: asked for on other threads, one question at a time to each server, with the rankings kept on disk. |
| `official.rs` | The official database on GitHub: latest release, download, SHA-256 check, installation. |
| `github.rs` | GitHub sign-in (device flow), proposals as pull requests and their state. The token is kept in the Windows Credential Manager. |
| `keys.rs` | Proposals with a collaborator key, sent to the key service in `worker/`. |

### `build.rs`

Writes the Windows resources (icon, version information, manifest) as a `.res` file, without `rc.exe`.

### Rendering

- **Direct2D 1.1** (`ID2D1DeviceContext`) on a **flip-model swap chain**: low latency with the desktop
  compositor and high-quality bitmap interpolation.
- **WARP**, Direct3D's multithreaded CPU rasterizer, instead of the GPU. Creating a GPU device costs about
  170 ms (driver loading); WARP takes about 15 ms and does not wake the graphics card. `BO_GPU=1` forces
  the GPU.
- The Direct3D device and the icon atlas are created on a background thread while the window and
  DirectWrite start.
- **Layout once, paint often**: card positions and text layouts are computed when something changes and
  cached, so scrolling only draws.
- Only visible cards are drawn; the icon atlas is resampled once to the drawing size and then copied
  pixel-aligned.

### Timeline layout

A monotonic time → height function is shared by all players. Cards that would overlap push the
following ones down, and long gaps are compressed (and marked on the axis with the skipped time). Tests
check the layout over the whole corpus: no overlaps, time order across sides, and the time ↔ height
inverse.

### Languages

All visible text lives in **message catalogs**, one per language, in `app/src/i18n/`:

- `app/src/i18n.rs` defines the `Catalog` struct (one field per message), the `Lang` enum and language selection.
  Placeholders are filled with `support::text::fill`.
- `en.rs` is the default and reference catalog; `es.rs` is Spanish.
- `strings.rs` is the API the interface uses: `s::tr().view_common` for plain messages and helpers such
  as `s::time_limit(secs)` for messages with values.

The language is chosen at startup: `--lang <code>`, then the saved choice, then the Windows display
language, then English. Because each catalog is a `static` of the same struct, a translation that misses
a message does not compile, and a test checks that every translation keeps the placeholders of the
English text. DirectWrite falls back to system fonts for scripts that Segoe UI lacks (such as Hangul), so
new languages need no font changes.

Unit, building and upgrade names come from `replay` and are shown in English, as in the game's English
edition.

## Game engine simulator

The simulator is specified in [docs/engine](engine/README.md): the game's data files, their formats, the
model of a game and every mechanic, as numbered requirements with their sources.

## Code style

The rules the code follows (layout, naming, types, errors, documentation, tests, lints and `unsafe`)
are in [RUST-GUIDE.md](RUST-GUIDE.md). The lints are set once for the whole workspace in `Cargo.toml`.

## Testing

- **Differential tests** (`replay`) compare the header and the full command stream with screp's reference
  output for every replay of the [corpus](CORPUS.md).
- **Invariant tests** run the build order and the layout over the whole corpus.
- **Unit tests** in every crate cover decompression, text decoding, heuristics, the `.bo` format,
  variations, studies, databases, proposals, zip, JSON, merging and the translation catalogs.
- Tests that need the corpus skip themselves when it has not been downloaded.

## Known limitations

| Limitation | Notes |
| --- | --- |
| Estimated times | Mining and deaths are not in a replay; the times derived from them are shown as estimates. |
| Supply drifts in long games | Commands do not record unit deaths. |
| Windows only | Every crate but `app` is portable; only `app` is tied to Windows. |

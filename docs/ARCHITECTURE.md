# Architecture

This document explains how Build Order Studio is put together and why. It is meant for contributors; the
[README](../README.md) covers usage and building.

## Design goals

| Goal | Consequence |
| --- | --- |
| A single small executable | No installer, no runtime, no DLLs of its own. Target under 1 MB (currently ~1.03 MB, slightly over since the editor). |
| Instant startup | A replay on screen in under 100 ms. |
| Smooth scrolling | 60 fps or more on every replay of the corpus. |
| Our own code | Everything specific to StarCraft is written in this repository. Third-party crates are limited to decompression and the Windows API bindings. |
| Every replay version | Classic 1.00–1.16 (PKWARE DCL), Remastered 1.18–1.20 (`reRS` + zlib) and 1.21+ (`seRS` + extensions). |

## Workspace

```
buildorderstudio/
├─ crates/rep-core/   Replay reader and build order extraction. Platform-independent.
└─ app/               Windows application: window, rendering and input.
```

`rep-core` has no Windows dependency, so it can be tested on its own and reused by other front ends
(a command-line tool, a web build) in the future.

## Dependencies

| Crate | Used for | Why not our own code |
| --- | --- | --- |
| [`miniz_oxide`](https://crates.io/crates/miniz_oxide) | zlib decompression (Remastered replays, icon atlas) | A standard, well-tested format with nothing StarCraft-specific. |
| [`explode`](https://crates.io/crates/explode) | PKWARE DCL decompression (classic replays) | Same reason. |
| [`windows`](https://crates.io/crates/windows), `windows-numerics` | Microsoft's official Rust bindings to the Win32, Direct2D and DirectWrite APIs | They are declarations of the operating system's API, not functionality. |

Both decompressors sit behind our own functions (`decompress_zlib`, `decompress_dcl` in
`decompress.rs`), so either can be replaced without touching the rest of the reader.

### External references

Two projects were used as **documentation**, never as code dependencies:

- **[BWAPI](https://github.com/bwapi/bwapi)**: unit, building, tech and upgrade data (costs, build
  times, supply, requirements) was looked up in BWAPI's sources and transcribed into `data.rs` as our
  own tables. The application does not load, link or ship any BWAPI library.
- **[screp](https://github.com/icza/screp)**: its documentation of the replay format and command table
  guided our own reader. The screp executable is only used, optionally, by
  `scripts/make-reference.ps1` to produce the reference output that the tests compare against. It is not
  part of the application.

## Reader pipeline (`rep-core`)

```
bytes ─► container ─► header ─► commands ─► build_order ─► BuildOrder
          │             │          │            │
          │             │          │            └─ heuristics, supply estimate, times
          │             │          └─ opcode length table, selective decoding
          │             └─ game info, players, names (UTF-8 / CP949 / CP1252)
          └─ format detection, compressed chunks, sections
```

| Module | Responsibility |
| --- | --- |
| `container.rs` | Detects the format (`reRS` DCL, `reRS` zlib, `seRS`), reads the compressed chunks and returns the sections. The map (CHK) is skipped without decompressing it. |
| `decompress.rs` | `decompress_zlib` and `decompress_dcl`, the only contact with the decompression crates. |
| `header.rs` | The 633-byte header: engine, frames, date, title, map, speed, game type and the 12 player slots. Long Remastered names come from the extended name table. |
| `text.rs` | Text decoding: UTF-8, CP949 (Korean) and CP1252, with StarCraft colour codes removed. |
| `commands.rs` | The length of **every** known opcode, including Remastered variants, so unneeded commands can be skipped. Only build-related commands are decoded. No allocation per command. |
| `data.rs` | Static tables of units, buildings, techs and upgrades for the three races. |
| `build_order.rs` | Turns commands into a build order, filtering what the game would have rejected (see below). |
| `tech.rs` | The tech tree (from BWAPI's requirements) and a check of a build order against it: used to correct the replay heuristics and to refuse edits that break it. |
| `lib.rs` | `parse()`, the single entry point, and the typed `Error`. The reader never panics on bad input. |

### Build order heuristics

A replay stores the players' commands, not what happened in the game. Without simulating the game, the
build order is derived from those commands and filtered with lightweight heuristics:

- full production queues;
- missing larvae;
- missing supply;
- repeated placements (command spam);
- orders cancelled later, which are kept but marked.

Supply and completion times are estimates: commands do not record deaths. They are exact in the early
game, which is what a build order is about. Time is `frame × 42 ms` (Fastest speed), and the frame is
always kept.

## Application (`app`)

| Module | Responsibility |
| --- | --- |
| `main.rs` | Entry point: language, window, graphics, command line, message loop. |
| `app.rs` | Application state (`App`) and input handling: mouse, keyboard, scrolling and zoom. |
| `window.rs` | Window creation, the window procedure, popup menus and the file and folder dialogs (`IFileOpenDialog`). |
| `shell.rs` | The window around the viewer: menu bar, activity bar, side bar with the details of the selected file, splitter, tabs, start page and status bar. |
| `explorer.rs` | The folder tree of the side bar, with one or more roots (replays folder, library): folders read when expanded, refresh, keyboard movement. |
| `bo.rs` | `.bo` build order files: reading, writing, conversion from a replay player and to a one-player build order for the viewer, and the supply worked out from the steps; variations and their anchors. |
| `study.rs` | `.bos` studies: folders (real folders inside the study's own), build orders copied into the study's folder or linked, reading and writing. |
| `database.rs` | Build order databases (a folder with `database.txt` and `builds/`): loading, checks (ids, counter links), search, the reverse counter links, saving to a local database. |
| `library.rs` | The Study and Database panels' data: the open study, the loaded databases, the rows they show, importing and exporting `.bosz`. |
| `panels.rs` | What those panels do in the window: commands, clicks, keys, the search box, downloading the official database on a background thread, the suggestion form. |
| `official.rs` | The official database on GitHub: latest release, download, SHA-256 check, installation. |
| `net.rs` | HTTPS downloads through WinHTTP (part of Windows). |
| `zip.rs`, `sha256.rs` | Zip reading and writing (over `miniz_oxide`) and SHA-256, our own code. |
| `editor.rs` | The build order editor panel: layout, painting, the text field drawn by the application (caret, selection, clipboard) and the item palette. |
| `dialog.rs` | Dialogs drawn in the middle of the window: saving a build order (what, where, name) and the players of a new build order or of the opponent added to one. |
| `saving.rs` | What those dialogs do: saving to a folder of the PC, a study folder or My database, and creating build orders with one or two players. |
| `retime.rs` | Recalculate times: the frame of each step of a hand-written build order, from the game's costs, supply, larvae and the steps' anchors. |
| `editing.rs` | The changes the editor and the Edit menu make to a `.bo` document: undo and redo, new build orders, saving and closing with unsaved changes. |
| `settings.rs` | Settings kept between sessions (`%APPDATA%\Build Order Studio\settings.ini`) and the folders used, found through `SHGetKnownFolderPath`. |
| `menu.rs` | Commands, the menus that hold them and their native popup menus (dark through `uxtheme`). |
| `layout.rs` | Card positions in both orientations, computed once per change (replay, filters, zoom, size), never per frame. |
| `view.rs` | Painting of the viewer, in its own coordinates: header, toolbar, timeline, cards and tooltip. |
| `gfx.rs` | Direct2D and DirectWrite resources, the text layout cache and painting helpers. |
| `icons.rs`, `icon_map.rs` | The embedded icon atlas and the id → slot table (generated). |
| `i18n/`, `strings.rs` | Interface languages and user-facing text (see below). |
| `theme.rs` | Colour palette. |
| `bench.rs` | The rendering benchmark mode (`--bench`). |
| `build.rs` | Writes the Windows resources (icon, version information, manifest) as a `.res` file, without `rc.exe`. |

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

- `mod.rs` defines the `Catalog` struct (one field per message), the `Lang` enum, language selection and
  `fill()`, which replaces numbered placeholders (`{0}`, `{1}`) so translations can reorder values.
- `en.rs` is the default and reference catalog; `es.rs` is Spanish.
- `strings.rs` is the API the interface uses: `s::tr().view_common` for plain messages and helpers such
  as `s::time_limit(secs)` for messages with values.

The language is chosen at startup: `--lang <code>`, then the Windows display language, then English.
Because each catalog is a `static` of the same struct, a translation that misses a message does not
compile, and a test checks that every translation keeps the placeholders of the English text. DirectWrite
falls back to system fonts for scripts that Segoe UI lacks (such as Hangul), so new languages need no
font changes.

Unit, building and upgrade names come from `rep-core` and are currently shown in English, as in the
game's English edition.

## Testing

- **Differential tests** compare the header and the full command stream with screp's reference output
  for every replay of the [corpus](CORPUS.md).
- **Invariant tests** run the build order and the layout over the whole corpus.
- **Unit tests** cover decompression, text decoding, heuristics and the translation catalogs.

## Known limitations

| Limitation | Notes |
| --- | --- |
| Supply drifts in long games | Commands do not record unit deaths; the value is shown as an estimate. |
| Heuristics can miss a rejected order | Each heuristic has its own test; edge cases are tracked through the corpus. |
| Windows only | `rep-core` is portable; only the interface is tied to Windows. |

# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Menu bar with File, Study, View, Language and Help. New, Save, Print and the study commands have
  their place and show a notice until they are implemented. The language can be changed from the menu.
- Horizontal orientation of the shared timeline (`O`), with several rows of cards per side.
- Exact moment of each order on the axis, as game time and frame: `0:50 (1197)`.
- A dashed line and a highlighted mark at every minute, and a 0:00 origin mark.
- Optional duration bars from each order to its estimated completion (`D`), and the duration in the
  order details.
- Shortcuts `Ctrl+W` (close), `F1` (list of shortcuts) and `F10` or `Alt` + letter (menus).
- A workspace in the manner of Visual Studio: activity bar, a file explorer on StarCraft's replays
  folder (found through Windows, OneDrive included, and changeable from the File menu), details of the
  selected replay with **Open in viewer** and **Open in a new window**, a resizable side bar that hides
  with `Ctrl+B`, one tab per open replay (`Ctrl+Tab`, middle click to close) and a start page with
  the recent files.
- The Open dialog says **Open in viewer** on its button and starts in the replays folder.
- A number on each card's icon tells which one of its kind the item is (the second Gateway), counting
  the starting units.
- The language, the replays folder, the side bar and the recent files are remembered between sessions
  (`%APPDATA%\BuildBase\settings.ini`).
- Design of the build order (`.bo`) and study (`.bos`) files: docs/FILE-FORMATS.md.
- **File → Save as…** (`Ctrl+Shift+S`) saves a player's build order from a replay as a `.bo` text file,
  in `Documents\BuildBase\Build orders` by default; with several players, a menu asks whose.
- `.bo` files open in a tab of their own (explorer, details, `Ctrl+O`, drop and command line), with
  their title, matchup and steps in the details panel.
- The explorer shows the library (`Documents\BuildBase`) as a second root once it exists.

### Changed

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

## [0.1.0] - 2026-12-04

First version.

### Added

- Replay reader for every version: classic up to 1.16 (PKWARE DCL), Remastered 1.18–1.20 (zlib) and
  1.21+ (`seRS`), checked against screp on a 31-replay corpus.
- Build order extraction with heuristics for full queues, missing larvae or supply, repeated
  placements and cancelled orders.
- Shared timeline and separate column views, filters, time limit, zoom and order details on hover.
- English and Spanish interface, chosen from the Windows display language or `--lang`.
- Single executable of about 750 KB with its own icon and version information.

[Unreleased]: https://github.com/cketiel/buildbase/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/cketiel/buildbase/releases/tag/v0.1.0

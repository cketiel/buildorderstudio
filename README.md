<div align="center">

<img src="assets/app-icon-preview.png" width="96" alt="BuildBase icon">

# BuildBase

**A fast, lightweight build order tool for StarCraft: Brood War and StarCraft: Remastered.**

[![CI](https://github.com/cketiel/buildbase/actions/workflows/ci.yml/badge.svg)](https://github.com/cketiel/buildbase/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platform: Windows 10/11](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6)
![Rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-orange)

**English** · [Español](README.es.md)

<img src="docs/images/screenshot-en.png" width="820" alt="BuildBase showing a PvP replay in the shared timeline view">

</div>

## Contents

- [About](#about)
- [Features](#features)
- [Getting started](#getting-started)
- [Usage](#usage)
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

BuildBase opens a StarCraft replay (`.rep`) and draws what each player built on a timeline. It is
designed above all to compare both sides of a 1v1: when each building went down, which units came out
first and when each upgrade started.

It is a native Windows application written in Rust. The replay reader, the build order extraction and
the interface are all original code in this repository.

Today BuildBase is a replay viewer. The goal is a complete workbench for build orders, the way chess
players use an opening database: save and edit build orders, organise them into studies by race, and
link each line to the professional games that played it. See the [roadmap](#roadmap).

## Features

- **Every replay version**: classic up to 1.16 (PKWARE DCL), Remastered 1.18–1.20 (zlib) and 1.21 or
  later (`seRS`).
- **Two views**: a shared timeline with one player on each side of the axis, and separate columns
  (also for games with more than two players).
- **Filters** for workers, units, buildings, research and cancelled orders, plus a time limit.
- **Order details** on hover: time and frame, estimated completion, supply, cost and source command.
- **A single executable** of about 750 KB: no installer, no runtime and no DLLs of its own.
- **Fast**: a replay on screen in under 100 ms, parsed in about half a millisecond, and smooth
  scrolling on every replay tested. See [docs/METRICS.md](docs/METRICS.md).
- **Multilingual**: English and Spanish, with more languages on the way.

## Getting started

> [!NOTE]
> Prebuilt binaries will be published on the [Releases](https://github.com/cketiel/buildbase/releases)
> page. Until then, [build it from source](#building-from-source); it takes a couple of minutes.

Requirements to run it: Windows 10 or 11, 64-bit. Nothing else needs to be installed.

## Usage

Drag a replay onto the window, press `Ctrl+O`, or use **Open with…** from File Explorer. You can also
pass the replay on the command line:

```powershell
buildbase.exe "C:\Replays\game.rep"
```

### Keyboard and mouse

| Action | Shortcut |
| --- | --- |
| Switch between the shared and separate views | `V` |
| Show or hide workers, units, buildings, research | `W`, `U`, `B`, `R` |
| Show cancelled orders | `C` |
| Time limit (4, 6, 8, 10 or 15 minutes) | `T` |
| Show or hide a player | `1`–`8` |
| Keep only that filter or player | `Ctrl` + click |
| Zoom | `Ctrl` + wheel, `+`, `-`, `0` |
| Scroll | Wheel, arrows, `Page Up`, `Page Down`, `Home`, `End` |
| Open a replay | `Ctrl+O` |

### Language

The interface follows the Windows display language when it is available and falls back to English.
To choose one explicitly:

```powershell
buildbase.exe --lang es "C:\Replays\game.rep"
```

| Code | Language |
| --- | --- |
| `en` | English (default) |
| `es` | Español |

## How it works

A replay does not store what happened in the game, only the commands each player issued. BuildBase
reads those commands and filters out the ones the game would have rejected, using lightweight
heuristics:

- full production queues;
- missing larvae;
- missing supply;
- repeated placements;
- orders cancelled later (kept, but marked).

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
git clone https://github.com/cketiel/buildbase.git
cd buildbase
cargo build --release
.\target\release\buildbase.exe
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

This is the toolset used to develop BuildBase. None of it is required beyond the build requirements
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
buildbase/
├─ crates/rep-core/   Replay reader and build order extraction (no Windows dependencies)
│  ├─ src/            container → header → commands → build_order, plus data and text
│  ├─ tests/          Comparison with screp's output over the test corpus
│  └─ examples/       Command-line tools: build, header and bench
├─ app/               Windows application: Win32 + Direct2D + DirectWrite
│  ├─ build.rs        Icon, version information and manifest embedded in the executable
│  └─ src/            app, window, layout, view, gfx, icons, i18n, strings and theme
├─ assets/            Application icon and unit icon atlas
├─ docs/              Architecture, test corpus, metrics and screenshots
├─ scripts/           Asset generation, benchmarks and screenshots (PowerShell)
└─ tests/             Test corpus, downloaded locally (not versioned)
```

The reader also ships with command-line tools that are handy for debugging:

```powershell
cargo run --release -p rep-core --example build -- tests\corpus\scr121_1v1_pvz_polypoid.rep --all
cargo run --release -p rep-core --example header -- tests\corpus\scr121_1v1_pvz_polypoid.rep
```

### Scripts

| Script | What it does |
| --- | --- |
| `scripts\fetch-corpus.ps1` | Downloads the test replays from their original sources |
| `scripts\measure.ps1` | Measures size, startup time, memory and replay parsing |
| `scripts\bench-render.ps1` | Measures frames per second while scrolling through the whole corpus |
| `scripts\capture-window.ps1` | Opens a replay and saves a screenshot of the window |
| `scripts\make-icons.ps1` | Rebuilds the icon atlas and `app/src/icon_map.rs` |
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
- [x] English and Spanish interface
- [ ] Korean interface and README
- [ ] Language selector in the interface, remembered between sessions
- [ ] Translated unit and upgrade names
- [ ] Prebuilt releases
- [ ] Save and open build orders in BuildBase's own `.bo` format
- [ ] Edit build orders, and create them from scratch
- [ ] Print view
- [ ] Studies: repertoires of build orders organised by race and matchup
- [ ] Smart replay search to build a repertoire from a set of replays
- [ ] Player search across Battle.net, ShieldBattery and Liquipedia
- [ ] Variant trees of build orders with references to professional games
- [ ] Strategy guide based on build orders

The roadmap is a direction, not a promise: items change as the design matures.

Ideas and requests are welcome in the [issues](https://github.com/cketiel/buildbase/issues).

## Contributing

Contributions are welcome: bug reports, replays that are read incorrectly, translations and code. Please
read [CONTRIBUTING.md](CONTRIBUTING.md) first; it explains the workflow, the coding conventions and how
to add a language.

## Acknowledgements

### Original code, with a few well-defined dependencies

Everything specific to StarCraft (reading the replay format, decoding commands, extracting the build
order, the timeline and the whole interface) is written from scratch in this repository. Only three
crates are used, for tasks that have nothing to do with StarCraft:

| Crate | Used for |
| --- | --- |
| [`miniz_oxide`](https://crates.io/crates/miniz_oxide) | zlib decompression (Remastered replays and the icon atlas) |
| [`explode`](https://crates.io/crates/explode) | PKWARE DCL decompression (classic replays) |
| [`windows`](https://crates.io/crates/windows) | Microsoft's official bindings to the Windows API (Win32, Direct2D, DirectWrite) |

### References

These projects were consulted as **documentation**. None of their code, libraries or executables is
part of BuildBase:

- **[BWAPI](https://github.com/bwapi/bwapi)**: reference for game data such as the costs, build times,
  supply and requirements of units, buildings, techs and upgrades. We transcribed those values into our
  own tables; BuildBase does not use BWAPI's DLLs or link to it in any way.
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

BuildBase is released under the [MIT License](LICENSE).

> [!IMPORTANT]
> StarCraft, Brood War and the icons of their units are trademarks and property of Blizzard
> Entertainment. This project is not affiliated with or endorsed by Blizzard Entertainment.

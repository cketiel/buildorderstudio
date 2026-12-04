# Performance metrics

Figures for version 0.1.0, measured on 2026-12-04 on the development machine (Windows 11 Pro 22631) with the
executable from `cargo build --release`. Each table names the script that reproduces it.

## Summary against the targets

| Measure | Target | Result |
| --- | --- | --- |
| Executable size | under 1 MB | **751 KB** (769,024 bytes), everything included |
| Startup with a replay (window drawn) | under 100 ms | **73 ms** median (69–81) |
| Startup without a replay | under 100 ms | **54 ms** median (50–73) |
| Smoothness in both views, whole corpus | 60 fps or more | **78 fps on the worst frame**; 260–490 fps on average in 1v1 games |
| Parsing a replay (from bytes to build order) | as fast as possible | **0.55 ms** on average over 30 replays |
| Memory with a long replay open | low | **42 MB** working set, **30 MB** private |

## Executable size

A single file, with no installer and no DLLs of its own. It contains:

| Part | Approximate size |
| --- | --- |
| Atlas of 162 icons (64 px, grey and alpha planes compressed with deflate) | 398 KB |
| Application icon (8 sizes, PNG) | 14 KB |
| Code: reader, heuristics, interface, translations and Direct2D | ~335 KB |

## Startup

`scripts\measure.ps1` launches the application 15 times and measures the time from process start to
the first presented frame (environment variable `BO_STARTUP_LOG`). The replay used is the longest in the
corpus: 37 minutes and 483 items.

| Case | Median | Minimum | Maximum |
| --- | --- | --- | --- |
| No replay | 54 ms | 50 ms | 73 ms |
| With a replay | 73 ms | 69 ms | 81 ms |

Typical breakdown with a replay:

| Step | Time |
| --- | --- |
| Window | 7 ms |
| DirectWrite and fonts | 6 ms |
| Replay parsing | 1–2 ms |
| `ShowWindow` | ~20 ms |
| Swap chain surface | ~5 ms |
| First frame (font and glyph loading) | ~30 ms |

The Direct3D device (WARP) and the icon atlas are prepared on another thread, in parallel.

## Smoothness

`scripts\bench-render.ps1` scrolls every replay of the corpus from top to bottom in both views, with a
highlighted card and its tooltip open, without waiting for the monitor. Each frame scrolls 1/6 of the
screen, far more abruptly than a mouse wheel.

| Replays | Mean per frame | Worst frame |
| --- | --- | --- |
| 1v1 | 2.0–3.9 ms | 10.7 ms |
| 3v3 and 6 players (six columns) | 5.9–6.5 ms | 12.8 ms |

Everything is drawn with WARP, Direct3D's CPU rasterizer. Creating a GPU device costs about 170 ms on
this machine, and this interface does not need the GPU. `BO_GPU=1` forces the GPU for comparison.

## Replay parsing

`cargo run --release -p rep-core --example bench`: each replay is parsed 200 times, already in memory.

| Measure | Result |
| --- | --- |
| Mean of the 30 valid replays of the corpus | 0.55 ms |
| Reference replay (`scr121_1v1_pvp_reference_krasnov`, 1.21) | ~0.45 ms |

## Memory

Measured 800 ms after launch, with `scripts\measure.ps1`.

| Case | Working set | Private |
| --- | --- | --- |
| No replay | 34 MB | 18 MB |
| With the longest replay | 42 MB | 30 MB |

Almost all of it belongs to Direct2D and WARP: window buffers, the glyph cache and system DLLs. The text
laid out in advance adds about 1 MB. The decompressed atlas is dropped once its bitmap exists (2.8 MB
less).

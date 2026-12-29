//! Rendering benchmark: `buildorderstudio.exe --bench <report.tsv> <replays...>`.
//!
//! Scrolls each replay from start to end in every view (common vertical,
//! common horizontal and separate) and plays it on the big map, with a card
//! highlighted and its tooltip open, without waiting for the monitor, and
//! writes the frame times as tab-separated values. `scripts/bench-render.ps1`
//! runs it over the whole corpus.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use crate::app::{App, with_app};
use crate::ui::layout::{Orientation, ViewMode};
use crate::ui::view;

/// Report column names.
const COLUMNS: &str = "replay\tview\tframes\tavg_ms\tmax_ms\tfps\tfirst_ms\tdraw_calls_ms\tend_draw_ms\tpresent_ms\n";

/// Frames of the map measured, from the start of the game to its end.
const MAP_FRAMES: u16 = 60;
/// How long the game's graphics are waited for.
const ART_WAIT: Duration = Duration::from_secs(8);

/// Plays the game on the big map from start to end, with the game's graphics when they are installed.
fn bench_map(app: &mut App, path: &str) -> Option<(String, f64)> {
    app.show_map(false);
    let end = app.scene.as_ref()?.end;
    let asked = Instant::now();
    while !app.art.is_ready() && asked.elapsed() < ART_WAIT {
        std::thread::sleep(Duration::from_millis(20));
        app.art.receive();
    }
    let first = Instant::now();
    app.render(0);
    let first = first.elapsed().as_secs_f64() * 1000.0;
    let (mut worst, mut prof) = (0.0f64, [0.0f64; 3]);
    let started = Instant::now();
    for i in 0..MAP_FRAMES {
        app.seek(end as f32 * f32::from(i) / f32::from(MAP_FRAMES));
        let frame = Instant::now();
        app.render(0);
        worst = worst.max(frame.elapsed().as_secs_f64() * 1000.0);
        for (sum, part) in prof.iter_mut().zip(app.prof) {
            *sum += part;
        }
    }
    let n = f64::from(MAP_FRAMES);
    let average = started.elapsed().as_secs_f64() * 1000.0 / n;
    let name = std::path::Path::new(path).file_name().map_or_else(|| path.to_owned(), |n| n.to_string_lossy().into_owned());
    let line = format!(
        "{name}\tmap\t{MAP_FRAMES}\t{average:.2}\t{worst:.2}\t{:.0}\t{first:.1}\t{:.2}\t{:.2}\t{:.2}\n",
        1000.0 / average,
        prof[0] / n,
        prof[1] / n,
        prof[2] / n
    );
    Some((line, 1000.0 / worst))
}

/// Runs the benchmark and writes the report to `out`.
pub(crate) fn run(out: &str, files: &[String]) {
    let mut report = String::from(COLUMNS);
    let mut worst_fps = f64::MAX;
    for path in files {
        let opened = with_app(|app| {
            app.open(path);
            app.doc().is_some()
        });
        if opened != Some(true) {
            let _ = writeln!(report, "{path}\terror");
            continue;
        }
        let views = [
            (ViewMode::Common, Orientation::Vertical),
            (ViewMode::Common, Orientation::Horizontal),
            (ViewMode::Separate, Orientation::Vertical),
        ];
        for (mode, orientation) in views {
            if let Some((line, fps)) = with_app(|app| {
                app.options.mode = mode;
                app.options.orientation = orientation;
                app.relayout();
                app.finish_prewarm();
                let (w, h) = app.viewer_size();
                let v = app.viewer_rect();
                let max = app.max_scroll();
                let step = (view::viewport_len(&app.layout, w, h) / 6.0).max(1.0);

                // The first frame of each view loads fonts and glyphs: timed apart.
                let t_first = Instant::now();
                app.scroll_to(0.0, false);
                app.render(0);
                let first = t_first.elapsed().as_secs_f64() * 1000.0;

                let mut frames = 0u32;
                let mut worst = 0.0f64;
                let mut prof = [0.0f64; 3];
                let t = Instant::now();
                let mut s = 0.0;
                loop {
                    app.scroll_to(s, false);
                    // Pointer over a card of the second player: highlighted card and visible tooltip.
                    app.mouse = match app.layout.cards.iter().find(|c| c.side != crate::ui::layout::Side::First) {
                        Some(c) if app.layout.horizontal => (v.left + w * 0.5, v.top + c.y + view::HEADER_H + 20.0),
                        _ => (v.left + w * 0.75, v.top + view::HEADER_H + 120.0),
                    };
                    app.update_hover();
                    let tf = Instant::now();
                    app.render(0);
                    worst = worst.max(tf.elapsed().as_secs_f64() * 1000.0);
                    frames += 1;
                    for (a, b) in prof.iter_mut().zip(app.prof) {
                        *a += b;
                    }
                    if s >= max {
                        break;
                    }
                    s = (s + step).min(max);
                }

                let n = f64::from(frames);
                let avg = t.elapsed().as_secs_f64() * 1000.0 / n;
                let name = std::path::Path::new(path).file_name().map_or(path.clone(), |n| n.to_string_lossy().into_owned());
                let view = match (app.layout.mode, app.layout.horizontal) {
                    (ViewMode::Common, false) => "common",
                    (ViewMode::Common, true) => "horizontal",
                    _ => "separate",
                };
                let line = format!(
                    "{name}\t{view}\t{frames}\t{avg:.2}\t{worst:.2}\t{:.0}\t{first:.1}\t{:.2}\t{:.2}\t{:.2}\n",
                    1000.0 / avg,
                    prof[0] / n,
                    prof[1] / n,
                    prof[2] / n
                );
                (line, 1000.0 / worst)
            }) {
                report += &line;
                worst_fps = worst_fps.min(fps);
            }
        }
        if let Some((line, fps)) = with_app(|app| bench_map(app, path)).flatten() {
            report += &line;
            worst_fps = worst_fps.min(fps);
        }
        with_app(super::app::App::close);
    }
    let _ = writeln!(report, "worst frame: {worst_fps:.0} fps");
    let _ = std::fs::write(out, report);
}

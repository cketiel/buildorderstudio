//! Rendering benchmark: `buildbase.exe --bench <report.tsv> <replays...>`.
//!
//! Scrolls each replay from top to bottom in both views, with a card
//! highlighted and its tooltip open, without waiting for the monitor, and
//! writes the frame times as tab-separated values. `scripts/bench-render.ps1`
//! runs it over the whole corpus.

use std::time::Instant;

use crate::app::with_app;
use crate::layout::ViewMode;
use crate::view;

/// Report column names.
const COLUMNS: &str = "replay\tview\tframes\tavg_ms\tmax_ms\tfps\tfirst_ms\tdraw_calls_ms\tend_draw_ms\tpresent_ms\n";

/// Runs the benchmark and writes the report to `out`.
pub fn run(out: &str, files: &[String]) {
    let mut report = String::from(COLUMNS);
    let mut worst_fps = f64::MAX;
    for path in files {
        let opened = with_app(|app| {
            app.open(path);
            app.doc.is_some()
        });
        if opened != Some(true) {
            report += &format!("{path}\terror\n");
            continue;
        }
        for mode in [ViewMode::Common, ViewMode::Separate] {
            if let Some((line, fps)) = with_app(|app| {
                app.options.mode = mode;
                app.relayout();
                app.finish_prewarm();
                let (w, h) = app.logical_size();
                let max = app.max_scroll(h);
                let step = (view::viewport_height(h) / 6.0).max(1.0);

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
                    // Pointer over the right column: highlighted card and visible tooltip.
                    app.mouse = (w * 0.75, view::HEADER_H + 120.0);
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

                let n = frames as f64;
                let avg = t.elapsed().as_secs_f64() * 1000.0 / n;
                let name = std::path::Path::new(path).file_name().map_or(path.clone(), |n| n.to_string_lossy().into_owned());
                let view = if app.layout.mode == ViewMode::Common { "common" } else { "separate" };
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
    }
    report += &format!("worst frame: {worst_fps:.0} fps\n");
    let _ = std::fs::write(out, report);
}

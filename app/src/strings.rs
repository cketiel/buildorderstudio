//! User-facing text in the active language.
//!
//! The interface code never holds literal text: plain messages come from
//! [`tr`] (`s::tr().view_common`) and messages with values from the helpers
//! below, which fill the catalog's placeholders. The catalogs themselves live
//! in [`crate::i18n`].

use rep_core::build_order::Source;
use rep_core::{Codec, Error};

use crate::i18n::{self, Catalog, fill};

/// Application name, shown in the window title and message boxes. Not translated.
pub const APP_NAME: &str = "BuildBase";

/// Separator between status bar items. Language-neutral.
pub const SEP: &str = "   ·   ";

/// Message catalog of the active language.
pub fn tr() -> &'static Catalog {
    i18n::active().catalog()
}

/// Window title while a replay is open.
pub fn window_title(file_name: &str) -> String {
    format!("{file_name} — {APP_NAME}")
}

/// Game time as `m:ss`.
fn minutes(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

// --- Toolbar ------------------------------------------------------------------

/// Time limit button, in game seconds (0 = no limit).
pub fn time_limit(seconds: u32) -> String {
    if seconds == 0 { tr().time_limit_none.to_owned() } else { fill(tr().time_limit, &[&minutes(seconds)]) }
}

/// Zoom level button.
pub fn zoom(zoom: f32) -> String {
    fill(tr().zoom, &[&format!("{:.0}", zoom * 100.0)])
}

// --- Map and cards ------------------------------------------------------------

/// Marker on the axis where a player left the game.
pub fn player_left(clock: &str) -> String {
    fill(tr().player_left, &[&clock])
}

/// Card detail line in narrow columns. Language-neutral.
pub fn card_detail_short(clock: &str, supply: u16, cap: u16) -> String {
    format!("{clock}  ·  {supply}/{cap}")
}

/// Card detail line.
pub fn card_detail(clock: &str, supply: u16, cap: u16) -> String {
    fill(tr().card_detail, &[&clock, &supply, &cap])
}

/// Card detail line of a cancelled order.
pub fn card_cancelled(clock: &str) -> String {
    fill(tr().card_cancelled, &[&clock])
}

// --- Tooltip ------------------------------------------------------------------

/// Tooltip title of an upgrade with a level.
pub fn upgrade_level(name: &str, level: u8) -> String {
    fill(tr().upgrade_level, &[&name, &level])
}

/// Order time and frame.
pub fn order_time(clock: &str, frame: u32) -> String {
    fill(tr().order_time, &[&clock, &frame])
}

/// Estimated completion time. Language-neutral.
pub fn done_time(clock: &str) -> String {
    format!("≈ {clock}")
}

/// Cost in minerals and, if any, gas.
pub fn cost(minerals: u16, gas: u16) -> String {
    if gas > 0 { fill(tr().cost_minerals_gas, &[&minerals, &gas]) } else { fill(tr().cost_minerals, &[&minerals]) }
}

/// Name of the command that produced an event.
pub fn source(s: Source) -> &'static str {
    let t = tr();
    match s {
        Source::Build => t.source_build,
        Source::Train => t.source_train,
        Source::UnitMorph => t.source_unit_morph,
        Source::BuildingMorph => t.source_building_morph,
        Source::Research => t.source_research,
        Source::Merge => t.source_merge,
    }
}

// --- Status bar ---------------------------------------------------------------

/// Number of cards shown.
pub fn element_count(n: usize) -> String {
    fill(if n == 1 { tr().items_one } else { tr().items_other }, &[&n])
}

/// Hint for games that are not 1v1.
pub fn hint_not_1v1(players: usize) -> String {
    fill(tr().hint_not_1v1, &[&players])
}

/// Last frame's drawing time.
pub fn draw_time(ms: f64) -> String {
    fill(tr().draw_time, &[&format!("{ms:.1}")])
}

/// Replay parse time.
pub fn parse_time(ms: f64) -> String {
    fill(tr().parse_time, &[&format!("{ms:.2}")])
}

/// Time from process start to the first presented frame.
pub fn startup_time(ms: f64) -> String {
    fill(tr().startup_time, &[&format!("{ms:.0}")])
}

// --- Files and errors ---------------------------------------------------------

/// Message for a file that could not be read from disk.
pub fn read_error(e: &std::io::Error) -> String {
    use std::io::ErrorKind;
    match e.kind() {
        ErrorKind::NotFound => tr().read_not_found.to_owned(),
        ErrorKind::PermissionDenied => tr().read_denied.to_owned(),
        _ => fill(tr().read_other, &[e]),
    }
}

/// Message for a replay the reader rejected.
pub fn parse_error(e: &Error) -> String {
    let t = tr();
    let reason = match e {
        Error::Truncated => t.parse_truncated,
        Error::UnknownFormat => t.parse_unknown_format,
        Error::Decompress(Codec::Dcl) => t.parse_dcl,
        Error::Decompress(Codec::Zlib) => t.parse_zlib,
        Error::Malformed(_) => t.parse_malformed,
    };
    fill(t.parse_error, &[&reason])
}

/// Error prefixed with the file it refers to. Language-neutral.
pub fn file_error(file_name: &str, message: &str) -> String {
    format!("{file_name}: {message}")
}

/// Message box shown when the window cannot be created.
pub fn startup_error(e: &dyn std::fmt::Display) -> String {
    fill(tr().startup_error, &[&APP_NAME, e])
}

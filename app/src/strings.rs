//! User-facing text in the active language.
//!
//! The interface code never holds literal text: plain messages come from
//! [`tr`] (`s::tr().view_common`) and messages with values from the helpers
//! below, which fill the catalog's placeholders. The catalogs themselves live
//! in [`crate::i18n`].

use replay::build_order::Source;
use replay::{Codec, Error};

use buildorder::{bo, corrections};

use crate::i18n::{self, Catalog, fill};

/// Application name, shown in the window title and message boxes. Not translated.
pub const APP_NAME: &str = "Build Order Studio";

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

/// Mark beside a step: unit `name` number `n` entered the queue at `time`.
pub fn mark_queued(n: u16, name: &str, time: &str) -> String {
    fill(tr().mark_queued, &[&n.to_string(), &name, &time])
}

/// Name of an item on screen: the game's English name, except the scouting
/// step, which is named in the interface language.
pub fn item_label(item: replay::build_order::Item, level: u8) -> String {
    if item == replay::build_order::Item::Scout { tr().scout_step.to_owned() } else { buildorder::bo::item_name(item, level) }
}

/// Mark beside a building: when it was clicked, and the frame.
pub fn mark_click(time: &str, frame: u32) -> String {
    fill(tr().mark_click, &[&time, &frame])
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

/// Card detail line.
pub fn card_detail(clock: &str, supply: u16, cap: u16) -> String {
    fill(tr().card_detail, &[&clock, &supply, &cap])
}

/// Card detail line of a cancelled order.
pub fn card_cancelled(clock: &str) -> String {
    fill(tr().card_cancelled, &[&clock])
}

/// Card detail line of a lost item: ordered at `clock`, gone by `gone`.
pub fn card_lost(clock: &str, gone: &str) -> String {
    fill(tr().card_lost, &[&clock, &gone])
}

/// Tooltip status of a cancelled order.
pub fn tip_cancelled_at(clock: &str) -> String {
    fill(tr().tip_cancelled_at, &[&clock])
}

/// Tooltip status of a lost item.
pub fn tip_lost(clock: &str) -> String {
    fill(tr().tip_lost, &[&clock])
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
        Source::Scout => t.scout_step,
    }
}

/// Time an item takes, as `m:ss`. Language-neutral.
pub fn duration(seconds: u32) -> String {
    minutes(seconds)
}

/// Exact moment of an order on the axis: game time and frame. Language-neutral.
pub fn exact_time(clock: &str, frame: u32) -> (String, String) {
    (clock.to_owned(), format!("({frame})"))
}

// --- Menus and dialogs --------------------------------------------------------

/// The About command, with the application name.
pub fn about_command() -> String {
    fill(tr().cmd_about, &[&APP_NAME])
}

/// Notice for a command that is not ready yet.
pub fn not_available(command: &str) -> String {
    fill(tr().not_available, &[&command])
}

/// Text of the About box.
pub fn about_text() -> String {
    fill(tr().about_text, &[&APP_NAME, &env!("CARGO_PKG_VERSION")])
}

// --- Explorer -----------------------------------------------------------------

/// The explorer's root folder does not exist.
pub fn explorer_missing(path: &str) -> String {
    fill(tr().explorer_missing, &[&path])
}

/// Number of entries of a folder.
pub fn folder_count(n: usize) -> String {
    fill(tr().folder_count, &[&n])
}

/// Players of a replay beyond those listed.
pub fn more_players(n: usize) -> String {
    fill(tr().more_players, &[&n])
}

/// Matchup and length of a replay, as the explorer's details show them.
/// Language-neutral.
pub fn replay_summary(matchup: &str, length: &str) -> String {
    format!("{matchup}  ·  {length}")
}

/// A moment (seconds since the Unix epoch) as a short local date and time,
/// written the way the interface language does.
pub fn local_date(unix: u64) -> String {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::Globalization::{DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    use windows::core::HSTRING;
    // FILETIME counts 100 ns intervals since 1601.
    let ticks = (unix + 11_644_473_600) * 10_000_000;
    let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let locale = HSTRING::from(i18n::active().locale());
    unsafe {
        let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        if FileTimeToSystemTime(&ft, &mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_err() {
            return String::new();
        }
        let mut date = [0u16; 64];
        let mut time = [0u16; 64];
        let dn = GetDateFormatEx(&locale, DATE_SHORTDATE, Some(&local), None, Some(&mut date), None).max(1) as usize - 1;
        let tn = GetTimeFormatEx(&locale, TIME_NOSECONDS, Some(&local), None, Some(&mut time)).max(1) as usize - 1;
        format!("{}  {}", String::from_utf16_lossy(&date[..dn]), String::from_utf16_lossy(&time[..tn]))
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

/// Notice after saving a file.
pub fn saved(file_name: &str) -> String {
    fill(tr().saved, &[&file_name])
}

/// A file that could not be saved.
pub fn save_error(file_name: &str, e: &std::io::Error) -> String {
    fill(tr().save_error, &[&file_name, e])
}

/// Why a `.bo` file could not be read.
pub fn bo_error(e: &buildorder::bo::Error) -> String {
    use buildorder::bo::Error;
    let t = tr();
    match e {
        Error::NotBuildOrder => t.bo_not_bo.to_owned(),
        Error::NewerVersion(v) => fill(t.bo_newer, &[v]),
        Error::BadStep(line) => fill(t.bo_bad_step, &[line]),
        Error::UnknownItem(line, name) => fill(t.bo_unknown_item, &[line, name]),
    }
}

/// Number of steps of a build order.
pub fn bo_steps(n: usize) -> String {
    fill(tr().bo_steps, &[&n])
}

/// Heading of the selected step in the editor.
pub fn editor_step(n: usize, total: usize) -> String {
    fill(tr().editor_step, &[&n, &total])
}

/// Question before closing a changed build order.
pub fn save_changes(file_name: &str) -> String {
    fill(tr().save_changes, &[&file_name])
}

// --- Build order origin and checks ---------------------------------------------

/// Editor warning: the supply the steps give, as "used/available".
pub fn supply_differs(supply: &str) -> String {
    fill(tr().supply_differs, &[&supply])
}

/// Why an order breaks the tech tree. `item` and `need` are game names,
/// `clock` the order's time.
pub fn tech_problem(item: &str, missing: replay::tech::Missing, clock: &str) -> String {
    use replay::tech::Missing;
    let unit = |id: u16| replay::data::unit(id).map_or("?", |d| d.name);
    let t = tr();
    match missing {
        Missing::Unit(id) => fill(t.needs_unit, &[&item, &unit(id), &clock]),
        Missing::Tech(id) => fill(t.needs_tech, &[&item, &replay::data::tech(id).map_or("?", |d| d.name), &clock]),
        Missing::Source(id, 1) => fill(t.needs_source, &[&item, &unit(id)]),
        Missing::Source(id, n) => fill(t.needs_sources, &[&item, &unit(id), &n]),
        Missing::Parent(id) => fill(t.needs_parent, &[&item, &unit(id)]),
        Missing::Level(l) => fill(t.needs_level, &[&item, &l]),
    }
}

/// Notice of an edit that was not made.
pub fn edit_blocked(why: &str) -> String {
    fill(tr().edit_blocked, &[&why])
}

/// What an item still needs, as a noun phrase ("Cybernetics Core").
pub fn need(missing: replay::tech::Missing) -> String {
    use replay::tech::Missing;
    let unit = |id: u16| replay::data::unit(id).map_or("?", |d| d.name);
    let t = tr();
    match missing {
        Missing::Unit(id) => unit(id).to_owned(),
        Missing::Tech(id) => fill(t.need_tech, &[&replay::data::tech(id).map_or("?", |d| d.name)]),
        Missing::Source(id, 1) => fill(t.need_source, &[&unit(id)]),
        Missing::Source(id, n) => fill(t.need_sources, &[&unit(id), &n]),
        Missing::Parent(id) => fill(t.need_parent, &[&unit(id)]),
        Missing::Level(l) => fill(t.need_level, &[&l]),
    }
}

/// The two lines that say whether an item of the palette can be ordered,
/// why not, and how to make it possible.
pub fn availability(item: &str, a: replay::tech::Availability, at: &str) -> (String, String) {
    use replay::tech::Availability;
    let t = tr();
    match a {
        Availability::Ready => (fill(t.avail_ready, &[&item, &at]), t.avail_ready_how.to_owned()),
        Availability::Wait { missing, at: ready } => {
            let when = buildorder::bo::clock(ready);
            (fill(t.avail_wait, &[&item, &need(missing), &when]), fill(t.avail_wait_how, &[&when]))
        }
        Availability::Locked(missing) => {
            let n = need(missing);
            (fill(t.avail_locked, &[&item, &n]), fill(t.avail_locked_how, &[&n]))
        }
    }
}

pub fn added_at(item: &str, clock: &str) -> String {
    fill(tr().added_at, &[&item, &clock])
}

pub fn player_n(n: usize) -> String {
    fill(tr().player_n, &[&n])
}

pub fn save_study(title: &str) -> String {
    fill(tr().save_study, &[&title])
}

pub fn save_mine_sub(matchup: &str) -> String {
    fill(tr().save_mine_sub, &[&matchup])
}

pub fn saved_in_study(what: &str) -> String {
    fill(tr().saved_in_study, &[&what])
}

/// Card detail line of an order that did not go through.
pub fn card_failed(clock: &str, reason: &str) -> String {
    fill(tr().card_failed, &[&clock, &reason])
}

/// Badge of repeated identical attempts.
pub fn repeats(n: usize) -> String {
    fill(tr().repeats, &[&n])
}

// --- Studies and databases ------------------------------------------------------

pub fn study_opened(name: &str) -> String {
    fill(tr().study_opened_msg, &[&name])
}

/// A build order added to the study, in a folder (empty = the study's root).
pub fn added_to_study(name: &str, folder: &str) -> String {
    if folder.is_empty() { fill(tr().added_to_study_root, &[&name]) } else { fill(tr().added_to_study_msg, &[&name, &folder]) }
}

pub fn removed_from_study(name: &str) -> String {
    fill(tr().removed_from_study_msg, &[&name])
}

pub fn study_exported(file: &str, files: usize) -> String {
    fill(tr().study_exported_msg, &[&file, &files])
}

pub fn study_summary(race: &str, build_orders: usize, folders: usize) -> String {
    let race = if race.is_empty() { tr().cmd_study_any_race.replace('&', "") } else { race.to_owned() };
    fill(tr().study_summary_msg, &[&race, &build_orders, &folders])
}

pub fn study_error(e: &buildorder::study::Error) -> String {
    use buildorder::study::Error;
    let t = tr();
    match e {
        Error::NotStudy => t.study_not_study.to_owned(),
        Error::NewerVersion(v) => fill(t.study_newer, &[v]),
        Error::BadLine(l) => fill(t.study_bad_line, &[l]),
    }
}

pub fn db_official_summary(version: &str, n: usize) -> String {
    fill(tr().db_official_summary_msg, &[&version, &n])
}

pub fn db_added(id: &str) -> String {
    fill(tr().db_added_msg, &[&id])
}

pub fn db_up_to_date(version: &str) -> String {
    fill(tr().db_up_to_date_msg, &[&version])
}

pub fn db_installed(version: &str, n: usize) -> String {
    fill(tr().db_installed_msg, &[&version, &n])
}

pub fn db_download_error(e: &str) -> String {
    fill(tr().db_download_error_msg, &[&e])
}

/// A correction suggestion in one line of text, in the interface language.
pub fn describe_suggestion(s: &corrections::Suggestion, steps: &[bo::Step]) -> String {
    let t = tr();
    let fill = support::text::fill;
    let item = |step: usize| steps.get(step - 1).map_or(String::new(), |st| bo::item_name(st.item, st.level));
    let what = match &s.kind {
        corrections::Kind::Time { step, frame, median, supply_x2 } => {
            fill(t.sug_time, &[step, &item(*step), &bo::clock(*frame), &bo::clock(*median), &(supply_x2 / 2)])
        }
        corrections::Kind::Add { item, nth, median } => fill(t.sug_add, &[item, nth, &bo::clock(*median)]),
        corrections::Kind::Rare { step } => fill(t.sug_rare, &[step, &item(*step)]),
        corrections::Kind::Swap { first, second } => fill(t.sug_swap, &[first, &item(*first), second, &item(*second)]),
        corrections::Kind::Branch { step, item: other, .. } => fill(t.sug_branch, &[step, &item(*step), other]),
    };
    format!("{what} [{}]", fill(t.sug_evidence, &[&s.replays.len(), &s.total]))
}

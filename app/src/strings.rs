//! User-facing text in the active language.
//!
//! The interface code never holds literal text: plain messages come from
//! [`tr`] (`s::tr().view_common`) and messages with values from the helpers
//! below, which fill the catalog's placeholders. The catalogs themselves live
//! in [`crate::i18n`].

use replay::build_order::Source;
use replay::ids::UnitType;
use replay::{Codec, Error};

use buildorder::{bo, corrections};

use crate::i18n::{self, Catalog, fill};

/// Application name, shown in the window title and message boxes. Not translated.
pub(crate) const APP_NAME: &str = "Build Order Studio";

/// Separator between status bar items. Language-neutral.
pub(crate) const SEP: &str = "   ·   ";

/// Message catalog of the active language.
pub(crate) fn tr() -> &'static Catalog {
    i18n::active().catalog()
}

/// Window title while a replay is open.
pub(crate) fn window_title(file_name: &str) -> String {
    format!("{file_name} — {APP_NAME}")
}

/// A number with some decimals, with the decimal mark of the interface language.
pub(crate) fn decimal(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    if i18n::active().locale().starts_with("es") { text.replace('.', ",") } else { text }
}

/// Game time as `m:ss`.
fn minutes(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// A moment of the game with its frame: `1:20 (1905)`.
pub(crate) fn moment(frame: u32) -> String {
    format!("{} ({frame})", crate::ui::view::clock(frame))
}

/// How long some frames last at Fastest, to the tenth of a second: `39.9 s`, or `2:50.1` from a minute on.
pub(crate) fn trip_seconds(frames: u32) -> String {
    let seconds = replay::build_order::frame_to_ms(frames) as f64 / 1000.0;
    let tenths = (seconds * 10.0).round();
    if tenths < 600.0 {
        return format!("{} s", decimal(tenths / 10.0, 1));
    }
    let minutes = (tenths / 600.0).floor();
    let rest = decimal((tenths - minutes * 600.0) / 10.0, 1);
    format!("{minutes}:{rest:0>4}")
}

/// How long a trip takes, with its frames: two trips can last the same tenths and not the same frames.
pub(crate) fn trip_time(frames: u32) -> String {
    format!("{} ({frames})", trip_seconds(frames))
}

// --- Toolbar ------------------------------------------------------------------

/// Time limit button, in game seconds (0 = no limit).
pub(crate) fn time_limit(seconds: u32) -> String {
    if seconds == 0 { tr().time_limit_none.to_owned() } else { fill(tr().time_limit, &[&minutes(seconds)]) }
}

/// Mark beside a step: unit `name` number `n` entered the queue at `time`.
pub(crate) fn mark_queued(n: u16, name: &str, time: &str) -> String {
    fill(tr().mark_queued, &[&n.to_string(), &name, &time])
}

/// Name of an item on screen: the game's English name, except the scouting
/// step, which is named in the interface language.
pub(crate) fn item_label(item: replay::build_order::Item, level: u8) -> String {
    if item == replay::build_order::Item::Scout { tr().scout_step.to_owned() } else { buildorder::bo::item_name(item, level) }
}

/// Mark beside a building: when it was clicked, and the frame.
pub(crate) fn mark_click(time: &str, frame: u32) -> String {
    fill(tr().mark_click, &[&time, &frame])
}

/// Zoom level button.
pub(crate) fn zoom(zoom: f32) -> String {
    fill(tr().zoom, &[&format!("{:.0}", zoom * 100.0)])
}

// --- Map and cards ------------------------------------------------------------

/// Marker on the axis where a player left the game.
pub(crate) fn player_left(clock: &str) -> String {
    fill(tr().player_left, &[&clock])
}

/// Card detail line.
pub(crate) fn card_detail(clock: &str, supply: u16, cap: u16) -> String {
    fill(tr().card_detail, &[&clock, &supply, &cap])
}

/// Card detail line of a cancelled order.
pub(crate) fn card_cancelled(clock: &str) -> String {
    fill(tr().card_cancelled, &[&clock])
}

/// Card detail line of a lost item: ordered at `clock`, gone by `gone`.
pub(crate) fn card_lost(clock: &str, gone: &str) -> String {
    fill(tr().card_lost, &[&clock, &gone])
}

/// Tooltip status of a cancelled order.
pub(crate) fn tip_cancelled_at(clock: &str) -> String {
    fill(tr().tip_cancelled_at, &[&clock])
}

/// Tooltip status of a lost item.
pub(crate) fn tip_lost(clock: &str) -> String {
    fill(tr().tip_lost, &[&clock])
}

// --- Tooltip ------------------------------------------------------------------

/// Tooltip title of an upgrade with a level.
pub(crate) fn upgrade_level(name: &str, level: u8) -> String {
    fill(tr().upgrade_level, &[&name, &level])
}

/// Order time and frame.
pub(crate) fn order_time(clock: &str, frame: u32) -> String {
    fill(tr().order_time, &[&clock, &frame])
}

/// Estimated completion time. Language-neutral.
pub(crate) fn done_time(clock: &str) -> String {
    format!("≈ {clock}")
}

/// Cost in minerals and, if any, gas.
pub(crate) fn cost(minerals: u16, gas: u16) -> String {
    if gas > 0 { fill(tr().cost_minerals_gas, &[&minerals, &gas]) } else { fill(tr().cost_minerals, &[&minerals]) }
}

/// Name of the command that produced an event.
pub(crate) fn source(s: Source) -> &'static str {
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

/// Exact moment of an order on the axis: game time and frame. Language-neutral.
pub(crate) fn exact_time(clock: &str, frame: u32) -> (String, String) {
    (clock.to_owned(), format!("({frame})"))
}

// --- Menus and dialogs --------------------------------------------------------

/// The About command, with the application name.
pub(crate) fn about_command() -> String {
    fill(tr().cmd_about, &[&APP_NAME])
}

/// Notice for a command that is not ready yet.
pub(crate) fn not_available(command: &str) -> String {
    fill(tr().not_available, &[&command])
}

// --- Explorer -----------------------------------------------------------------

/// The explorer's root folder does not exist.
pub(crate) fn explorer_missing(path: &str) -> String {
    fill(tr().explorer_missing, &[&path])
}

/// Number of entries of a folder.
pub(crate) fn folder_count(n: usize) -> String {
    fill(tr().folder_count, &[&n])
}

/// Players of a replay beyond those listed.
pub(crate) fn more_players(n: usize) -> String {
    fill(tr().more_players, &[&n])
}

/// Matchup and length of a replay, as the explorer's details show them.
/// Language-neutral.
pub(crate) fn replay_summary(matchup: &str, length: &str) -> String {
    format!("{matchup}  ·  {length}")
}

/// A moment (seconds since the Unix epoch) in the time of the PC.
fn local_time(unix: u64) -> Option<windows::Win32::Foundation::SYSTEMTIME> {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    // FILETIME counts 100 ns intervals since 1601.
    let ticks = (unix + 11_644_473_600) * 10_000_000;
    let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: the structures are locals and outlive the calls that fill them.
    unsafe {
        FileTimeToSystemTime(&raw const ft, &raw mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &raw const utc, &raw mut local).ok()?;
    }
    Some(local)
}

/// A moment (seconds since the Unix epoch) for the name of a file: `2026-12-28 2015`.
pub(crate) fn file_date(unix: u64) -> String {
    local_time(unix).map_or_else(String::new, |t| format!("{}-{:02}-{:02} {:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute))
}

/// A moment (seconds since the Unix epoch) for a column of a table: `27 dic, 22:50`, with the year when it is not
/// this one.
pub(crate) fn table_date(unix: u64) -> String {
    use windows::Win32::Globalization::{ENUM_DATE_FORMATS_FLAGS, GetDateFormatEx};
    use windows::core::HSTRING;
    let Some(local) = local_time(unix) else { return String::new() };
    let now = std::time::UNIX_EPOCH.elapsed().ok().and_then(|now| local_time(now.as_secs()));
    let is_this_year = now.is_some_and(|now| now.wYear == local.wYear);
    let picture = HSTRING::from(if is_this_year { tr().date_picture } else { tr().date_picture_year });
    let mut day = [0u16; 64];
    // SAFETY: the structures are locals and outlive the call.
    let length = unsafe {
        let locale = HSTRING::from(i18n::active().locale());
        GetDateFormatEx(&locale, ENUM_DATE_FORMATS_FLAGS(0), Some(&raw const local), &picture, Some(&mut day), None)
    };
    // Some languages end the short names of the months with a dot.
    let day = String::from_utf16_lossy(&day[..length.max(1) as usize - 1]).replace('.', "");
    format!("{day}, {:02}:{:02}", local.wHour, local.wMinute)
}

/// How long ago something was, in a few letters.
pub(crate) fn age(age: std::time::Duration) -> String {
    let minutes = age.as_secs() / 60;
    match minutes {
        0..60 => fill(tr().players_minutes, &[&minutes]),
        60..2880 => fill(tr().players_hours, &[&(minutes / 60)]),
        _ => fill(tr().players_days, &[&(minutes / 1440)]),
    }
}

/// A moment (seconds since the Unix epoch) as a short local date and time,
/// written the way the interface language does.
pub(crate) fn local_date(unix: u64) -> String {
    use windows::Win32::Globalization::{DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS};
    use windows::core::HSTRING;
    let Some(local) = local_time(unix) else { return String::new() };
    let locale = HSTRING::from(i18n::active().locale());
    // SAFETY: the structures are locals and outlive the calls that read them.
    unsafe {
        let mut date = [0u16; 64];
        let mut time = [0u16; 64];
        let dn = GetDateFormatEx(&locale, DATE_SHORTDATE, Some(&raw const local), None, Some(&mut date), None).max(1) as usize - 1;
        let tn = GetTimeFormatEx(&locale, TIME_NOSECONDS, Some(&raw const local), None, Some(&mut time)).max(1) as usize - 1;
        format!("{}  {}", String::from_utf16_lossy(&date[..dn]), String::from_utf16_lossy(&time[..tn]))
    }
}

// --- Status bar ---------------------------------------------------------------

/// Number of cards shown.
pub(crate) fn element_count(n: usize) -> String {
    fill(if n == 1 { tr().items_one } else { tr().items_other }, &[&n])
}

/// Hint for games that are not 1v1.
pub(crate) fn hint_not_1v1(players: usize) -> String {
    fill(tr().hint_not_1v1, &[&players])
}

/// Last frame's drawing time.
pub(crate) fn draw_time(ms: f64) -> String {
    fill(tr().draw_time, &[&format!("{ms:.1}")])
}

/// Replay parse time.
pub(crate) fn parse_time(ms: f64) -> String {
    fill(tr().parse_time, &[&format!("{ms:.2}")])
}

/// Time from process start to the first presented frame.
pub(crate) fn startup_time(ms: f64) -> String {
    fill(tr().startup_time, &[&format!("{ms:.0}")])
}

// --- Files and errors ---------------------------------------------------------

/// Message for a file that could not be read from disk.
pub(crate) fn read_error(e: &std::io::Error) -> String {
    use std::io::ErrorKind;
    match e.kind() {
        ErrorKind::NotFound => tr().read_not_found.to_owned(),
        ErrorKind::PermissionDenied => tr().read_denied.to_owned(),
        _ => fill(tr().read_other, &[e]),
    }
}

/// Message for a map file that could not be read.
pub(crate) fn map_error(e: maps::map_file::Error) -> String {
    use maps::map_file::Error;
    let t = tr();
    let reason = match e {
        Error::NotAMap => t.map_file_not_a_map,
        Error::UnknownCompression(_) => t.map_file_compression,
        Error::InvalidSize => t.map_file_size,
        // A kind of error this version does not know reads as a damaged file.
        _ => t.map_file_damaged,
    };
    fill(t.map_file_error, &[&reason])
}

/// Size of a map and how many players it is for.
pub(crate) fn map_summary(terrain: &maps::Terrain) -> String {
    fill(tr().map_file_summary, &[&terrain.width(), &terrain.height(), &terrain.starts().len()])
}

/// Message for a replay the reader rejected.
pub(crate) fn parse_error(e: &Error) -> String {
    let t = tr();
    let reason = match e {
        Error::Truncated => t.parse_truncated,
        Error::UnknownFormat => t.parse_unknown_format,
        Error::Decompress(Codec::Dcl) => t.parse_dcl,
        Error::Decompress(Codec::Zlib) => t.parse_zlib,
        // A kind of error this version does not know reads as a damaged file.
        _ => t.parse_malformed,
    };
    fill(t.parse_error, &[&reason])
}

/// Error prefixed with the file it refers to. Language-neutral.
pub(crate) fn file_error(file_name: &str, message: &str) -> String {
    format!("{file_name}: {message}")
}

/// Message box shown when the window cannot be created.
pub(crate) fn startup_error(e: &dyn std::fmt::Display) -> String {
    fill(tr().startup_error, &[&APP_NAME, e])
}

/// Notice after saving a file.
pub(crate) fn saved(file_name: &str) -> String {
    fill(tr().saved, &[&file_name])
}

/// A file that could not be saved.
pub(crate) fn save_error(file_name: &str, e: &std::io::Error) -> String {
    fill(tr().save_error, &[&file_name, e])
}

/// Why a `.bo` file could not be read.
pub(crate) fn bo_error(e: &buildorder::bo::Error) -> String {
    use buildorder::bo::Error;
    let t = tr();
    match e {
        Error::NotBuildOrder => t.bo_not_bo.to_owned(),
        Error::NewerVersion(v) => fill(t.bo_newer, &[v]),
        Error::BadStep(line) => fill(t.bo_bad_step, &[line]),
        Error::UnknownItem(line, name) => fill(t.bo_unknown_item, &[line, name]),
        e => e.to_string(),
    }
}

/// Number of steps of a build order.
pub(crate) fn bo_steps(n: usize) -> String {
    fill(tr().bo_steps, &[&n])
}

/// Heading of the selected step in the editor.
pub(crate) fn editor_step(n: u32, total: u32) -> String {
    fill(tr().editor_step, &[&n, &total])
}

/// Question before closing a changed build order.
pub(crate) fn save_changes(file_name: &str) -> String {
    fill(tr().save_changes, &[&file_name])
}

// --- Build order origin and checks ---------------------------------------------

/// Editor warning: the supply the steps give, as "used/available".
pub(crate) fn supply_differs(supply: &str) -> String {
    fill(tr().supply_differs, &[&supply])
}

/// Why an order breaks the tech tree. `item` and `need` are game names,
/// `clock` the order's time.
pub(crate) fn tech_problem(item: &str, missing: replay::tech::Missing, clock: &str) -> String {
    use replay::tech::Missing;
    let unit = |id: UnitType| replay::data::unit(id).map_or("?", |d| d.name);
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

/// What an item still needs, as a noun phrase ("Cybernetics Core").
pub(crate) fn need(missing: replay::tech::Missing) -> String {
    use replay::tech::Missing;
    let unit = |id: UnitType| replay::data::unit(id).map_or("?", |d| d.name);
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
pub(crate) fn availability(item: &str, a: replay::tech::Availability, at: &str) -> (String, String) {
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

pub(crate) fn added_at(item: &str, clock: &str) -> String {
    fill(tr().added_at, &[&item, &clock])
}

pub(crate) fn player_n(n: usize) -> String {
    fill(tr().player_n, &[&n])
}

pub(crate) fn save_study(title: &str) -> String {
    fill(tr().save_study, &[&title])
}

pub(crate) fn save_mine_sub(matchup: &str) -> String {
    fill(tr().save_mine_sub, &[&matchup])
}

pub(crate) fn saved_in_study(what: &str) -> String {
    fill(tr().saved_in_study, &[&what])
}

/// Card detail line of an order that did not go through.
pub(crate) fn card_failed(clock: &str, reason: &str) -> String {
    fill(tr().card_failed, &[&clock, &reason])
}

/// Badge of repeated identical attempts.
pub(crate) fn repeats(n: usize) -> String {
    fill(tr().repeats, &[&n])
}

// --- Studies and databases ------------------------------------------------------

pub(crate) fn study_opened(name: &str) -> String {
    fill(tr().study_opened_msg, &[&name])
}

/// A build order added to the study, in a folder (empty = the study's root).
pub(crate) fn added_to_study(name: &str, folder: &str) -> String {
    if folder.is_empty() { fill(tr().added_to_study_root, &[&name]) } else { fill(tr().added_to_study_msg, &[&name, &folder]) }
}

pub(crate) fn removed_from_study(name: &str) -> String {
    fill(tr().removed_from_study_msg, &[&name])
}

pub(crate) fn study_exported(file: &str, files: usize) -> String {
    fill(tr().study_exported_msg, &[&file, &files])
}

pub(crate) fn study_summary(race: &str, build_orders: usize, folders: usize) -> String {
    let race = if race.is_empty() { tr().cmd_study_any_race.replace('&', "") } else { race.to_owned() };
    fill(tr().study_summary_msg, &[&race, &build_orders, &folders])
}

pub(crate) fn study_error(e: &buildorder::study::Error) -> String {
    use buildorder::study::Error;
    let t = tr();
    match e {
        Error::NotStudy => t.study_not_study.to_owned(),
        Error::NewerVersion(v) => fill(t.study_newer, &[v]),
        Error::BadLine(l) => fill(t.study_bad_line, &[l]),
        e => e.to_string(),
    }
}

pub(crate) fn db_official_summary(version: &str, n: usize) -> String {
    fill(tr().db_official_summary_msg, &[&version, &n])
}

pub(crate) fn db_added(id: &str) -> String {
    fill(tr().db_added_msg, &[&id])
}

pub(crate) fn db_up_to_date(version: &str) -> String {
    fill(tr().db_up_to_date_msg, &[&version])
}

pub(crate) fn db_installed(version: &str, n: usize) -> String {
    fill(tr().db_installed_msg, &[&version, &n])
}

pub(crate) fn db_download_error(e: &str) -> String {
    fill(tr().db_download_error_msg, &[&e])
}

/// A correction suggestion in one line of text, in the interface language. Steps are named by what they make and
/// when: their number depends on the filters of the viewer.
pub(crate) fn describe_suggestion(s: &corrections::Suggestion, steps: &[bo::Step]) -> String {
    let t = tr();
    let fill = support::text::fill;
    let item = |step: usize| steps.get(step - 1).map_or(String::new(), |st| bo::item_name(st.item, st.level));
    let when = |step: usize| steps.get(step - 1).map_or(String::new(), |st| bo::clock(st.frame));
    let what = match &s.kind {
        corrections::Kind::Time { step, frame, median, supply_x2 } => {
            fill(t.sug_time, &[&item(*step), &bo::clock(*frame), &bo::clock(*median), &(supply_x2 / 2)])
        }
        corrections::Kind::Add { item, level, nth, median } => fill(t.sug_add, &[&bo::item_name(*item, *level), nth, &bo::clock(*median)]),
        corrections::Kind::Rare { step } => fill(t.sug_rare, &[&item(*step), &when(*step)]),
        corrections::Kind::Swap { first, second } => fill(t.sug_swap, &[&item(*first), &when(*first), &item(*second), &when(*second)]),
        corrections::Kind::Branch { step, item: other, level, .. } => {
            fill(t.sug_branch, &[&item(*step), &when(*step), &bo::item_name(*other, *level)])
        }
    };
    format!("{what} [{}]", fill(t.sug_evidence, &[&s.replays.len(), &s.total]))
}
/// Name of a place of a build order.
pub(crate) fn place_name(place: buildorder::bo::Place) -> &'static str {
    use buildorder::bo::Place;
    let t = tr();
    match place {
        Place::Main => t.place_main,
        Place::Natural => t.place_natural,
        Place::Middle => t.place_middle,
        Place::EnemyNatural => t.place_enemy_natural,
        Place::EnemyMain => t.place_enemy_main,
    }
}

//! Interface languages and their message catalogs.
//!
//! Every visible text belongs to a [`Catalog`]: a struct with one field per
//! message. Each language is a `static` instance of it in its own file
//! (`en.rs`, `es.rs`, …), so the compiler refuses a translation that misses a
//! message. Messages with values use numbered placeholders (`{0}`, `{1}`)
//! filled in by [`fill`], which lets a translation reorder them.
//!
//! The language is chosen at startup ([`select`]): the `--lang <code>`
//! command-line option if present, otherwise the one last chosen in the
//! Language menu, otherwise the Windows display language, otherwise English.
//! It can change at runtime from the Language menu.
//!
//! # Adding a language
//!
//! 1. Copy `en.rs` to `<code>.rs` (ISO 639-1 code) and translate every field.
//! 2. Add a variant to [`Lang`] and fill in its arms in `Lang`'s methods
//!    (code, locale, catalog and Windows language ID).
//! 3. Run `cargo test -p buildorderstudio`: it checks placeholders and empty texts.

mod en;
mod es;

use std::sync::atomic::{AtomicU8, Ordering};

use windows::Win32::Globalization::GetUserDefaultUILanguage;

/// Interface languages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Lang {
    En,
    Es,
}

impl Lang {
    /// Every language, in the order shown to users.
    pub(crate) const ALL: [Lang; 2] = [Lang::En, Lang::Es];

    /// ISO 639-1 code, as accepted by `--lang`.
    pub(crate) const fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Es => "es",
        }
    }

    /// Name of the language in itself, as the language menu shows it.
    pub(crate) const fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Es => "Español",
        }
    }

    /// Locale name for DirectWrite (font fallback and text shaping).
    pub(crate) const fn locale(self) -> &'static str {
        match self {
            Lang::En => "en-us",
            Lang::Es => "es-es",
        }
    }

    /// Message catalog of the language.
    pub(crate) const fn catalog(self) -> &'static Catalog {
        match self {
            Lang::En => &en::CATALOG,
            Lang::Es => &es::CATALOG,
        }
    }

    /// Language for an ISO 639-1 code or a locale name (`es`, `es-MX`, `ES`).
    pub(crate) fn from_code(code: &str) -> Option<Lang> {
        let primary = code.split(['-', '_']).next()?;
        Lang::ALL.into_iter().find(|l| l.code().eq_ignore_ascii_case(primary))
    }

    /// Language for a Windows primary language identifier (low 10 bits of a LANGID).
    const fn from_primary_langid(id: u16) -> Option<Lang> {
        match id {
            0x09 => Some(Lang::En), // LANG_ENGLISH
            0x0a => Some(Lang::Es), // LANG_SPANISH
            _ => None,
        }
    }
}

/// Active language, stored as its discriminant so it can change at runtime.
static ACTIVE: AtomicU8 = AtomicU8::new(Lang::En as u8);

/// Sets the active language.
pub(crate) fn set(lang: Lang) {
    ACTIVE.store(lang as u8, Ordering::Relaxed);
}

/// The active language.
pub(crate) fn active() -> Lang {
    let v = ACTIVE.load(Ordering::Relaxed);
    Lang::ALL.into_iter().find(|l| *l as u8 == v).unwrap_or(Lang::En)
}

/// Chooses the language from the command line, then the one chosen in the
/// Language menu (`saved`), then the Windows display language, then English,
/// and makes it active. Returns `args` without the `--lang <code>` pair.
pub(crate) fn select(args: Vec<String>, saved: Option<Lang>) -> Vec<String> {
    let mut rest = Vec::with_capacity(args.len());
    let mut requested = None;
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        if arg == "--lang" {
            requested = it.next().as_deref().and_then(Lang::from_code);
        } else {
            rest.push(arg);
        }
    }
    set(requested.or(saved).or_else(system_lang).unwrap_or(Lang::En));
    rest
}

/// Language of the Windows user interface, if it is one of ours.
fn system_lang() -> Option<Lang> {
    // SAFETY: reads a setting; it has no requirements.
    let langid = unsafe { GetUserDefaultUILanguage() };
    Lang::from_primary_langid(langid & 0x3ff)
}

pub(crate) use support::text::fill;

/// All the messages of the interface in one language.
///
/// Field comments describe the message and its placeholders; `en.rs` is the
/// reference wording.
pub(crate) struct Catalog {
    // Toolbar.
    pub view_common: &'static str,
    pub view_separate: &'static str,
    pub filter_workers: &'static str,
    pub filter_units: &'static str,
    pub filter_buildings: &'static str,
    pub filter_research: &'static str,
    pub filter_cancelled: &'static str,
    /// Time limit button with no limit.
    pub time_limit_none: &'static str,
    /// Time limit button with a limit. {0} = game time (`m:ss`).
    pub time_limit: &'static str,
    /// Zoom button. {0} = percentage, no sign.
    pub zoom: &'static str,

    // Empty state and messages.
    pub no_orders: &'static str,
    pub nothing_filtered: &'static str,
    /// Axis marker where a player left. {0} = game time.
    pub player_left: &'static str,

    // Cards.
    /// {0} = game time, {1} = supply used, {2} = supply cap.
    pub card_detail: &'static str,
    /// {0} = game time.
    pub card_cancelled: &'static str,
    /// {0} = game time of the order, {1} = when it was known to be gone.
    pub card_lost: &'static str,

    // Tooltip.
    pub tip_order: &'static str,
    pub tip_done: &'static str,
    pub tip_supply: &'static str,
    pub tip_cost: &'static str,
    pub tip_source: &'static str,
    pub tip_status: &'static str,
    pub tip_player: &'static str,
    pub tip_cancelled: &'static str,
    /// {0} = game time of the cancel.
    pub tip_cancelled_at: &'static str,
    /// {0} = game time by which it was gone.
    pub tip_lost: &'static str,
    /// Planned completion of an order that was cancelled or lost first.
    pub tip_would_finish: &'static str,
    /// {0} = upgrade name, {1} = level.
    pub upgrade_level: &'static str,
    /// {0} = game time, {1} = frame number.
    pub order_time: &'static str,
    /// {0} = minerals.
    pub cost_minerals: &'static str,
    /// {0} = minerals, {1} = gas.
    pub cost_minerals_gas: &'static str,
    pub source_build: &'static str,
    pub source_train: &'static str,
    pub source_unit_morph: &'static str,
    pub source_building_morph: &'static str,
    pub source_research: &'static str,
    pub source_merge: &'static str,

    // Status bar.
    /// Card count when there is exactly one. {0} = 1.
    pub items_one: &'static str,
    /// Card count otherwise. {0} = count.
    pub items_other: &'static str,
    pub hint_common_needs_two: &'static str,
    pub hint_no_players: &'static str,
    pub hint_controls: &'static str,
    /// {0} = number of players (always more than two).
    pub hint_not_1v1: &'static str,
    /// {0} = milliseconds, already formatted.
    pub draw_time: &'static str,
    /// {0} = milliseconds, already formatted.
    pub parse_time: &'static str,
    /// {0} = milliseconds, already formatted.
    pub startup_time: &'static str,

    // Files and errors.
    pub read_not_found: &'static str,
    pub read_denied: &'static str,
    /// {0} = system error message.
    pub read_other: &'static str,
    /// {0} = one of the `parse_*` reasons below.
    pub parse_error: &'static str,
    pub parse_truncated: &'static str,
    pub parse_unknown_format: &'static str,
    pub parse_dcl: &'static str,
    pub parse_zlib: &'static str,
    pub parse_malformed: &'static str,
    /// {0} = application name, {1} = system error message.
    pub startup_error: &'static str,

    // Menus and dialogs.
    /// Toolbar toggle that shows how long each item takes.
    pub view_durations: &'static str,
    pub tip_duration: &'static str,
    /// Menu bar titles. Each has one `&` before its Alt+letter key, unique in the language.
    pub menu_file: &'static str,
    pub menu_study: &'static str,
    pub menu_view: &'static str,
    pub menu_language: &'static str,
    pub menu_help: &'static str,
    /// Menu commands. `&` marks the underlined letter.
    pub cmd_new: &'static str,
    pub cmd_open: &'static str,
    pub cmd_recent: &'static str,
    /// Disabled item of an empty recent files menu.
    pub cmd_recent_empty: &'static str,
    pub cmd_save: &'static str,
    pub cmd_save_as: &'static str,
    pub cmd_print: &'static str,
    pub cmd_print_preview: &'static str,
    pub cmd_close: &'static str,
    pub cmd_exit: &'static str,
    pub cmd_study_new: &'static str,
    pub cmd_study_open: &'static str,
    pub cmd_study_save: &'static str,
    pub cmd_study_save_as: &'static str,
    pub cmd_study_add: &'static str,
    pub cmd_study_close: &'static str,
    pub cmd_view_common: &'static str,
    pub cmd_view_separate: &'static str,
    pub cmd_vertical: &'static str,
    pub cmd_horizontal: &'static str,
    pub cmd_durations: &'static str,
    pub cmd_time_limit: &'static str,
    pub cmd_zoom_in: &'static str,
    pub cmd_zoom_out: &'static str,
    pub cmd_zoom_reset: &'static str,
    pub cmd_shortcuts: &'static str,
    /// {0} = application name.
    pub cmd_about: &'static str,
    /// Status bar notice for a command that is not ready yet. {0} = the command.
    pub not_available: &'static str,
    pub shortcuts_title: &'static str,
    /// Keyboard shortcuts message box, one per line.
    pub shortcuts_text: &'static str,

    // Window: explorer, tabs, start page.
    /// Toolbar drop-down that groups the filters when there is little room.
    pub filters: &'static str,
    /// Title of the Open dialog.
    pub open_title: &'static str,
    /// Button that opens the chosen file in the viewer (Open dialog and explorer).
    pub open_button: &'static str,
    /// Open dialog file types.
    pub open_filter_replays: &'static str,
    pub open_filter_all: &'static str,
    /// Title and button of the folder picker for the replays folder.
    pub folder_title: &'static str,
    pub folder_button: &'static str,
    /// Side bar panels.
    pub panel_explorer: &'static str,
    pub panel_explorer_tip: &'static str,
    pub panel_study: &'static str,
    /// Explorer header buttons.
    pub explorer_change_folder: &'static str,
    pub explorer_refresh: &'static str,
    pub explorer_collapse: &'static str,
    pub explorer_hide: &'static str,
    /// {0} = folder path.
    pub explorer_missing: &'static str,
    pub explorer_empty: &'static str,
    /// Details of a folder. {0} = number of entries.
    pub folder_count: &'static str,
    /// Details of a replay with more players than shown. {0} = how many more.
    pub more_players: &'static str,
    /// Details of the selected file.
    pub details_new_window: &'static str,
    /// Study panel with no study open.
    pub study_none: &'static str,
    pub study_hint: &'static str,
    /// Tooltip of a tab's close button.
    pub tab_close: &'static str,
    /// Start page.
    pub start_subtitle: &'static str,
    pub start_recent: &'static str,
    pub start_recent_empty: &'static str,
    pub start_begin: &'static str,
    pub start_open: &'static str,
    pub start_open_hint: &'static str,
    pub start_browse: &'static str,
    pub start_new_bo: &'static str,
    pub start_new_bo_hint: &'static str,
    pub start_open_study: &'static str,
    pub start_open_study_hint: &'static str,
    pub start_new_study: &'static str,
    pub start_new_study_hint: &'static str,
    pub start_drop: &'static str,
    pub menu_database: &'static str,
    pub panel_database: &'static str,
    pub tip_study_new: &'static str,
    pub tip_study_open: &'static str,
    pub tip_study_add: &'static str,
    pub tip_study_export: &'static str,
    pub tip_db_download: &'static str,
    pub tip_db_add_to_study: &'static str,
    pub tip_db_add_mine: &'static str,
    pub tip_db_suggest: &'static str,
    pub cmd_study_any_race: &'static str,
    pub cmd_study_export: &'static str,
    pub cmd_show_study: &'static str,
    pub cmd_show_database: &'static str,
    pub cmd_db_download: &'static str,
    pub cmd_db_add_mine: &'static str,
    pub cmd_db_add_to_study: &'static str,
    pub cmd_db_suggest: &'static str,
    pub cmd_db_open_folder: &'static str,
    pub study_race: &'static str,
    pub study_untitled: &'static str,
    pub study_missing: &'static str,
    pub study_linked: &'static str,
    pub study_none_open: &'static str,
    pub study_missing_file: &'static str,
    pub study_package: &'static str,
    pub study_new_title: &'static str,
    pub study_open_title: &'static str,
    pub study_open_button: &'static str,
    pub study_save_as_title: &'static str,
    pub study_export_title: &'static str,
    pub study_add_title: &'static str,
    pub study_add_button: &'static str,
    pub filter_study: &'static str,
    pub filter_study_package: &'static str,
    pub filter_studies_all: &'static str,
    pub db_no_release: &'static str,
    pub db_bad_checksum: &'static str,
    pub db_bad_archive: &'static str,
    pub db_mine: &'static str,
    pub db_empty: &'static str,
    pub db_no_match: &'static str,
    pub db_not_official: &'static str,
    pub db_beats: &'static str,
    pub db_beaten_by: &'static str,
    pub db_not_downloaded: &'static str,
    pub db_search_hint: &'static str,
    pub db_need_bo: &'static str,
    pub db_select_first: &'static str,
    pub db_suggest_opened: &'static str,
    pub db_suggest_clipboard: &'static str,
    pub db_checking: &'static str,
    pub db_download_title: &'static str,
    pub study_opened_msg: &'static str,
    pub added_to_study_msg: &'static str,
    pub added_to_study_root: &'static str,
    pub removed_from_study_msg: &'static str,
    pub study_exported_msg: &'static str,
    pub study_summary_msg: &'static str,
    pub study_not_study: &'static str,
    pub study_newer: &'static str,
    pub study_bad_line: &'static str,
    pub db_official_summary_msg: &'static str,
    pub db_added_msg: &'static str,
    pub db_up_to_date_msg: &'static str,
    pub db_installed_msg: &'static str,
    pub db_download_error_msg: &'static str,
    /// More menu commands.
    pub cmd_change_folder: &'static str,
    pub cmd_new_window: &'static str,
    pub cmd_explorer: &'static str,
    pub cmd_refresh: &'static str,
    /// Open and Save dialog file types.
    pub open_filter_known: &'static str,
    pub open_filter_bo: &'static str,
    /// Title and button of the Save dialog.
    pub save_title: &'static str,
    pub save_button: &'static str,
    /// Notice after saving. {0} = file name.
    pub saved: &'static str,
    /// {0} = file name, {1} = reason.
    pub save_error: &'static str,
    /// Reasons a .bo file cannot be read.
    pub bo_not_bo: &'static str,
    /// {0} = format version.
    pub bo_newer: &'static str,
    /// {0} = line number.
    pub bo_bad_step: &'static str,
    /// {0} = line number, {1} = item name.
    pub bo_unknown_item: &'static str,
    /// Details of a build order. {0} = number of steps.
    pub bo_steps: &'static str,
    /// Edit menu and its commands.
    pub menu_edit: &'static str,
    pub cmd_undo: &'static str,
    pub cmd_redo: &'static str,
    pub cmd_delete_step: &'static str,
    /// View menu: shows or hides the editor panel.
    pub cmd_editor: &'static str,
    /// Name of a new build order not saved yet.
    pub untitled: &'static str,
    /// Asked before closing a changed build order. {0} = file name.
    pub save_changes: &'static str,
    /// Editor panel: section headings, labels and buttons.
    pub editor_build_order: &'static str,
    pub editor_title: &'static str,
    pub editor_matchup: &'static str,
    pub editor_tags: &'static str,
    pub editor_notes: &'static str,
    /// {0} = step number, {1} = number of steps.
    pub editor_step: &'static str,
    pub editor_step_none: &'static str,
    /// Editor: the selected step is one the filters hide, so it has no number.
    pub editor_step_hidden: &'static str,
    pub editor_step_hint: &'static str,
    pub editor_time: &'static str,
    pub editor_frame: &'static str,
    pub editor_supply: &'static str,
    pub editor_note: &'static str,
    pub editor_delete: &'static str,
    pub editor_duplicate: &'static str,
    pub editor_add: &'static str,
    /// Groups of the editor's palette.
    pub group_units: &'static str,
    pub group_buildings: &'static str,
    pub group_research: &'static str,
    /// Notice for a time that does not read.
    pub editor_bad_time: &'static str,
    pub editor_bad_frame: &'static str,
    /// Palette: label of a speed.
    pub fact_speed: &'static str,
    /// Palette: a speed: pixels a frame, tiles a second.
    pub fact_speed_value: &'static str,
    /// Palette: label of a size.
    pub fact_size: &'static str,
    /// Palette: size of a unit: width, height, class.
    pub fact_size_unit: &'static str,
    /// Palette: size of a building: columns, rows.
    pub fact_size_building: &'static str,
    /// Palette: size class.
    pub size_small: &'static str,
    /// Palette: size class.
    pub size_medium: &'static str,
    /// Palette: size class.
    pub size_large: &'static str,
    /// Palette: a unit gets faster: before, after, gain.
    pub fact_faster: &'static str,
    /// Palette: damage: before, bonus, after.
    pub fact_damage: &'static str,
    /// Palette: damage with three levels: before, bonus, at the last.
    pub fact_damage_levels: &'static str,
    /// Palette: armour: before, bonus, after.
    pub fact_armor: &'static str,
    /// Palette: armour with three levels: before, bonus, at the last.
    pub fact_armor_levels: &'static str,
    /// Palette: the shield upgrade, for all units and buildings.
    pub fact_all_shields: &'static str,
    /// Palette: range: before, after.
    pub fact_range: &'static str,
    /// Palette: sight: before, after.
    pub fact_sight: &'static str,
    /// Palette: energy: before, after.
    pub fact_energy: &'static str,
    /// Palette: time between attacks: before, after.
    pub fact_cooldown: &'static str,
    /// Palette: Interceptors or Scarabs: before, after.
    pub fact_capacity: &'static str,
    /// Palette: it becomes a transport.
    pub fact_transport: &'static str,
    /// Palette: Siege Tank in siege mode.
    pub fact_sieged: &'static str,
    /// Palette: weapon against ground units, after the name.
    pub fact_ground: &'static str,
    /// Palette: weapon against air units, after the name.
    pub fact_air: &'static str,
    /// Palette: what a tech unlocks.
    pub fact_attack: &'static str,
    /// Palette: label of an attack without a unit of the list.
    pub fact_attack_label: &'static str,
    /// Palette: label of the energy of a tech.
    pub fact_use: &'static str,
    /// Palette: energy a tech takes.
    pub fact_use_energy: &'static str,
    pub item_time: &'static str,
    pub anim_warp: &'static str,
    pub anim_construct: &'static str,
    pub anim_unit: &'static str,
    /// Viewer of a build order with no steps yet.
    pub bo_empty: &'static str,
    /// Editor banner of a .bo saved from a replay and untouched.
    pub origin_replay: &'static str,
    /// Editor banner of a .bo saved from a replay and changed.
    pub origin_edited: &'static str,
    /// Editor banner of a hand-made .bo.
    pub origin_scratch: &'static str,
    /// Heading badge of a faithful .bo.
    pub badge_replay: &'static str,
    /// Heading badge of an edited .bo.
    pub badge_edited: &'static str,
    /// Heading badge of a hand-made .bo.
    /// Editor heading for a replay tab.
    pub editor_replay: &'static str,
    /// Why a replay cannot be edited.
    pub editor_replay_text: &'static str,
    /// Notice for a supply that does not read.
    pub editor_bad_supply: &'static str,
    /// Warning under a typed supply. {0} = the supply the steps give.
    pub supply_differs: &'static str,
    /// Warning: the order needs more supply than available.
    pub supply_over: &'static str,
    /// {0} = item, {1} = requirement, {2} = time.
    pub needs_unit: &'static str,
    /// {0} = item, {1} = tech, {2} = time.
    pub needs_tech: &'static str,
    /// {0} = item, {1} = what it comes from.
    pub needs_source: &'static str,
    /// {0} = item, {1} = what it comes from, {2} = how many.
    pub needs_sources: &'static str,
    /// {0} = add-on, {1} = building.
    pub needs_parent: &'static str,
    /// {0} = upgrade, {1} = previous level.
    pub needs_level: &'static str,
    /// Notice when an edit breaks the tech tree. {0} = why.
    /// Filter of orders that did not go through.
    pub filter_failed: &'static str,
    /// Tooltip status.
    pub status_rejected: &'static str,
    /// Tooltip status.
    pub status_blocked: &'static str,
    /// Tooltip status.
    pub status_impossible: &'static str,
    /// Card detail of a failed order. {0} = time, {1} = reason.
    pub card_failed: &'static str,
    /// Short reason on a card.
    pub reason_rejected: &'static str,
    /// Short reason on a card.
    pub reason_blocked: &'static str,
    /// Short reason on a card.
    pub reason_impossible: &'static str,
    /// Badge of repeated identical attempts. {0} = count.
    pub repeats: &'static str,
    /// Header chip: add the opponent.
    pub btn_add_opponent: &'static str,
    /// Header, instead of the folder of a build order never saved.
    pub not_saved_yet: &'static str,
    /// Header and dialog button: save.
    pub btn_save: &'static str,
    /// Header button: save somewhere else.
    pub btn_save_as: &'static str,
    /// Header button of a replay: save as a build order.
    pub btn_save_bo: &'static str,
    /// Dialog button.
    pub btn_cancel: &'static str,
    /// Dialog button.
    pub btn_add: &'static str,
    /// Dialog button.
    pub btn_create: &'static str,
    /// Save dialog button when saving to a folder of the PC.
    pub btn_choose_folder: &'static str,
    /// Save dialog section.
    pub save_what: &'static str,
    /// Save dialog: both players of a replay.
    pub save_both: &'static str,
    /// Save dialog section.
    pub save_where: &'static str,
    /// Save dialog destination.
    pub save_pc: &'static str,
    /// Under the PC destination.
    pub save_pc_sub: &'static str,
    /// Save dialog destination. {0} = study title.
    pub save_study: &'static str,
    /// Under the study destination.
    pub save_study_sub: &'static str,
    /// Study destination without a study open.
    pub save_study_none: &'static str,
    /// Why the study destination is disabled.
    pub save_study_closed: &'static str,
    /// The top level of a study, as a folder chip.
    pub save_study_root: &'static str,
    /// Save dialog destination.
    pub save_mine: &'static str,
    /// Under the database destination. {0} = matchup.
    pub save_mine_sub: &'static str,
    /// Save dialog section.
    pub save_name: &'static str,
    /// Notice. {0} = folder and file.
    pub saved_in_study: &'static str,
    /// Players dialog title for a new build order.
    pub newbo_title: &'static str,
    /// Players dialog text.
    pub newbo_note: &'static str,
    /// Players dialog title for adding the opponent.
    pub addp_title: &'static str,
    /// Players dialog text when adding the opponent.
    pub addp_note: &'static str,
    /// Players dialog section when adding the opponent.
    pub addp_player: &'static str,
    /// Players dialog section. {0} = number.
    pub player_n: &'static str,
    /// Players dialog choice.
    pub form_one: &'static str,
    /// Players dialog choice.
    pub form_two: &'static str,
    /// Players dialog label.
    pub form_name: &'static str,
    /// Players dialog label.
    pub form_race: &'static str,
    /// Players dialog label.
    pub form_color: &'static str,
    pub rules_ok: &'static str,
    pub calc_title: &'static str,
    pub calc_label: &'static str,
    pub calc_hint: &'static str,
    pub calc_rate: &'static str,
    pub calc_frames: &'static str,
    pub calc_secs: &'static str,
    pub calc_bad: &'static str,
    pub rule_early: &'static str,
    pub why_needs: &'static str,
    pub why_warp: &'static str,
    pub why_busy: &'static str,
    pub why_larva: &'static str,
    pub why_tech: &'static str,
    pub why_level: &'static str,
    pub rule_fix_prev: &'static str,
    pub rule_fix_self: &'static str,
    pub rule_holds: &'static str,
    pub rules_pushed: &'static str,
    pub rules_bad: &'static str,
    pub confirm_title: &'static str,
    pub btn_yes: &'static str,
    pub btn_no: &'static str,
    pub shortcuts_groups: &'static str,
    pub about_desc: &'static str,
    pub about_version: &'static str,
    pub about_by: &'static str,
    pub about_license: &'static str,
    pub about_repo: &'static str,
    pub about_contact: &'static str,
    pub btn_close: &'static str,
    pub print_lines: &'static str,
    pub print_main_line: &'static str,
    pub print_all_lines: &'static str,
    pub change_color: &'static str,
    pub color_title: &'static str,
    /// Editor section: the players of the build order.
    pub editor_players: &'static str,
    /// Under the players of a two-player build order.
    pub editor_players_hint: &'static str,
    /// Editor button.
    pub editor_add_opponent: &'static str,
    /// Edit menu: work out the step times again.
    pub cmd_retime: &'static str,
    /// Notice after it. {0} = number of steps.
    pub retimed: &'static str,
    /// Notice when the build order comes from a replay, whose times are the game's.
    pub retime_replay: &'static str,
    /// Edit menu: a variation that leaves the main line after the selected step.
    pub cmd_var_add: &'static str,
    /// Edit menu: the open variation leaves the main line after the selected step.
    pub cmd_var_branch: &'static str,
    /// Edit menu: the open variation becomes the main line.
    pub cmd_var_promote: &'static str,
    /// Edit menu: delete the open variation and its sub-variations.
    pub cmd_var_delete: &'static str,
    /// Name the old main line takes when a variation is promoted.
    pub var_old_main: &'static str,
    /// Name of a variation just added.
    pub var_new_name: &'static str,
    /// Notice after deleting. {0} = number of variations.
    pub var_deleted: &'static str,
    /// Notice when a variation cannot start at the selected step.
    pub var_bad_step: &'static str,
    /// Database menu: pack the open build order as a proposal file.
    pub cmd_proposal_export: &'static str,
    /// Database menu (maintainers): read a proposal file into a database copy.
    pub cmd_proposal_import: &'static str,
    /// Database menu (maintainers): list build orders without help.
    pub cmd_missing_help: &'static str,
    /// File type of proposal files.
    pub proposal_filter: &'static str,
    /// Title of the Save dialog of a proposal.
    pub proposal_export_title: &'static str,
    /// Title of the Open dialog of a proposal.
    pub proposal_import_title: &'static str,
    /// Button of that dialog.
    pub proposal_import_button: &'static str,
    /// Notice after exporting. {0} = number of files.
    pub proposal_exported: &'static str,
    /// Question before writing an imported proposal.
    pub proposal_confirm: &'static str,
    /// Notice after importing.
    pub proposal_imported: &'static str,
    /// Notice when the folder is not a database copy.
    pub proposal_not_db: &'static str,
    /// Notice when the build order has no file in a database copy.
    pub proposal_save_first: &'static str,
    /// Title of the missing help report.
    pub missing_help_title: &'static str,
    /// Heading of the keys of the official database.
    pub editor_database: &'static str,
    /// Label of the type key.
    pub key_type: &'static str,
    /// Label of the difficulty key.
    pub key_difficulty: &'static str,
    /// Label of the era key.
    pub key_era: &'static str,
    /// Label of the other names.
    pub key_alias: &'static str,
    /// Label of what the build order beats.
    pub key_counters: &'static str,
    /// Label of what it beats with an edge.
    pub key_counters_soft: &'static str,
    pub key_main_vs: &'static str,
    /// Notice for a value the database rejects. {0} = key, {1} = what it accepts.
    pub editor_bad_key: &'static str,
    /// Label of what beats the build order (worked out, read-only).
    pub key_weak_vs: &'static str,
    /// When nothing is known to beat it.
    pub weak_unknown: &'static str,
    /// Mark of a build order that only has an edge.
    pub weak_edge: &'static str,
    /// Database menu: open the help page of the open build order.
    pub cmd_edit_help: &'static str,
    /// Notice when the build order is not in a database copy or has no id.
    pub help_needs_copy: &'static str,
    /// Notice when the page cannot be created.
    pub help_not_created: &'static str,
    /// Notice after opening the page. {0} = its path.
    pub help_opened: &'static str,
    /// Label of the maps where it is strong.
    pub key_map_strong: &'static str,
    /// Label of the maps where it is weak.
    pub key_map_weak: &'static str,
    /// Label of the checkpoints (3:30 | text; …).
    pub key_checkpoint: &'static str,
    /// Label of what to scout (1:40 | text; …).
    pub key_scout: &'static str,
    /// Label of the professional games (https://… | text; …).
    pub key_reference: &'static str,
    /// Label of the credits (name | what | date; …).
    pub key_contributor: &'static str,
    /// Notice when a change touches steps a variation shares with its line.
    pub var_shared_steps: &'static str,
    /// Title of the question before changing an id.
    pub rename_title: &'static str,
    /// Question before changing an id. {0} = old, {1} = new.
    pub rename_confirm: &'static str,
    /// Notice when the id is changed with unsaved changes.
    pub rename_save_first: &'static str,
    /// Notice after changing an id. {0} = old, {1} = new, {2} = files.
    pub renamed_id: &'static str,
    /// Tab of the editor panel: the build order's fields.
    pub editor_tab_properties: &'static str,
    /// Tab of the editor panel: the help preview.
    pub editor_tab_help: &'static str,
    /// Button that opens the help page in an editor.
    pub editor_edit_help: &'static str,
    /// Under the Help tab.
    pub help_preview_hint: &'static str,
    /// When the build order has no help yet.
    pub help_none: &'static str,
    /// Database menu: identify the build orders of a folder of replays.
    pub cmd_identify: &'static str,
    /// Title of the replay identifier's messages.
    pub identify_title: &'static str,
    /// Before identifying replays.
    pub identify_steps: &'static str,
    /// After identifying. {0} = players, {1} = identified, {2} = CSV path.
    pub identify_summary: &'static str,
    /// When identify.csv cannot be written.
    pub identify_not_written: &'static str,
    /// Database menu: suggest corrections to the open line from replays.
    pub cmd_suggest: &'static str,
    /// Title of the correction suggestions.
    pub sug_title: &'static str,
    /// Before suggesting corrections.
    pub sug_steps: &'static str,
    /// Under each suggestion.
    pub sug_ask: &'static str,
    /// Under a suggested new variation.
    pub sug_branch_note: &'static str,
    /// When there is nothing to suggest.
    pub sug_none: &'static str,
    /// Notice after applying. {0} = how many.
    pub sug_applied: &'static str,
    /// When the build order is not in a database copy.
    pub sug_needs_copy: &'static str,
    /// {0} step, {1} item, {2} line time, {3} median, {4} supply.
    pub sug_time: &'static str,
    /// {0} item, {1} which time, {2} median time.
    pub sug_add: &'static str,
    /// {0} step, {1} item.
    pub sug_rare: &'static str,
    /// {0}/{2} steps, {1}/{3} items.
    pub sug_swap: &'static str,
    /// {0} step, {1} its item, {2} what they do instead.
    pub sug_branch: &'static str,
    /// {0} replays of {1}.
    pub sug_evidence: &'static str,
    /// Database menu: send the open build order to the official database.
    pub cmd_propose_official: &'static str,
    /// Database menu: sign in to GitHub.
    pub cmd_github_sign_in: &'static str,
    /// Database menu: forget the GitHub sign-in.
    pub cmd_github_sign_out: &'static str,
    /// Title of the GitHub sign-in.
    pub github_title: &'static str,
    /// {0} = code, {1} = address.
    pub github_code: &'static str,
    /// Still waiting. {0} = code, {1} = address.
    pub github_waiting: &'static str,
    /// {0} = GitHub login.
    pub github_signed_in: &'static str,
    /// After signing out.
    pub github_signed_out: &'static str,
    /// Title of the proposal to the official database.
    pub propose_title: &'static str,
    /// {0} = title, {1} = the files.
    pub propose_confirm: &'static str,
    /// {0} = pull request address.
    pub propose_sent: &'static str,
    /// When the copy is not of the official database.
    pub propose_not_official: &'static str,
    /// Database menu: list the user's proposals.
    pub cmd_my_proposals: &'static str,
    /// {0} = GitHub login, {1} = how many.
    pub my_proposals_head: &'static str,
    /// Under the list of proposals.
    pub my_proposals_open: &'static str,
    /// State of a proposal.
    pub proposal_open: &'static str,
    /// State of a proposal.
    pub proposal_merged: &'static str,
    /// State of a proposal.
    pub proposal_closed: &'static str,
    /// {0} = file, {1} = your lines, {2} = the newer lines.
    pub propose_conflict: &'static str,
    /// Name of a variation made from replays. {0} = what they do.
    pub sug_variation_name: &'static str,
    /// Study folder of the replays nothing matched.
    pub identify_unmatched: &'static str,
    /// Database menu: propose with a key given by a maintainer.
    pub cmd_propose_key: &'static str,
    /// Database menu: forget the saved key.
    pub cmd_key_forget: &'static str,
    /// Title of the proposals with a key.
    pub key_title: &'static str,
    /// Asking for the key.
    pub key_paste: &'static str,
    /// When the clipboard holds no key.
    pub key_bad: &'static str,
    /// After forgetting the key.
    pub key_forgotten: &'static str,
    /// {0} = title, {1} = the files.
    pub propose_key_confirm: &'static str,
    /// Name of the main line next to an open variation.
    pub editor_tab_steps: &'static str,
    pub editor_credits: &'static str,
    pub credits_author: &'static str,
    pub credits_contributors: &'static str,
    pub kind_unit: &'static str,
    pub kind_building: &'static str,
    pub kind_tech: &'static str,
    pub kind_upgrade: &'static str,
    pub type_cheese: &'static str,
    pub type_aggressive: &'static str,
    pub type_all_in: &'static str,
    pub type_balanced: &'static str,
    pub type_economic: &'static str,
    pub type_defensive: &'static str,
    pub difficulty_beginner: &'static str,
    pub difficulty_intermediate: &'static str,
    pub difficulty_advanced: &'static str,
    pub era_classic: &'static str,
    pub era_modern: &'static str,
    pub era_both: &'static str,
    pub hint_tags: &'static str,
    pub hint_notes: &'static str,
    pub hint_alias: &'static str,
    pub hint_counters: &'static str,
    pub hint_maps: &'static str,
    pub hint_checkpoint: &'static str,
    pub hint_scout: &'static str,
    pub hint_reference: &'static str,
    pub bo_by: &'static str,
    pub bo_improved: &'static str,
    pub btn_print: &'static str,
    pub print_hint: &'static str,
    pub print_footer: &'static str,
    pub print_failed: &'static str,
    pub print_empty: &'static str,
    pub print_title: &'static str,
    pub print_note: &'static str,
    pub print_whose: &'static str,
    pub print_all: &'static str,
    pub range_title: &'static str,
    pub range_note: &'static str,
    pub range_upto: &'static str,
    pub range_time: &'static str,
    pub range_steps: &'static str,
    pub btn_apply: &'static str,
    pub cmd_range: &'static str,
    pub print_paper: &'static str,
    pub print_letter: &'static str,
    pub status_no_resources: &'static str,
    pub reason_no_resources: &'static str,
    pub mark_queued: &'static str,
    pub mark_click: &'static str,
    pub scout_step: &'static str,
    pub kind_scout: &'static str,
    pub cmd_scouting: &'static str,
    pub tip_ordered: &'static str,
    pub cmd_queues: &'static str,
    pub var_main: &'static str,
    pub var_word: &'static str,
    pub var_starts: &'static str,
    pub ref_locked: &'static str,
    pub ref_locked_text: &'static str,
    /// Label of a variation's trigger: what is seen of the opponent.
    pub var_seen: &'static str,
    /// Footer of a variation's preview. {0} = number of steps.
    pub var_more: &'static str,
    /// Palette status. {0} = item, {1} = time.
    pub avail_ready: &'static str,
    /// Palette status, second line.
    pub avail_ready_how: &'static str,
    /// Palette status. {0} = item, {1} = what it waits for, {2} = time.
    pub avail_wait: &'static str,
    /// Palette status, second line. {0} = time.
    pub avail_wait_how: &'static str,
    /// Palette status. {0} = item, {1} = requirement.
    pub avail_locked: &'static str,
    /// Palette status, second line. {0} = requirement.
    pub avail_locked_how: &'static str,
    /// Palette status with nothing pointed at.
    pub avail_hint: &'static str,
    /// Palette legend.
    pub avail_legend: &'static str,
    /// A tech that is needed. {0} = tech.
    pub need_tech: &'static str,
    /// A unit to morph from. {0} = unit.
    pub need_source: &'static str,
    /// Units to merge. {0} = unit, {1} = how many.
    pub need_sources: &'static str,
    /// A building for an add-on. {0} = building.
    pub need_parent: &'static str,
    /// The previous upgrade level. {0} = level.
    pub need_level: &'static str,
    /// Notice. {0} = item, {1} = time.
    pub added_at: &'static str,
    /// Study Add menu.
    pub cmd_study_add_existing: &'static str,
    /// Study Add menu.
    pub cmd_study_add_new: &'static str,
    /// Study Add menu.
    pub cmd_study_add_replay: &'static str,
    /// Open dialog title.
    pub study_add_replay_title: &'static str,
    // Map section of a replay.
    /// Section heading of a replay's map.
    pub map_heading: &'static str,
    /// Under the minimap: what its lines are.
    pub map_ways: &'static str,
    /// Under the minimap of a map whose ways are not recorded.
    pub map_no_ways: &'static str,
    /// The replay's map is not in the table.
    pub map_unknown: &'static str,
    /// A clock position: one o'clock.
    pub map_clock_one: &'static str,
    /// A clock position. {0} = hour (2 to 12).
    pub map_clock: &'static str,
    /// Where a player starts. {0} = player, {1} = clock position.
    pub map_start: &'static str,
    /// Two players side by side.
    pub map_horizontal: &'static str,
    /// Two players one above the other.
    pub map_vertical: &'static str,
    /// Two players across the map.
    pub map_diagonal: &'static str,
    /// Subheading. {0} = player.
    pub map_scouting: &'static str,
    /// Worker trip to see each main. {0} = list of clock → time.
    pub map_sees: &'static str,
    /// Fastest order. {0} = clock positions in order, {1} = average time.
    pub map_order: &'static str,
    /// The replay's scout. {0} = time it left, {1} = clock positions it went to.
    pub map_scout_left: &'static str,
    /// The replay's scout went to no base. {0} = time it left.
    pub map_scout_nowhere: &'static str,
    /// Went straight. {0} = time it saw the enemy main.
    pub map_scout_straight: &'static str,
    /// {0} = time it saw the enemy main, {1} = time going straight, {2} = difference.
    pub map_scout_detour: &'static str,
    /// {0} = time going straight.
    pub map_scout_missed: &'static str,
    /// Subheading. {0} = player.
    pub map_defence: &'static str,
    /// Worker trip from each base into the main. {0} = list of clock → time.
    pub map_arrives: &'static str,
    /// {0}, {1} = clock positions.
    pub map_alike: &'static str,
    /// Subheading. {0}, {1} = players.
    pub map_attack: &'static str,
    /// Route. {0} = list of unit times.
    pub map_nat_nat: &'static str,
    /// Route. {0} = list of unit times.
    pub map_main_main: &'static str,
    /// A trip without a reliable time.
    pub map_no_time: &'static str,
    /// A trip the measurement never finished.
    pub map_unreached: &'static str,
    /// The panel's Map tab.
    pub editor_tab_map: &'static str,
    /// Label of the place of a building.
    pub editor_place: &'static str,
    /// A place: the player's main base.
    pub place_main: &'static str,
    /// A place: the player's natural expansion.
    pub place_natural: &'static str,
    /// A place: the middle of the map.
    pub place_middle: &'static str,
    /// A place: the enemy's natural expansion.
    pub place_enemy_natural: &'static str,
    /// A place: the enemy's main base.
    pub place_enemy_main: &'static str,
    /// Tabs: the half of a file that shows its map.
    pub big_map_tab: &'static str,
    /// Tabs: button that shows both halves of a file.
    pub big_map_side_by_side: &'static str,
    /// Editor panel: opens the big map.
    pub big_map_open: &'static str,
    /// Big map: shows the building chosen in the timeline.
    pub big_map_to_timeline: &'static str,
    /// Big map: shows the ways of the scouts.
    pub big_map_scouting: &'static str,
    /// Big map: shows the names of the buildings.
    pub big_map_names: &'static str,
    /// Big map: shows the lines between tiles.
    pub big_map_grid: &'static str,
    /// Big map: help of a button.
    pub big_map_zoom_in: &'static str,
    /// Big map: help of a button.
    pub big_map_zoom_out: &'static str,
    /// Big map: help of a button.
    pub big_map_fit: &'static str,
    /// Big map: help of a button.
    pub big_map_play: &'static str,
    /// Big map: help of a button.
    pub big_map_pause: &'static str,
    /// Big map: help of a button.
    pub big_map_speed: &'static str,
    /// Big map: no building is chosen.
    pub big_map_choose: &'static str,
    /// Big map, layer: the units.
    pub big_map_units: &'static str,
    /// Big map, details of a unit: its rally point.
    pub big_map_rally: &'static str,
    /// Big map, details of a unit without a rally point.
    pub big_map_no_rally: &'static str,
    /// Big map, notice: the places were in a replay that is not found.
    pub big_map_no_replay: &'static str,
    /// Status bar with only the map shown.
    pub big_map_hint: &'static str,
    /// Big map: heading of the list. {0} = time, {1} = how many.
    pub big_map_built: &'static str,
    /// Big map: {0} = when a building starts, {1} = when it is finished.
    pub big_map_times: &'static str,
    /// Big map: the building a player starts with.
    pub big_map_start_building: &'static str,
    /// Big map: {0} = when a building landed.
    pub big_map_landed: &'static str,
    /// Big map: {0}, {1} = the tile, {2}, {3} = columns and rows.
    pub big_map_tile: &'static str,
    /// Big map: only the place of a building is known.
    pub big_map_approximate: &'static str,
    /// Big map: the game does not record the tile of a building.
    pub big_map_deduced: &'static str,
    /// Big map: {0} = when a building stopped being there.
    pub big_map_gone: &'static str,
    /// Big map: {0} = buildings that cannot be drawn.
    pub big_map_placeless: &'static str,
    /// Big map: the game's graphics are missing.
    pub big_map_no_game: &'static str,
    /// Big map: the layer with the distances between bases.
    pub big_map_distances: &'static str,
    /// When a scout with no known way left.
    pub big_map_scout_left: &'static str,
    /// A scout that was not sent to another base, or whose way was not measured.
    pub big_map_scout_no_way: &'static str,
    /// When a scout leaves and arrives.
    pub big_map_scout_times: &'static str,
    /// Where a scout leaves and arrives, in pixels.
    pub big_map_scout_way: &'static str,
    /// The length of the way of a scout.
    pub big_map_scout_length: &'static str,
    /// Big map: a scout's trip; {0} = when it leaves, {1} = when it arrives, {2} = tiles.
    pub big_map_scout_trip: &'static str,
    /// The Maps space of the side bar.
    pub panel_maps: &'static str,
    /// Menu: shows the Maps space.
    pub cmd_show_maps: &'static str,
    /// Maps: the empty search box.
    pub maps_search_hint: &'static str,
    /// Maps: nothing is found.
    pub maps_none: &'static str,
    /// Maps: the filter of those on the ladder before.
    pub maps_earlier: &'static str,
    /// Maps: the filter of those never on the ladder.
    pub maps_never: &'static str,
    /// Maps: over the maps opened last.
    pub maps_seen: &'static str,
    /// Maps: {0} of {1}.
    pub maps_count: &'static str,
    /// Maps: before what the maps are sorted by.
    pub maps_sort: &'static str,
    /// Maps: sorts them by the ladder.
    pub maps_by_ladder: &'static str,
    /// Maps: sorts them by their names.
    pub maps_by_name: &'static str,
    /// Maps: sorts them by how near the mains are.
    pub maps_by_near: &'static str,
    /// Maps: shows them as pictures.
    pub maps_gallery: &'static str,
    /// Maps: shows them in a table.
    pub maps_table: &'static str,
    /// Maps: the maps on the ladder now; {0} = season, {1} = how many.
    pub maps_group_season: &'static str,
    /// Maps: maps that were on the ladder; {0} = how many.
    pub maps_group_ladder: &'static str,
    /// Maps: maps that were never on the ladder; {0} = how many.
    pub maps_group_other: &'static str,
    /// Maps: the author is not known.
    pub maps_author_unknown: &'static str,
    /// Maps: tiles between the two mains nearest each other.
    pub maps_near: &'static str,
    /// Maps: no trip over the ground was measured.
    pub maps_unmeasured: &'static str,
    /// Maps, table: the name.
    pub maps_col_map: &'static str,
    /// Maps, table: the seasons on the ladder.
    pub maps_col_seasons: &'static str,
    /// Maps, table: tiles between the two mains nearest each other.
    pub maps_col_near: &'static str,
    /// Maps: first and last seasons on the ladder.
    pub maps_season_range: &'static str,
    /// Status bar over the maps found.
    pub maps_hint: &'static str,
    /// Status bar while a map is open.
    pub maps_sheet_hint: &'static str,
    /// Open map: goes back to the maps found.
    pub maps_back: &'static str,
    /// Open map: how many players.
    pub maps_player_count: &'static str,
    /// Open map: its seasons on the ladder.
    pub maps_on_ladder: &'static str,
    /// Open map: it was never on the ladder.
    pub maps_never_on_ladder: &'static str,
    /// Open map: leaves it in a tab.
    pub maps_open: &'static str,
    /// Open map: help of the button that leaves it in a tab.
    pub maps_open_tip: &'static str,
    /// Open map: help of the button of the map before.
    pub maps_previous: &'static str,
    /// Open map: help of the button of the map after.
    pub maps_next: &'static str,
    /// Open map: the part with what is known of it.
    pub maps_info: &'static str,
    /// Open map: over its facts.
    pub maps_facts: &'static str,
    /// Open map: the name in its file, when players know it by another.
    pub maps_original: &'static str,
    /// Open map: which of those with the same name.
    pub maps_variants: &'static str,
    /// Open map: which of the maps with the same name; {0} = number, {1} = how many.
    pub maps_variant: &'static str,
    /// Open map: it has no seasons on the ladder.
    pub maps_never_there: &'static str,
    /// Open map: the two mains nearest each other.
    pub maps_near_label: &'static str,
    /// Open map: tiles between the two mains nearest each other.
    pub maps_nearest: &'static str,
    /// Open map: over the start locations and naturals.
    pub maps_places: &'static str,
    /// Open map: over its file.
    pub maps_file: &'static str,
    /// Open map: there is no file to download.
    pub maps_no_file: &'static str,
    /// Maps: the filter that shows every map.
    pub maps_all: &'static str,
    /// Map card: who made it.
    pub maps_author: &'static str,
    /// Map card: the author is not known.
    pub maps_no_author: &'static str,
    /// Map card: how many players.
    pub maps_players: &'static str,
    /// Map card: its size.
    pub maps_size: &'static str,
    /// Map card: width and height in tiles.
    pub maps_size_tiles: &'static str,
    /// Map card: its tileset.
    pub maps_tileset: &'static str,
    /// Map card: its time on the ladder.
    pub maps_ladder: &'static str,
    /// Map card: the only season it was on the ladder.
    pub maps_season: &'static str,
    /// Map card: heading of the description.
    pub maps_description: &'static str,
    /// Map card: there is no description.
    pub maps_no_description: &'static str,
    /// Map card: heading of the download, and title of its messages.
    pub maps_download_title: &'static str,
    /// Map card: downloads the file; {0} = its size.
    pub maps_download: &'static str,
    /// Map card: the file is on its way.
    pub maps_downloading: &'static str,
    /// Map card: copies the address of the file.
    pub maps_copy_link: &'static str,
    /// Notice after copying the address of a map.
    pub maps_link_copied: &'static str,
    /// Title of the dialog that saves a map.
    pub maps_save_title: &'static str,
    /// Notice after a download; {0} = its path.
    pub maps_downloaded: &'static str,
    /// A failed download; {0} = the reason.
    pub maps_download_error: &'static str,
    /// Why a download was not saved.
    pub maps_wrong_file: &'static str,
    /// The Players space of the side bar.
    pub panel_players: &'static str,
    /// Menu: shows the Players space.
    pub cmd_show_players: &'static str,
    /// Players: the empty search box.
    pub players_search_hint: &'static str,
    /// Players: the Korean ranking, and who is in it.
    pub players_korean: &'static str,
    /// Players: over the filter by region.
    pub players_region: &'static str,
    /// Players: over the filter by race.
    pub players_race: &'static str,
    /// Players: the filter that shows every race or server.
    pub players_all: &'static str,
    /// Players: the filter that shows every region.
    pub players_world: &'static str,
    /// Players: a country and a gateway.
    pub players_korea: &'static str,
    /// Players: a region and a gateway.
    pub players_europe: &'static str,
    /// Players: a region.
    pub players_north_america: &'static str,
    /// Players: a region.
    pub players_south_america: &'static str,
    /// Players: over those whose card was seen last.
    pub players_seen: &'static str,
    /// Players: the title of the Korean ranking.
    pub players_korea_title: &'static str,
    /// Players: the title of the ranking of the league.
    pub players_bsl_title: &'static str,
    /// Players: what the Korean ranking is by.
    pub players_korea_about: &'static str,
    /// Players: who is in the ranking of the league.
    pub players_bsl_about: &'static str,
    /// Players: how old a ranking is; {0} = the time.
    pub players_updated: &'static str,
    /// A length of time; {0} = minutes.
    pub players_minutes: &'static str,
    /// A length of time; {0} = hours.
    pub players_hours: &'static str,
    /// A length of time; {0} = days.
    pub players_days: &'static str,
    /// Players: downloads the rankings or reads the games again.
    pub players_update: &'static str,
    /// Players, a column: the player.
    pub players_col_player: &'static str,
    /// Players, a column: the name in Korean.
    pub players_col_name: &'static str,
    /// Players, a column: the country.
    pub players_col_country: &'static str,
    /// Players, a column: games played.
    pub players_col_games: &'static str,
    /// Players, a column: the share of games won.
    pub players_col_wins: &'static str,
    /// Players, a column: what the last match did to the rating.
    pub players_col_change: &'static str,
    /// Players, a column: games won and lost.
    pub players_col_record: &'static str,
    /// Players, a column: when a game was.
    pub players_col_date: &'static str,
    /// Players, a column: where a game was.
    pub players_col_server: &'static str,
    /// Players, a column: the map.
    pub players_col_map: &'static str,
    /// Players, a column: the races and the rival.
    pub players_col_rival: &'static str,
    /// Players, a column: how long a game was.
    pub players_col_length: &'static str,
    /// Players, a column: who won.
    pub players_col_result: &'static str,
    /// Players: an account that can be of someone else.
    pub players_to_confirm: &'static str,
    /// Players: how many accounts, when it is one.
    pub players_account: &'static str,
    /// Players: how many accounts; {0} = the number.
    pub players_accounts: &'static str,
    /// Players: under the Korean ranking.
    pub players_past_note: &'static str,
    /// Players: nobody goes with the search.
    pub players_none: &'static str,
    /// Players: there are no rankings on this PC yet.
    pub players_empty: &'static str,
    /// Players: the rankings are being downloaded.
    pub players_loading: &'static str,
    /// Players: the rankings could not be downloaded; {0} = why.
    pub players_ranking_problem: &'static str,
    /// Players: looks for the accounts with a nick; {0} = the nick.
    pub players_find: &'static str,
    /// Players: under the name of a nick looked for.
    pub players_any_nick: &'static str,
    /// Players: other names of a player; {0} = the names.
    pub players_also: &'static str,
    /// Players: goes back to the ranking.
    pub players_back: &'static str,
    /// Players, a figure: the rating in the league.
    pub players_rating: &'static str,
    /// Players, a figure: the highest rating.
    pub players_peak: &'static str,
    /// Players, a figure: games won and lost in the league.
    pub players_record: &'static str,
    /// Players, a figure: when they last played.
    pub players_last_match: &'static str,
    /// Players, a figure: the place on the 1v1 ladder.
    pub players_place: &'static str,
    /// Players: a place; {0} = the number.
    pub players_place_number: &'static str,
    /// Players, a figure: games won and lost this season.
    pub players_season: &'static str,
    /// Players, a figure: the share of games won.
    pub players_wins: &'static str,
    /// Players, a figure: games played in all.
    pub players_played: &'static str,
    /// Players: no account is known on a server.
    pub players_no_account: &'static str,
    /// Players: the account has no place on the ladder.
    pub players_not_this_season: &'static str,
    /// Players: the figures are of the season before.
    pub players_past_season: &'static str,
    /// Players: how an account is known.
    pub players_deduced: &'static str,
    /// Players: how an account is known.
    pub players_same_name: &'static str,
    /// Players: how an account is known.
    pub players_unconfirmed: &'static str,
    /// Players: over a button that looks for the name.
    pub players_unknown: &'static str,
    /// Players: over the games.
    pub players_recent: &'static str,
    /// Players: the filter that shows the games against every race.
    pub players_any_race: &'static str,
    /// Players: between two races.
    pub players_versus: &'static str,
    /// Players: the result of a game.
    pub players_win: &'static str,
    /// Players: the result of a game.
    pub players_loss: &'static str,
    /// Players: opens a replay.
    pub players_open: &'static str,
    /// Players: saves a replay.
    pub players_keep: &'static str,
    /// Players: a replay is being downloaded.
    pub players_downloading: &'static str,
    /// Players: the server has not the replay any more.
    pub players_replay_gone: &'static str,
    /// Players: the replay cannot be asked for now.
    pub players_replay_closed: &'static str,
    /// Players: the games are being read.
    pub players_loading_games: &'static str,
    /// Players: the filter that shows the games of both servers.
    pub players_any_server: &'static str,
    /// Players: those on the side of the player; {0} is their names.
    pub players_with: &'static str,
    /// Players: none of the games read goes with the filters, and there are more.
    pub players_none_so_far: &'static str,
    /// Players: goes on looking among older games.
    pub players_older: &'static str,
    /// Players: there are no games.
    pub players_no_games: &'static str,
    /// Players: the page before.
    pub players_previous: &'static str,
    /// Players: the page after.
    pub players_next: &'static str,
    /// Players: what a page shows; {0}, {1} = first and last, {2} = how many there are.
    pub players_range: &'static str,
    /// Players: asks again for what failed.
    pub players_retry: &'static str,
    /// Players: a server did not answer; {0} = which one, {1} = why.
    pub players_server_problem: &'static str,
    /// Players: the game is needed and is not open.
    pub players_game_closed: &'static str,
    /// Players: the game is open and does not answer.
    pub players_game_silent: &'static str,
    /// Players: a server was asked too much.
    pub players_busy: &'static str,
    /// Players: the server has not the replay any more.
    pub players_no_replay: &'static str,
    /// Players: a column, and the title of a message.
    pub players_replay_title: &'static str,
    /// Players: a replay could not be downloaded; {0} = why.
    pub players_replay_problem: &'static str,
    /// Title of the dialog that saves a replay.
    pub players_save_title: &'static str,
    /// Players: a replay was saved; {0} = where.
    pub players_kept: &'static str,
    /// Status bar over the ranking.
    pub players_list_hint: &'static str,
    /// Status bar over a card.
    pub players_hint: &'static str,
    /// A day of this year, as Windows writes dates.
    pub date_picture: &'static str,
    /// A day of another year, as Windows writes dates.
    pub date_picture_year: &'static str,
    /// Distances: a player's main base, in few letters.
    pub ways_main: &'static str,
    /// Distances: a player's natural expansion, in few letters.
    pub ways_natural: &'static str,
    /// Distances: over the place they are seen from.
    pub ways_from: &'static str,
    /// Distances: over the places they go to.
    pub ways_to: &'static str,
    /// Distances: button to go the other way.
    pub ways_swap: &'static str,
    /// Distances: help of the button to go the other way.
    pub ways_swap_tip: &'static str,
    /// Distances: {0} = tiles.
    pub ways_tiles: &'static str,
    /// Distances: head of the column with the lengths.
    pub ways_tiles_column: &'static str,
    /// Distances: head of the column with the times.
    pub ways_time_column: &'static str,
    /// Distances: box to have a speed upgrade; {0} = the upgrade.
    pub ways_with: &'static str,
    /// Distances: button to tell the times with everything.
    pub ways_exact: &'static str,
    /// Distances: help of that button.
    pub ways_exact_tip: &'static str,
    /// Distances: button to tell the times by the top speed alone.
    pub ways_speed_only: &'static str,
    /// Distances: help of that button.
    pub ways_speed_only_tip: &'static str,
    /// Distances: the unit chosen flies.
    pub ways_flies: &'static str,
    /// Distances: the unit chosen goes over the ground.
    pub ways_walks: &'static str,
    /// Distances: {0} = time, {1} = frames.
    pub ways_time: &'static str,
    /// Distances: {0} = pixels, {1} = tiles.
    pub ways_length: &'static str,
    /// Distances: {0} = time at the top speed, {1} = what the start and the turns add.
    pub ways_parts: &'static str,
    /// Distances: {0} = time with everything, when only the speed is shown.
    pub ways_whole: &'static str,
    /// Distances: {0} = point it leaves from, {1} = point it gets to.
    pub ways_points: &'static str,
    /// Distances: how the trip is known.
    pub ways_measured: &'static str,
    /// Distances: how the trip is known.
    pub ways_reversed: &'static str,
    /// Distances: how the trip is known.
    pub ways_reckoned: &'static str,
    /// Distances: how the trip is known.
    pub ways_no_drawing: &'static str,
    /// Distances: the map has no measured trips.
    pub ways_no_map: &'static str,
    /// Distances: in the place of the time of a trip with none.
    pub ways_not_measured: &'static str,
    /// Distances: a trip with no reliable time.
    pub ways_unknown: &'static str,
    /// Distances: the map has fewer than two start locations.
    pub ways_no_starts: &'static str,
    /// Open dialog: map files.
    pub open_filter_maps: &'static str,
    /// Status bar with a map file.
    pub map_file_hint: &'static str,
    /// Notice: a command that needs a game, on a map file.
    pub map_file_only: &'static str,
    /// {0} and {1} = width and height of a map, {2} = start locations.
    pub map_file_summary: &'static str,
    /// Details of a map file: its trips are measured.
    pub map_file_measured: &'static str,
    /// Details of a map file: its trips are not measured.
    pub map_file_unmeasured: &'static str,
    /// {0} = why a map file could not be read.
    pub map_file_error: &'static str,
    /// A map file could not be read.
    pub map_file_not_a_map: &'static str,
    /// A map file could not be read.
    pub map_file_damaged: &'static str,
    /// A map file could not be read.
    pub map_file_compression: &'static str,
    /// A map file could not be read.
    pub map_file_size: &'static str,
    /// Tabs: help of the half that shows the map.
    pub tip_tab_map: &'static str,
    /// Tabs: help of the button that shows both halves.
    pub tip_side_by_side: &'static str,
    /// Map tab: label of the map chosen.
    pub plan_map: &'static str,
    /// Map tab: label of the player's start location.
    pub plan_you: &'static str,
    /// Map tab: label of the enemy's start location.
    pub plan_enemy: &'static str,
    /// Map tab: what the numbers of the start locations are.
    pub plan_clock_hint: &'static str,
    /// Map tab: what the lines of the minimap are.
    pub plan_ways: &'static str,
    /// Map tab: what the line of the minimap is when the scout goes straight to the enemy.
    pub plan_way_straight: &'static str,
    /// Map tab: the ground and the ways of the map are not recorded.
    pub plan_no_ground: &'static str,
    /// Map tab: heading of the scouting.
    pub plan_scouting: &'static str,
    /// Map tab: no step sends a scout.
    pub plan_no_scout: &'static str,
    /// Map tab: {0} = time of a worker's straight trip.
    pub plan_scout_trip: &'static str,
    /// Map tab: {0} = when the scout leaves, {1} = bases and when it sees each.
    pub plan_scout_order: &'static str,
    /// Map tab: {0} = when the scout leaves, {1} = when it sees the enemy.
    pub plan_scout_straight: &'static str,
    /// Map tab: {0} = when the scout leaves; its trip has no time.
    pub plan_scout_no_time: &'static str,
    /// Map tab: heading of the arrival of the first units.
    pub plan_attack: &'static str,
    /// Map tab: {0} = unit, {1} = when it is ready, {2} = when it arrives.
    pub plan_arrival: &'static str,
    /// Map tab: {0} = unit, {1} = when it is ready; its trip has no time.
    pub plan_arrival_unknown: &'static str,
    /// Map tab: what the arrival times take for granted.
    pub plan_attack_note: &'static str,
    /// Map tab: heading of the buildings by place.
    pub plan_buildings: &'static str,
    /// Map tab: {0} = number of buildings with no place.
    pub plan_no_place: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every message of a catalog with its field name, for the checks below.
    fn messages(c: &Catalog) -> Vec<(&'static str, &'static str)> {
        vec![
            ("view_common", c.view_common),
            ("view_separate", c.view_separate),
            ("filter_workers", c.filter_workers),
            ("filter_units", c.filter_units),
            ("filter_buildings", c.filter_buildings),
            ("filter_research", c.filter_research),
            ("filter_cancelled", c.filter_cancelled),
            ("time_limit_none", c.time_limit_none),
            ("time_limit", c.time_limit),
            ("zoom", c.zoom),
            ("no_orders", c.no_orders),
            ("nothing_filtered", c.nothing_filtered),
            ("player_left", c.player_left),
            ("card_detail", c.card_detail),
            ("card_cancelled", c.card_cancelled),
            ("card_lost", c.card_lost),
            ("tip_order", c.tip_order),
            ("tip_done", c.tip_done),
            ("tip_supply", c.tip_supply),
            ("tip_cost", c.tip_cost),
            ("tip_source", c.tip_source),
            ("tip_status", c.tip_status),
            ("tip_player", c.tip_player),
            ("tip_cancelled", c.tip_cancelled),
            ("tip_cancelled_at", c.tip_cancelled_at),
            ("tip_lost", c.tip_lost),
            ("tip_would_finish", c.tip_would_finish),
            ("upgrade_level", c.upgrade_level),
            ("order_time", c.order_time),
            ("cost_minerals", c.cost_minerals),
            ("cost_minerals_gas", c.cost_minerals_gas),
            ("source_build", c.source_build),
            ("source_train", c.source_train),
            ("source_unit_morph", c.source_unit_morph),
            ("source_building_morph", c.source_building_morph),
            ("source_research", c.source_research),
            ("source_merge", c.source_merge),
            ("items_one", c.items_one),
            ("items_other", c.items_other),
            ("hint_common_needs_two", c.hint_common_needs_two),
            ("hint_no_players", c.hint_no_players),
            ("hint_controls", c.hint_controls),
            ("hint_not_1v1", c.hint_not_1v1),
            ("draw_time", c.draw_time),
            ("parse_time", c.parse_time),
            ("startup_time", c.startup_time),
            ("read_not_found", c.read_not_found),
            ("read_denied", c.read_denied),
            ("read_other", c.read_other),
            ("parse_error", c.parse_error),
            ("parse_truncated", c.parse_truncated),
            ("parse_unknown_format", c.parse_unknown_format),
            ("parse_dcl", c.parse_dcl),
            ("parse_zlib", c.parse_zlib),
            ("parse_malformed", c.parse_malformed),
            ("startup_error", c.startup_error),
            ("view_durations", c.view_durations),
            ("tip_duration", c.tip_duration),
            ("menu_file", c.menu_file),
            ("menu_study", c.menu_study),
            ("menu_view", c.menu_view),
            ("menu_language", c.menu_language),
            ("menu_help", c.menu_help),
            ("cmd_new", c.cmd_new),
            ("cmd_open", c.cmd_open),
            ("cmd_recent", c.cmd_recent),
            ("cmd_recent_empty", c.cmd_recent_empty),
            ("cmd_save", c.cmd_save),
            ("cmd_save_as", c.cmd_save_as),
            ("cmd_print", c.cmd_print),
            ("cmd_print_preview", c.cmd_print_preview),
            ("cmd_close", c.cmd_close),
            ("cmd_exit", c.cmd_exit),
            ("cmd_study_new", c.cmd_study_new),
            ("cmd_study_open", c.cmd_study_open),
            ("cmd_study_save", c.cmd_study_save),
            ("cmd_study_save_as", c.cmd_study_save_as),
            ("cmd_study_add", c.cmd_study_add),
            ("cmd_study_close", c.cmd_study_close),
            ("cmd_view_common", c.cmd_view_common),
            ("cmd_view_separate", c.cmd_view_separate),
            ("cmd_vertical", c.cmd_vertical),
            ("cmd_horizontal", c.cmd_horizontal),
            ("cmd_durations", c.cmd_durations),
            ("cmd_time_limit", c.cmd_time_limit),
            ("cmd_zoom_in", c.cmd_zoom_in),
            ("cmd_zoom_out", c.cmd_zoom_out),
            ("cmd_zoom_reset", c.cmd_zoom_reset),
            ("cmd_shortcuts", c.cmd_shortcuts),
            ("cmd_about", c.cmd_about),
            ("not_available", c.not_available),
            ("shortcuts_title", c.shortcuts_title),
            ("shortcuts_text", c.shortcuts_text),
            ("filters", c.filters),
            ("open_title", c.open_title),
            ("open_button", c.open_button),
            ("open_filter_replays", c.open_filter_replays),
            ("open_filter_all", c.open_filter_all),
            ("folder_title", c.folder_title),
            ("folder_button", c.folder_button),
            ("panel_explorer", c.panel_explorer),
            ("panel_explorer_tip", c.panel_explorer_tip),
            ("panel_study", c.panel_study),
            ("explorer_change_folder", c.explorer_change_folder),
            ("explorer_refresh", c.explorer_refresh),
            ("explorer_collapse", c.explorer_collapse),
            ("explorer_hide", c.explorer_hide),
            ("explorer_missing", c.explorer_missing),
            ("explorer_empty", c.explorer_empty),
            ("folder_count", c.folder_count),
            ("more_players", c.more_players),
            ("details_new_window", c.details_new_window),
            ("study_none", c.study_none),
            ("study_hint", c.study_hint),
            ("tab_close", c.tab_close),
            ("start_subtitle", c.start_subtitle),
            ("start_recent", c.start_recent),
            ("start_recent_empty", c.start_recent_empty),
            ("start_begin", c.start_begin),
            ("start_open", c.start_open),
            ("start_open_hint", c.start_open_hint),
            ("start_browse", c.start_browse),
            ("start_new_bo", c.start_new_bo),
            ("start_new_bo_hint", c.start_new_bo_hint),
            ("start_open_study", c.start_open_study),
            ("start_open_study_hint", c.start_open_study_hint),
            ("start_new_study", c.start_new_study),
            ("start_new_study_hint", c.start_new_study_hint),
            ("start_drop", c.start_drop),
            ("menu_database", c.menu_database),
            ("panel_database", c.panel_database),
            ("tip_study_new", c.tip_study_new),
            ("tip_study_open", c.tip_study_open),
            ("tip_study_add", c.tip_study_add),
            ("tip_study_export", c.tip_study_export),
            ("tip_db_download", c.tip_db_download),
            ("tip_db_add_to_study", c.tip_db_add_to_study),
            ("tip_db_add_mine", c.tip_db_add_mine),
            ("tip_db_suggest", c.tip_db_suggest),
            ("cmd_study_any_race", c.cmd_study_any_race),
            ("cmd_study_export", c.cmd_study_export),
            ("cmd_show_study", c.cmd_show_study),
            ("cmd_show_database", c.cmd_show_database),
            ("cmd_db_download", c.cmd_db_download),
            ("cmd_db_add_mine", c.cmd_db_add_mine),
            ("cmd_db_add_to_study", c.cmd_db_add_to_study),
            ("cmd_db_suggest", c.cmd_db_suggest),
            ("cmd_db_open_folder", c.cmd_db_open_folder),
            ("study_race", c.study_race),
            ("study_untitled", c.study_untitled),
            ("study_missing", c.study_missing),
            ("study_linked", c.study_linked),
            ("study_none_open", c.study_none_open),
            ("study_missing_file", c.study_missing_file),
            ("study_package", c.study_package),
            ("study_new_title", c.study_new_title),
            ("study_open_title", c.study_open_title),
            ("study_open_button", c.study_open_button),
            ("study_save_as_title", c.study_save_as_title),
            ("study_export_title", c.study_export_title),
            ("study_add_title", c.study_add_title),
            ("study_add_button", c.study_add_button),
            ("filter_study", c.filter_study),
            ("filter_study_package", c.filter_study_package),
            ("filter_studies_all", c.filter_studies_all),
            ("db_no_release", c.db_no_release),
            ("db_bad_checksum", c.db_bad_checksum),
            ("db_bad_archive", c.db_bad_archive),
            ("db_mine", c.db_mine),
            ("db_empty", c.db_empty),
            ("db_no_match", c.db_no_match),
            ("db_not_official", c.db_not_official),
            ("db_beats", c.db_beats),
            ("db_beaten_by", c.db_beaten_by),
            ("db_not_downloaded", c.db_not_downloaded),
            ("db_search_hint", c.db_search_hint),
            ("db_need_bo", c.db_need_bo),
            ("db_select_first", c.db_select_first),
            ("db_suggest_opened", c.db_suggest_opened),
            ("db_suggest_clipboard", c.db_suggest_clipboard),
            ("db_checking", c.db_checking),
            ("db_download_title", c.db_download_title),
            ("study_opened_msg", c.study_opened_msg),
            ("added_to_study_msg", c.added_to_study_msg),
            ("added_to_study_root", c.added_to_study_root),
            ("removed_from_study_msg", c.removed_from_study_msg),
            ("study_exported_msg", c.study_exported_msg),
            ("study_summary_msg", c.study_summary_msg),
            ("study_not_study", c.study_not_study),
            ("study_newer", c.study_newer),
            ("study_bad_line", c.study_bad_line),
            ("db_official_summary_msg", c.db_official_summary_msg),
            ("db_added_msg", c.db_added_msg),
            ("db_up_to_date_msg", c.db_up_to_date_msg),
            ("db_installed_msg", c.db_installed_msg),
            ("db_download_error_msg", c.db_download_error_msg),
            ("cmd_change_folder", c.cmd_change_folder),
            ("cmd_new_window", c.cmd_new_window),
            ("cmd_explorer", c.cmd_explorer),
            ("cmd_refresh", c.cmd_refresh),
            ("open_filter_known", c.open_filter_known),
            ("open_filter_bo", c.open_filter_bo),
            ("save_title", c.save_title),
            ("save_button", c.save_button),
            ("saved", c.saved),
            ("save_error", c.save_error),
            ("bo_not_bo", c.bo_not_bo),
            ("bo_newer", c.bo_newer),
            ("bo_bad_step", c.bo_bad_step),
            ("bo_unknown_item", c.bo_unknown_item),
            ("bo_steps", c.bo_steps),
            ("menu_edit", c.menu_edit),
            ("cmd_undo", c.cmd_undo),
            ("cmd_redo", c.cmd_redo),
            ("cmd_delete_step", c.cmd_delete_step),
            ("cmd_editor", c.cmd_editor),
            ("untitled", c.untitled),
            ("save_changes", c.save_changes),
            ("editor_build_order", c.editor_build_order),
            ("editor_title", c.editor_title),
            ("editor_matchup", c.editor_matchup),
            ("editor_tags", c.editor_tags),
            ("editor_notes", c.editor_notes),
            ("editor_step", c.editor_step),
            ("editor_step_none", c.editor_step_none),
            ("editor_step_hidden", c.editor_step_hidden),
            ("editor_step_hint", c.editor_step_hint),
            ("editor_time", c.editor_time),
            ("editor_frame", c.editor_frame),
            ("editor_supply", c.editor_supply),
            ("editor_note", c.editor_note),
            ("editor_delete", c.editor_delete),
            ("editor_duplicate", c.editor_duplicate),
            ("editor_add", c.editor_add),
            ("group_units", c.group_units),
            ("group_buildings", c.group_buildings),
            ("group_research", c.group_research),
            ("editor_bad_time", c.editor_bad_time),
            ("editor_bad_frame", c.editor_bad_frame),
            ("fact_speed", c.fact_speed),
            ("fact_speed_value", c.fact_speed_value),
            ("fact_size", c.fact_size),
            ("fact_size_unit", c.fact_size_unit),
            ("fact_size_building", c.fact_size_building),
            ("size_small", c.size_small),
            ("size_medium", c.size_medium),
            ("size_large", c.size_large),
            ("fact_faster", c.fact_faster),
            ("fact_damage", c.fact_damage),
            ("fact_damage_levels", c.fact_damage_levels),
            ("fact_armor", c.fact_armor),
            ("fact_armor_levels", c.fact_armor_levels),
            ("fact_all_shields", c.fact_all_shields),
            ("fact_range", c.fact_range),
            ("fact_sight", c.fact_sight),
            ("fact_energy", c.fact_energy),
            ("fact_cooldown", c.fact_cooldown),
            ("fact_capacity", c.fact_capacity),
            ("fact_transport", c.fact_transport),
            ("fact_sieged", c.fact_sieged),
            ("fact_ground", c.fact_ground),
            ("fact_air", c.fact_air),
            ("fact_attack", c.fact_attack),
            ("fact_attack_label", c.fact_attack_label),
            ("fact_use", c.fact_use),
            ("fact_use_energy", c.fact_use_energy),
            ("item_time", c.item_time),
            ("anim_warp", c.anim_warp),
            ("anim_construct", c.anim_construct),
            ("anim_unit", c.anim_unit),
            ("bo_empty", c.bo_empty),
            ("origin_replay", c.origin_replay),
            ("origin_edited", c.origin_edited),
            ("origin_scratch", c.origin_scratch),
            ("badge_replay", c.badge_replay),
            ("badge_edited", c.badge_edited),
            ("editor_replay", c.editor_replay),
            ("editor_replay_text", c.editor_replay_text),
            ("editor_bad_supply", c.editor_bad_supply),
            ("supply_differs", c.supply_differs),
            ("supply_over", c.supply_over),
            ("needs_unit", c.needs_unit),
            ("needs_tech", c.needs_tech),
            ("needs_source", c.needs_source),
            ("needs_sources", c.needs_sources),
            ("needs_parent", c.needs_parent),
            ("needs_level", c.needs_level),
            ("filter_failed", c.filter_failed),
            ("status_rejected", c.status_rejected),
            ("status_blocked", c.status_blocked),
            ("status_impossible", c.status_impossible),
            ("card_failed", c.card_failed),
            ("reason_rejected", c.reason_rejected),
            ("reason_blocked", c.reason_blocked),
            ("reason_impossible", c.reason_impossible),
            ("repeats", c.repeats),
            ("btn_add_opponent", c.btn_add_opponent),
            ("not_saved_yet", c.not_saved_yet),
            ("btn_save", c.btn_save),
            ("btn_save_as", c.btn_save_as),
            ("btn_save_bo", c.btn_save_bo),
            ("btn_cancel", c.btn_cancel),
            ("btn_add", c.btn_add),
            ("btn_create", c.btn_create),
            ("btn_choose_folder", c.btn_choose_folder),
            ("save_what", c.save_what),
            ("save_both", c.save_both),
            ("save_where", c.save_where),
            ("save_pc", c.save_pc),
            ("save_pc_sub", c.save_pc_sub),
            ("save_study", c.save_study),
            ("save_study_sub", c.save_study_sub),
            ("save_study_none", c.save_study_none),
            ("save_study_closed", c.save_study_closed),
            ("save_study_root", c.save_study_root),
            ("save_mine", c.save_mine),
            ("save_mine_sub", c.save_mine_sub),
            ("save_name", c.save_name),
            ("saved_in_study", c.saved_in_study),
            ("newbo_title", c.newbo_title),
            ("newbo_note", c.newbo_note),
            ("addp_title", c.addp_title),
            ("addp_note", c.addp_note),
            ("addp_player", c.addp_player),
            ("player_n", c.player_n),
            ("form_one", c.form_one),
            ("form_two", c.form_two),
            ("form_name", c.form_name),
            ("form_race", c.form_race),
            ("form_color", c.form_color),
            ("rules_ok", c.rules_ok),
            ("calc_title", c.calc_title),
            ("calc_label", c.calc_label),
            ("calc_hint", c.calc_hint),
            ("calc_rate", c.calc_rate),
            ("calc_frames", c.calc_frames),
            ("calc_secs", c.calc_secs),
            ("calc_bad", c.calc_bad),
            ("rule_early", c.rule_early),
            ("why_needs", c.why_needs),
            ("why_warp", c.why_warp),
            ("why_busy", c.why_busy),
            ("why_larva", c.why_larva),
            ("why_tech", c.why_tech),
            ("why_level", c.why_level),
            ("rule_fix_prev", c.rule_fix_prev),
            ("rule_fix_self", c.rule_fix_self),
            ("rule_holds", c.rule_holds),
            ("rules_pushed", c.rules_pushed),
            ("rules_bad", c.rules_bad),
            ("confirm_title", c.confirm_title),
            ("btn_yes", c.btn_yes),
            ("btn_no", c.btn_no),
            ("shortcuts_groups", c.shortcuts_groups),
            ("about_desc", c.about_desc),
            ("about_version", c.about_version),
            ("about_by", c.about_by),
            ("about_license", c.about_license),
            ("about_repo", c.about_repo),
            ("about_contact", c.about_contact),
            ("btn_close", c.btn_close),
            ("print_lines", c.print_lines),
            ("print_main_line", c.print_main_line),
            ("print_all_lines", c.print_all_lines),
            ("change_color", c.change_color),
            ("color_title", c.color_title),
            ("editor_players", c.editor_players),
            ("editor_players_hint", c.editor_players_hint),
            ("editor_add_opponent", c.editor_add_opponent),
            ("cmd_retime", c.cmd_retime),
            ("retimed", c.retimed),
            ("retime_replay", c.retime_replay),
            ("cmd_var_add", c.cmd_var_add),
            ("cmd_var_branch", c.cmd_var_branch),
            ("cmd_var_promote", c.cmd_var_promote),
            ("cmd_var_delete", c.cmd_var_delete),
            ("var_old_main", c.var_old_main),
            ("var_new_name", c.var_new_name),
            ("var_deleted", c.var_deleted),
            ("var_bad_step", c.var_bad_step),
            ("cmd_proposal_export", c.cmd_proposal_export),
            ("cmd_proposal_import", c.cmd_proposal_import),
            ("cmd_missing_help", c.cmd_missing_help),
            ("proposal_filter", c.proposal_filter),
            ("proposal_export_title", c.proposal_export_title),
            ("proposal_import_title", c.proposal_import_title),
            ("proposal_import_button", c.proposal_import_button),
            ("proposal_exported", c.proposal_exported),
            ("proposal_confirm", c.proposal_confirm),
            ("proposal_imported", c.proposal_imported),
            ("proposal_not_db", c.proposal_not_db),
            ("proposal_save_first", c.proposal_save_first),
            ("missing_help_title", c.missing_help_title),
            ("editor_database", c.editor_database),
            ("key_type", c.key_type),
            ("key_difficulty", c.key_difficulty),
            ("key_era", c.key_era),
            ("key_alias", c.key_alias),
            ("key_counters", c.key_counters),
            ("key_counters_soft", c.key_counters_soft),
            ("key_main_vs", c.key_main_vs),
            ("editor_bad_key", c.editor_bad_key),
            ("key_weak_vs", c.key_weak_vs),
            ("weak_unknown", c.weak_unknown),
            ("weak_edge", c.weak_edge),
            ("cmd_edit_help", c.cmd_edit_help),
            ("help_needs_copy", c.help_needs_copy),
            ("help_not_created", c.help_not_created),
            ("help_opened", c.help_opened),
            ("key_map_strong", c.key_map_strong),
            ("key_map_weak", c.key_map_weak),
            ("key_checkpoint", c.key_checkpoint),
            ("key_scout", c.key_scout),
            ("key_reference", c.key_reference),
            ("key_contributor", c.key_contributor),
            ("var_shared_steps", c.var_shared_steps),
            ("rename_title", c.rename_title),
            ("rename_confirm", c.rename_confirm),
            ("rename_save_first", c.rename_save_first),
            ("renamed_id", c.renamed_id),
            ("editor_tab_properties", c.editor_tab_properties),
            ("editor_tab_help", c.editor_tab_help),
            ("editor_edit_help", c.editor_edit_help),
            ("help_preview_hint", c.help_preview_hint),
            ("help_none", c.help_none),
            ("cmd_identify", c.cmd_identify),
            ("identify_title", c.identify_title),
            ("identify_steps", c.identify_steps),
            ("identify_summary", c.identify_summary),
            ("identify_not_written", c.identify_not_written),
            ("cmd_suggest", c.cmd_suggest),
            ("sug_title", c.sug_title),
            ("sug_steps", c.sug_steps),
            ("sug_ask", c.sug_ask),
            ("sug_branch_note", c.sug_branch_note),
            ("sug_none", c.sug_none),
            ("sug_applied", c.sug_applied),
            ("sug_needs_copy", c.sug_needs_copy),
            ("sug_time", c.sug_time),
            ("sug_add", c.sug_add),
            ("sug_rare", c.sug_rare),
            ("sug_swap", c.sug_swap),
            ("sug_branch", c.sug_branch),
            ("sug_evidence", c.sug_evidence),
            ("cmd_propose_official", c.cmd_propose_official),
            ("cmd_github_sign_in", c.cmd_github_sign_in),
            ("cmd_github_sign_out", c.cmd_github_sign_out),
            ("github_title", c.github_title),
            ("github_code", c.github_code),
            ("github_waiting", c.github_waiting),
            ("github_signed_in", c.github_signed_in),
            ("github_signed_out", c.github_signed_out),
            ("propose_title", c.propose_title),
            ("propose_confirm", c.propose_confirm),
            ("propose_sent", c.propose_sent),
            ("propose_not_official", c.propose_not_official),
            ("cmd_my_proposals", c.cmd_my_proposals),
            ("my_proposals_head", c.my_proposals_head),
            ("my_proposals_open", c.my_proposals_open),
            ("proposal_open", c.proposal_open),
            ("proposal_merged", c.proposal_merged),
            ("proposal_closed", c.proposal_closed),
            ("propose_conflict", c.propose_conflict),
            ("sug_variation_name", c.sug_variation_name),
            ("identify_unmatched", c.identify_unmatched),
            ("cmd_propose_key", c.cmd_propose_key),
            ("cmd_key_forget", c.cmd_key_forget),
            ("key_title", c.key_title),
            ("key_paste", c.key_paste),
            ("key_bad", c.key_bad),
            ("key_forgotten", c.key_forgotten),
            ("propose_key_confirm", c.propose_key_confirm),
            ("editor_tab_steps", c.editor_tab_steps),
            ("editor_credits", c.editor_credits),
            ("credits_author", c.credits_author),
            ("credits_contributors", c.credits_contributors),
            ("kind_unit", c.kind_unit),
            ("kind_building", c.kind_building),
            ("kind_tech", c.kind_tech),
            ("kind_upgrade", c.kind_upgrade),
            ("type_cheese", c.type_cheese),
            ("type_aggressive", c.type_aggressive),
            ("type_all_in", c.type_all_in),
            ("type_balanced", c.type_balanced),
            ("type_economic", c.type_economic),
            ("type_defensive", c.type_defensive),
            ("difficulty_beginner", c.difficulty_beginner),
            ("difficulty_intermediate", c.difficulty_intermediate),
            ("difficulty_advanced", c.difficulty_advanced),
            ("era_classic", c.era_classic),
            ("era_modern", c.era_modern),
            ("era_both", c.era_both),
            ("hint_tags", c.hint_tags),
            ("hint_notes", c.hint_notes),
            ("hint_alias", c.hint_alias),
            ("hint_counters", c.hint_counters),
            ("hint_maps", c.hint_maps),
            ("hint_checkpoint", c.hint_checkpoint),
            ("hint_scout", c.hint_scout),
            ("hint_reference", c.hint_reference),
            ("bo_by", c.bo_by),
            ("bo_improved", c.bo_improved),
            ("btn_print", c.btn_print),
            ("print_hint", c.print_hint),
            ("print_footer", c.print_footer),
            ("print_failed", c.print_failed),
            ("print_empty", c.print_empty),
            ("print_title", c.print_title),
            ("print_note", c.print_note),
            ("print_whose", c.print_whose),
            ("print_all", c.print_all),
            ("range_title", c.range_title),
            ("range_note", c.range_note),
            ("range_upto", c.range_upto),
            ("range_time", c.range_time),
            ("range_steps", c.range_steps),
            ("btn_apply", c.btn_apply),
            ("cmd_range", c.cmd_range),
            ("print_paper", c.print_paper),
            ("print_letter", c.print_letter),
            ("status_no_resources", c.status_no_resources),
            ("reason_no_resources", c.reason_no_resources),
            ("mark_queued", c.mark_queued),
            ("mark_click", c.mark_click),
            ("scout_step", c.scout_step),
            ("kind_scout", c.kind_scout),
            ("cmd_scouting", c.cmd_scouting),
            ("tip_ordered", c.tip_ordered),
            ("cmd_queues", c.cmd_queues),
            ("var_main", c.var_main),
            ("var_word", c.var_word),
            ("var_starts", c.var_starts),
            ("ref_locked", c.ref_locked),
            ("ref_locked_text", c.ref_locked_text),
            ("var_seen", c.var_seen),
            ("var_more", c.var_more),
            ("avail_ready", c.avail_ready),
            ("avail_ready_how", c.avail_ready_how),
            ("avail_wait", c.avail_wait),
            ("avail_wait_how", c.avail_wait_how),
            ("avail_locked", c.avail_locked),
            ("avail_locked_how", c.avail_locked_how),
            ("avail_hint", c.avail_hint),
            ("avail_legend", c.avail_legend),
            ("need_tech", c.need_tech),
            ("need_source", c.need_source),
            ("need_sources", c.need_sources),
            ("need_parent", c.need_parent),
            ("need_level", c.need_level),
            ("added_at", c.added_at),
            ("cmd_study_add_existing", c.cmd_study_add_existing),
            ("cmd_study_add_new", c.cmd_study_add_new),
            ("cmd_study_add_replay", c.cmd_study_add_replay),
            ("study_add_replay_title", c.study_add_replay_title),
            ("map_heading", c.map_heading),
            ("map_ways", c.map_ways),
            ("map_no_ways", c.map_no_ways),
            ("map_unknown", c.map_unknown),
            ("map_clock_one", c.map_clock_one),
            ("map_clock", c.map_clock),
            ("map_start", c.map_start),
            ("map_horizontal", c.map_horizontal),
            ("map_vertical", c.map_vertical),
            ("map_diagonal", c.map_diagonal),
            ("map_scouting", c.map_scouting),
            ("map_sees", c.map_sees),
            ("map_order", c.map_order),
            ("map_scout_left", c.map_scout_left),
            ("map_scout_nowhere", c.map_scout_nowhere),
            ("map_scout_straight", c.map_scout_straight),
            ("map_scout_detour", c.map_scout_detour),
            ("map_scout_missed", c.map_scout_missed),
            ("map_defence", c.map_defence),
            ("map_arrives", c.map_arrives),
            ("map_alike", c.map_alike),
            ("map_attack", c.map_attack),
            ("map_nat_nat", c.map_nat_nat),
            ("map_main_main", c.map_main_main),
            ("map_no_time", c.map_no_time),
            ("map_unreached", c.map_unreached),
            ("editor_tab_map", c.editor_tab_map),
            ("editor_place", c.editor_place),
            ("place_main", c.place_main),
            ("place_natural", c.place_natural),
            ("place_middle", c.place_middle),
            ("place_enemy_natural", c.place_enemy_natural),
            ("place_enemy_main", c.place_enemy_main),
            ("big_map_tab", c.big_map_tab),
            ("big_map_side_by_side", c.big_map_side_by_side),
            ("big_map_open", c.big_map_open),
            ("big_map_to_timeline", c.big_map_to_timeline),
            ("big_map_scouting", c.big_map_scouting),
            ("big_map_names", c.big_map_names),
            ("big_map_grid", c.big_map_grid),
            ("big_map_zoom_in", c.big_map_zoom_in),
            ("big_map_zoom_out", c.big_map_zoom_out),
            ("big_map_fit", c.big_map_fit),
            ("big_map_play", c.big_map_play),
            ("big_map_pause", c.big_map_pause),
            ("big_map_speed", c.big_map_speed),
            ("big_map_choose", c.big_map_choose),
            ("big_map_units", c.big_map_units),
            ("big_map_rally", c.big_map_rally),
            ("big_map_no_rally", c.big_map_no_rally),
            ("big_map_no_replay", c.big_map_no_replay),
            ("big_map_hint", c.big_map_hint),
            ("big_map_built", c.big_map_built),
            ("big_map_times", c.big_map_times),
            ("big_map_start_building", c.big_map_start_building),
            ("big_map_landed", c.big_map_landed),
            ("big_map_tile", c.big_map_tile),
            ("big_map_approximate", c.big_map_approximate),
            ("big_map_deduced", c.big_map_deduced),
            ("big_map_gone", c.big_map_gone),
            ("big_map_placeless", c.big_map_placeless),
            ("big_map_no_game", c.big_map_no_game),
            ("big_map_distances", c.big_map_distances),
            ("big_map_scout_left", c.big_map_scout_left),
            ("big_map_scout_no_way", c.big_map_scout_no_way),
            ("big_map_scout_times", c.big_map_scout_times),
            ("big_map_scout_way", c.big_map_scout_way),
            ("big_map_scout_length", c.big_map_scout_length),
            ("big_map_scout_trip", c.big_map_scout_trip),
            ("panel_maps", c.panel_maps),
            ("cmd_show_maps", c.cmd_show_maps),
            ("maps_search_hint", c.maps_search_hint),
            ("maps_all", c.maps_all),
            ("maps_none", c.maps_none),
            ("maps_earlier", c.maps_earlier),
            ("maps_never", c.maps_never),
            ("maps_seen", c.maps_seen),
            ("maps_count", c.maps_count),
            ("maps_sort", c.maps_sort),
            ("maps_by_ladder", c.maps_by_ladder),
            ("maps_by_name", c.maps_by_name),
            ("maps_by_near", c.maps_by_near),
            ("maps_gallery", c.maps_gallery),
            ("maps_table", c.maps_table),
            ("maps_group_season", c.maps_group_season),
            ("maps_group_ladder", c.maps_group_ladder),
            ("maps_group_other", c.maps_group_other),
            ("maps_author_unknown", c.maps_author_unknown),
            ("maps_near", c.maps_near),
            ("maps_unmeasured", c.maps_unmeasured),
            ("maps_col_map", c.maps_col_map),
            ("maps_col_seasons", c.maps_col_seasons),
            ("maps_col_near", c.maps_col_near),
            ("maps_season_range", c.maps_season_range),
            ("maps_hint", c.maps_hint),
            ("maps_sheet_hint", c.maps_sheet_hint),
            ("maps_back", c.maps_back),
            ("maps_player_count", c.maps_player_count),
            ("maps_on_ladder", c.maps_on_ladder),
            ("maps_never_on_ladder", c.maps_never_on_ladder),
            ("maps_open", c.maps_open),
            ("maps_open_tip", c.maps_open_tip),
            ("maps_previous", c.maps_previous),
            ("maps_next", c.maps_next),
            ("maps_info", c.maps_info),
            ("maps_facts", c.maps_facts),
            ("maps_original", c.maps_original),
            ("maps_variants", c.maps_variants),
            ("maps_variant", c.maps_variant),
            ("maps_never_there", c.maps_never_there),
            ("maps_near_label", c.maps_near_label),
            ("maps_nearest", c.maps_nearest),
            ("maps_places", c.maps_places),
            ("maps_file", c.maps_file),
            ("maps_no_file", c.maps_no_file),
            ("maps_author", c.maps_author),
            ("maps_no_author", c.maps_no_author),
            ("maps_players", c.maps_players),
            ("maps_size", c.maps_size),
            ("maps_size_tiles", c.maps_size_tiles),
            ("maps_tileset", c.maps_tileset),
            ("maps_ladder", c.maps_ladder),
            ("maps_season", c.maps_season),
            ("maps_description", c.maps_description),
            ("maps_no_description", c.maps_no_description),
            ("maps_download_title", c.maps_download_title),
            ("maps_download", c.maps_download),
            ("maps_downloading", c.maps_downloading),
            ("maps_copy_link", c.maps_copy_link),
            ("maps_link_copied", c.maps_link_copied),
            ("maps_save_title", c.maps_save_title),
            ("maps_downloaded", c.maps_downloaded),
            ("maps_download_error", c.maps_download_error),
            ("maps_wrong_file", c.maps_wrong_file),
            ("panel_players", c.panel_players),
            ("cmd_show_players", c.cmd_show_players),
            ("players_search_hint", c.players_search_hint),
            ("players_korean", c.players_korean),
            ("players_region", c.players_region),
            ("players_race", c.players_race),
            ("players_all", c.players_all),
            ("players_world", c.players_world),
            ("players_korea", c.players_korea),
            ("players_europe", c.players_europe),
            ("players_north_america", c.players_north_america),
            ("players_south_america", c.players_south_america),
            ("players_seen", c.players_seen),
            ("players_korea_title", c.players_korea_title),
            ("players_bsl_title", c.players_bsl_title),
            ("players_korea_about", c.players_korea_about),
            ("players_bsl_about", c.players_bsl_about),
            ("players_updated", c.players_updated),
            ("players_minutes", c.players_minutes),
            ("players_hours", c.players_hours),
            ("players_days", c.players_days),
            ("players_update", c.players_update),
            ("players_col_player", c.players_col_player),
            ("players_col_name", c.players_col_name),
            ("players_col_country", c.players_col_country),
            ("players_col_games", c.players_col_games),
            ("players_col_wins", c.players_col_wins),
            ("players_col_change", c.players_col_change),
            ("players_col_record", c.players_col_record),
            ("players_col_date", c.players_col_date),
            ("players_col_server", c.players_col_server),
            ("players_col_map", c.players_col_map),
            ("players_col_rival", c.players_col_rival),
            ("players_col_length", c.players_col_length),
            ("players_col_result", c.players_col_result),
            ("players_to_confirm", c.players_to_confirm),
            ("players_account", c.players_account),
            ("players_accounts", c.players_accounts),
            ("players_past_note", c.players_past_note),
            ("players_none", c.players_none),
            ("players_empty", c.players_empty),
            ("players_loading", c.players_loading),
            ("players_ranking_problem", c.players_ranking_problem),
            ("players_find", c.players_find),
            ("players_any_nick", c.players_any_nick),
            ("players_also", c.players_also),
            ("players_back", c.players_back),
            ("players_rating", c.players_rating),
            ("players_peak", c.players_peak),
            ("players_record", c.players_record),
            ("players_last_match", c.players_last_match),
            ("players_place", c.players_place),
            ("players_place_number", c.players_place_number),
            ("players_season", c.players_season),
            ("players_wins", c.players_wins),
            ("players_played", c.players_played),
            ("players_no_account", c.players_no_account),
            ("players_not_this_season", c.players_not_this_season),
            ("players_past_season", c.players_past_season),
            ("players_deduced", c.players_deduced),
            ("players_same_name", c.players_same_name),
            ("players_unconfirmed", c.players_unconfirmed),
            ("players_unknown", c.players_unknown),
            ("players_recent", c.players_recent),
            ("players_any_race", c.players_any_race),
            ("players_versus", c.players_versus),
            ("players_win", c.players_win),
            ("players_loss", c.players_loss),
            ("players_open", c.players_open),
            ("players_keep", c.players_keep),
            ("players_downloading", c.players_downloading),
            ("players_replay_gone", c.players_replay_gone),
            ("players_replay_closed", c.players_replay_closed),
            ("players_loading_games", c.players_loading_games),
            ("players_any_server", c.players_any_server),
            ("players_with", c.players_with),
            ("players_none_so_far", c.players_none_so_far),
            ("players_older", c.players_older),
            ("players_no_games", c.players_no_games),
            ("players_previous", c.players_previous),
            ("players_next", c.players_next),
            ("players_range", c.players_range),
            ("players_retry", c.players_retry),
            ("players_server_problem", c.players_server_problem),
            ("players_game_closed", c.players_game_closed),
            ("players_game_silent", c.players_game_silent),
            ("players_busy", c.players_busy),
            ("players_no_replay", c.players_no_replay),
            ("players_replay_title", c.players_replay_title),
            ("players_replay_problem", c.players_replay_problem),
            ("players_save_title", c.players_save_title),
            ("players_kept", c.players_kept),
            ("players_list_hint", c.players_list_hint),
            ("players_hint", c.players_hint),
            ("date_picture", c.date_picture),
            ("date_picture_year", c.date_picture_year),
            ("ways_main", c.ways_main),
            ("ways_natural", c.ways_natural),
            ("ways_from", c.ways_from),
            ("ways_to", c.ways_to),
            ("ways_swap", c.ways_swap),
            ("ways_swap_tip", c.ways_swap_tip),
            ("ways_tiles", c.ways_tiles),
            ("ways_tiles_column", c.ways_tiles_column),
            ("ways_time_column", c.ways_time_column),
            ("ways_with", c.ways_with),
            ("ways_exact", c.ways_exact),
            ("ways_exact_tip", c.ways_exact_tip),
            ("ways_speed_only", c.ways_speed_only),
            ("ways_speed_only_tip", c.ways_speed_only_tip),
            ("ways_flies", c.ways_flies),
            ("ways_walks", c.ways_walks),
            ("ways_time", c.ways_time),
            ("ways_length", c.ways_length),
            ("ways_parts", c.ways_parts),
            ("ways_whole", c.ways_whole),
            ("ways_points", c.ways_points),
            ("ways_measured", c.ways_measured),
            ("ways_reversed", c.ways_reversed),
            ("ways_reckoned", c.ways_reckoned),
            ("ways_no_drawing", c.ways_no_drawing),
            ("ways_no_map", c.ways_no_map),
            ("ways_not_measured", c.ways_not_measured),
            ("ways_unknown", c.ways_unknown),
            ("ways_no_starts", c.ways_no_starts),
            ("open_filter_maps", c.open_filter_maps),
            ("map_file_hint", c.map_file_hint),
            ("map_file_only", c.map_file_only),
            ("map_file_summary", c.map_file_summary),
            ("map_file_measured", c.map_file_measured),
            ("map_file_unmeasured", c.map_file_unmeasured),
            ("map_file_error", c.map_file_error),
            ("map_file_not_a_map", c.map_file_not_a_map),
            ("map_file_damaged", c.map_file_damaged),
            ("map_file_compression", c.map_file_compression),
            ("map_file_size", c.map_file_size),
            ("tip_tab_map", c.tip_tab_map),
            ("tip_side_by_side", c.tip_side_by_side),
            ("plan_map", c.plan_map),
            ("plan_you", c.plan_you),
            ("plan_enemy", c.plan_enemy),
            ("plan_clock_hint", c.plan_clock_hint),
            ("plan_ways", c.plan_ways),
            ("plan_way_straight", c.plan_way_straight),
            ("plan_no_ground", c.plan_no_ground),
            ("plan_scouting", c.plan_scouting),
            ("plan_no_scout", c.plan_no_scout),
            ("plan_scout_trip", c.plan_scout_trip),
            ("plan_scout_order", c.plan_scout_order),
            ("plan_scout_straight", c.plan_scout_straight),
            ("plan_scout_no_time", c.plan_scout_no_time),
            ("plan_attack", c.plan_attack),
            ("plan_arrival", c.plan_arrival),
            ("plan_arrival_unknown", c.plan_arrival_unknown),
            ("plan_attack_note", c.plan_attack_note),
            ("plan_buildings", c.plan_buildings),
            ("plan_no_place", c.plan_no_place),
        ]
    }

    /// Sorted placeholder numbers of a message.
    fn placeholders(s: &str) -> Vec<usize> {
        let mut out: Vec<usize> = s.split('{').skip(1).filter_map(|p| p.split_once('}').and_then(|(n, _)| n.parse().ok())).collect();
        out.sort_unstable();
        out
    }

    #[test]
    fn translations_match_english_placeholders() {
        let reference = messages(Lang::En.catalog());
        for lang in Lang::ALL {
            for ((key, en), (_, text)) in reference.iter().zip(messages(lang.catalog())) {
                assert!(!text.trim().is_empty(), "{}: empty message {key}", lang.code());
                assert_eq!(placeholders(en), placeholders(text), "{}: placeholders of {key}", lang.code());
            }
        }
    }

    #[test]
    fn fill_replaces_and_reorders() {
        assert_eq!(fill("{0} / {1}", &[&3, &"x"]), "3 / x");
        assert_eq!(fill("{1} then {0}", &[&"a", &"b"]), "b then a");
        assert_eq!(fill("{2} {x} {", &[&1]), "{2} {x} {");
    }

    #[test]
    fn codes_resolve() {
        assert_eq!(Lang::from_code("es-MX"), Some(Lang::Es));
        assert_eq!(Lang::from_code("EN"), Some(Lang::En));
        assert_eq!(Lang::from_code("xx"), None);
        for lang in Lang::ALL {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
        }
    }
}

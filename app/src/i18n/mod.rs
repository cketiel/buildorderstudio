//! Interface languages and their message catalogs.
//!
//! Every visible text belongs to a [`Catalog`]: a struct with one field per
//! message. Each language is a `static` instance of it in its own file
//! (`en.rs`, `es.rs`, …), so the compiler refuses a translation that misses a
//! message. Messages with values use numbered placeholders (`{0}`, `{1}`)
//! filled in by [`fill`], which lets a translation reorder them.
//!
//! The language is chosen once at startup ([`select`]): the `--lang <code>`
//! command-line option if present, otherwise the Windows display language,
//! otherwise English.
//!
//! # Adding a language
//!
//! 1. Copy `en.rs` to `<code>.rs` (ISO 639-1 code) and translate every field.
//! 2. Add a variant to [`Lang`] and fill in its arms in `Lang`'s methods
//!    (code, locale, catalog and Windows language ID).
//! 3. Run `cargo test -p buildbase`: it checks placeholders and empty texts.

mod en;
mod es;

use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};

use windows::Win32::Globalization::GetUserDefaultUILanguage;

/// Interface languages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Lang {
    En,
    Es,
}

impl Lang {
    /// Every language, in the order shown to users.
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Es];

    /// ISO 639-1 code, as accepted by `--lang`.
    pub const fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Es => "es",
        }
    }

    /// Locale name for DirectWrite (font fallback and text shaping).
    pub const fn locale(self) -> &'static str {
        match self {
            Lang::En => "en-us",
            Lang::Es => "es-es",
        }
    }

    /// Message catalog of the language.
    pub const fn catalog(self) -> &'static Catalog {
        match self {
            Lang::En => &en::CATALOG,
            Lang::Es => &es::CATALOG,
        }
    }

    /// Language for an ISO 639-1 code or a locale name (`es`, `es-MX`, `ES`).
    pub fn from_code(code: &str) -> Option<Lang> {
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
pub fn set(lang: Lang) {
    ACTIVE.store(lang as u8, Ordering::Relaxed);
}

/// The active language.
pub fn active() -> Lang {
    let v = ACTIVE.load(Ordering::Relaxed);
    Lang::ALL.into_iter().find(|l| *l as u8 == v).unwrap_or(Lang::En)
}

/// Chooses the language from the command line, then the Windows display
/// language, then English, and makes it active. Returns `args` without the
/// `--lang <code>` pair.
pub fn select(args: Vec<String>) -> Vec<String> {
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
    set(requested.or_else(system_lang).unwrap_or(Lang::En));
    rest
}

/// Language of the Windows user interface, if it is one of ours.
fn system_lang() -> Option<Lang> {
    let langid = unsafe { GetUserDefaultUILanguage() };
    Lang::from_primary_langid(langid & 0x3ff)
}

/// Replaces the numbered placeholders `{0}`, `{1}`… of a message with `args`.
///
/// Unknown placeholders and stray braces are copied as they are, so a bad
/// translation shows up on screen instead of crashing.
pub fn fill(template: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(template.len() + 16 * args.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let arg = after.find('}').and_then(|end| Some((end, args.get(after[..end].parse::<usize>().ok()?)?)));
        match arg {
            Some((end, value)) => {
                out.push_str(&value.to_string());
                rest = &after[end + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// All the messages of the interface in one language.
///
/// Field comments describe the message and its placeholders; `en.rs` is the
/// reference wording.
pub struct Catalog {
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
    pub drop_title: &'static str,
    pub drop_hint: &'static str,
    pub no_orders: &'static str,
    pub nothing_filtered: &'static str,
    /// Axis marker where a player left. {0} = game time.
    pub player_left: &'static str,

    // Cards.
    /// {0} = game time, {1} = supply used, {2} = supply cap.
    pub card_detail: &'static str,
    /// {0} = game time.
    pub card_cancelled: &'static str,

    // Tooltip.
    pub tip_order: &'static str,
    pub tip_done: &'static str,
    pub tip_supply: &'static str,
    pub tip_cost: &'static str,
    pub tip_source: &'static str,
    pub tip_status: &'static str,
    pub tip_player: &'static str,
    pub tip_cancelled: &'static str,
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
    /// Open dialog filter: description and pattern pairs, NUL-separated,
    /// ending with two NULs.
    pub open_filter: &'static str,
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
            ("drop_title", c.drop_title),
            ("drop_hint", c.drop_hint),
            ("no_orders", c.no_orders),
            ("nothing_filtered", c.nothing_filtered),
            ("player_left", c.player_left),
            ("card_detail", c.card_detail),
            ("card_cancelled", c.card_cancelled),
            ("tip_order", c.tip_order),
            ("tip_done", c.tip_done),
            ("tip_supply", c.tip_supply),
            ("tip_cost", c.tip_cost),
            ("tip_source", c.tip_source),
            ("tip_status", c.tip_status),
            ("tip_player", c.tip_player),
            ("tip_cancelled", c.tip_cancelled),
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
            ("open_filter", c.open_filter),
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
    fn open_filters_are_well_formed() {
        for lang in Lang::ALL {
            let f = lang.catalog().open_filter;
            assert!(f.ends_with("\0\0"), "{}: filter must end with two NULs", lang.code());
            assert_eq!(f.trim_end_matches('\0').split('\0').count() % 2, 0, "{}: filter pairs", lang.code());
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

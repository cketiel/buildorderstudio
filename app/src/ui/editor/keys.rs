//! The database keys of the format: how their values are separated, offered and checked.

use buildorder::bo::Place;

use super::Field;
use crate::strings as s;

/// Keys of the database format shown as fields, in order. The credits
/// (`contributor`) are shown read-only at the end of the Properties tab.
pub(crate) const DB_KEYS: [&str; 13] = [
    "id",
    "type",
    "difficulty",
    "era",
    "alias",
    "counters",
    "counters-soft",
    "main-vs",
    "map-strong",
    "map-weak",
    "checkpoint",
    "scout",
    "reference",
];

/// What separates several values of a key in its field: a semicolon for
/// keys whose values are sentences (they hold commas), a comma otherwise.
pub(crate) fn key_separator(key: &str) -> char {
    if matches!(key, "checkpoint" | "scout" | "reference" | "contributor") { ';' } else { ',' }
}

/// Values a key accepts, when it has a fixed list.
fn key_choices(key: &str) -> Option<&'static [&'static str]> {
    match key {
        "type" => Some(&["cheese", "aggressive", "all-in", "balanced", "economic", "defensive"]),
        "difficulty" => Some(&["beginner", "intermediate", "advanced"]),
        "era" => Some(&["classic", "modern", "both"]),
        _ => None,
    }
}

/// Names of the places, as a file writes them.
const PLACES: [&str; Place::ALL.len()] = {
    let mut names = [""; Place::ALL.len()];
    let mut i = 0;
    while i < names.len() {
        names[i] = Place::ALL[i].name();
        i += 1;
    }
    names
};

/// Values a field accepts, when it is a list to choose from.
pub(crate) fn field_choices(field: Field) -> Option<&'static [&'static str]> {
    match field {
        Field::Key(key) => key_choices(key),
        Field::Place => Some(&PLACES),
        _ => None,
    }
}

/// How a fixed value is shown: in capitals, in the interface's language.
pub(crate) fn choice_label(value: &str) -> String {
    let t = s::tr();
    if let Some(place) = Place::from_name(value) {
        return s::place_name(place).to_uppercase();
    }
    let text = match value {
        "cheese" => t.type_cheese,
        "aggressive" => t.type_aggressive,
        "all-in" => t.type_all_in,
        "balanced" => t.type_balanced,
        "economic" => t.type_economic,
        "defensive" => t.type_defensive,
        "beginner" => t.difficulty_beginner,
        "intermediate" => t.difficulty_intermediate,
        "advanced" => t.difficulty_advanced,
        "classic" => t.era_classic,
        "modern" => t.era_modern,
        "both" => t.era_both,
        "" => "—",
        other => other,
    };
    text.to_uppercase()
}

/// Keys that take one value; the others take a list.
pub(crate) fn key_single(key: &str) -> bool {
    matches!(key, "id" | "type" | "difficulty" | "era")
}

/// `3:30 | text`, as `checkpoint` and `scout` are written.
pub(super) fn is_timed(v: &str) -> bool {
    let Some((time, text)) = v.split_once(" | ") else { return false };
    let Some((m, s)) = time.split_once(':') else { return false };
    !m.is_empty()
        && m.bytes().all(|c| c.is_ascii_digit())
        && s.len() == 2
        && s.bytes().all(|c| c.is_ascii_digit())
        && s < "60"
        && !text.trim().is_empty()
}

/// `name | what | YYYY-MM-DD`, with an optional `| https://…`.
pub(super) fn is_credit(v: &str) -> bool {
    let parts: Vec<&str> = v.split(" | ").collect();
    let date = |d: &str| d.len() == 10 && d.bytes().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == b'-' } else { c.is_ascii_digit() });
    matches!(parts.len(), 3 | 4)
        && !parts[0].trim().is_empty()
        && !parts[1].trim().is_empty()
        && date(parts[2])
        && parts.get(3).is_none_or(|l| l.starts_with("https://"))
}

/// Checks a typed value with the rules of the database's `check.py`. `None` = valid.
pub(crate) fn key_problem(key: &str, text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let Some(choices) = key_choices(key) {
        return (!choices.contains(&text)).then(|| choices.join(", "));
    }
    let is_id = |v: &str| {
        let b = v.as_bytes();
        b.len() > 4
            && b[0].is_ascii_lowercase()
            && b[1] == b'v'
            && b[2].is_ascii_lowercase()
            && b[3] == b'-'
            && v[4..].split('-').all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
    };
    match key {
        "id" | "counters" | "counters-soft" | "main-vs" => {
            text.split(',').map(str::trim).find(|v| !is_id(v)).map(|v| format!("{v}: zvt-2-hatch-muta"))
        }
        "checkpoint" | "scout" => {
            text.split(';').map(str::trim).filter(|v| !v.is_empty()).find(|v| !is_timed(v)).map(|v| format!("{v}: 3:30 | …"))
        }
        "reference" => text
            .split(';')
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .find(|v| !(v.starts_with("https://") && v.contains(" | ")))
            .map(|v| format!("{v}: https://… | …")),
        "contributor" => text
            .split(';')
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .find(|v| !is_credit(v))
            .map(|v| format!("{v}: name | what | YYYY-MM-DD")),
        _ => None,
    }
}

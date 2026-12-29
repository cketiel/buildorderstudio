//! Writes the text of a `.bo` file.

use replay::build_order::Status;
use std::fmt::Write as _;

use super::supply::half;
use super::tile_map::{position_text, write_flights};
use crate::field::escape;

use super::{BoFile, MAGIC, Step, VERSION_PLACES, Variation, clock, color_name, item_name, race_name};

impl BoFile {
    /// Text of the file.
    pub fn to_text(&self) -> String {
        let mut out = format!("{MAGIC} {}\n", self.needed_version());
        write_key(&mut out, "origin", self.origin.key());
        write_key(&mut out, "title", &self.title);
        write_key(&mut out, "race", self.race.map_or("", race_name));
        write_key(&mut out, "matchup", &self.matchup);
        write_key(&mut out, "player", &self.player);
        write_key(&mut out, "map", &self.map);
        write_key(&mut out, "replay", &self.replay);
        if self.length > 0 {
            write_key(&mut out, "length", &self.length.to_string());
        }
        write_key(&mut out, "tags", &self.tags);
        write_key(&mut out, "notes", &self.notes);
        write_key(&mut out, "color", self.color.map_or("", color_name));
        if let Some(o) = &self.opponent {
            write_key(&mut out, "opponent", &o.player);
            write_key(&mut out, "opponent-race", o.race.map_or("", race_name));
            write_key(&mut out, "opponent-color", o.color.map_or("", color_name));
        }
        for (key, value) in &self.extra_keys {
            let _ = writeln!(out, "{key} = {value}");
        }
        out += "\n[steps]\n# time  frame  supply  item  | note\n";
        write_steps(&mut out, &self.steps);
        if let Some(o) = &self.opponent {
            out += "\n[opponent-steps]\n";
            write_steps(&mut out, &o.steps);
        }
        write_flights(&mut out, "flights", &self.flights);
        if let Some(o) = &self.opponent {
            write_flights(&mut out, "opponent-flights", &o.flights);
        }
        for v in &self.variations {
            write_variation(&mut out, v);
        }
        for (lang, text) in &self.help {
            write_help(&mut out, lang, text);
        }
        if !self.extra_sections.is_empty() {
            out.push('\n');
            out += &self.extra_sections;
            if !out.ends_with('\n') {
                out.push('\n');
            }
        }
        out
    }

    /// The oldest version of the format that holds everything in the file.
    fn needed_version(&self) -> u32 {
        let opponent = self.opponent.iter().flat_map(|o| &o.steps);
        let variations = self.variations.iter().flat_map(|v| v.steps.iter().chain(&v.opponent_steps));
        let places =
            self.steps.iter().chain(opponent).chain(variations).any(|s| s.place.is_some() || s.tile.is_some() || s.rally.is_some());
        if places { VERSION_PLACES } else { 1 }
    }
}

/// Writes a header key, unless it has no value.
fn write_key(out: &mut String, key: &str, value: &str) {
    if !value.is_empty() {
        let _ = writeln!(out, "{key} = {}", escape(value));
    }
}

/// Writes a variation and what the opponent does in it.
fn write_variation(out: &mut String, v: &Variation) {
    let _ = writeln!(out, "\n[variation {} \"{}\" from {}]", v.id, v.name.replace('"', "'"), v.from);
    write_key(out, "trigger", &v.trigger);
    write_steps(out, &v.steps);
    if !v.opponent_id.is_empty() {
        let _ = writeln!(out, "\n[variation-opponent {}]\nid = {}", v.id, v.opponent_id);
    } else if !v.opponent_steps.is_empty() {
        let _ = writeln!(out, "\n[variation-opponent {}]", v.id);
        write_steps(out, &v.opponent_steps);
    }
}

/// Writes the help in a language: a bracket at the start of a line, which
/// would open a section, gets a backslash.
fn write_help(out: &mut String, lang: &str, text: &str) {
    let _ = writeln!(out, "\n[help {lang}]");
    for line in text.trim_end().lines() {
        let body = line.trim_start();
        *out += &line[..line.len() - body.len()];
        if body.starts_with('[') {
            out.push('\\');
        }
        *out += body;
        out.push('\n');
    }
}

/// Writes step lines: `time frame supply item @anchor @at(place) @tile(x,y) @rally(x,y) [status] | note`.
fn write_steps(out: &mut String, steps: &[Step]) {
    for st in steps {
        let manual = if st.manual_supply { "*" } else { "" };
        let supply = format!("{}/{}{manual}", half(st.supply_x2), half(st.cap_x2));
        let mut line = format!("{:<7} {:<6} {:<7} {}", clock(st.frame), st.frame, supply, item_name(st.item, st.level));
        if let Some(a) = st.anchor {
            let _ = write!(line, " {}", a.text());
        }
        if let Some(place) = st.place {
            let _ = write!(line, " @at({})", place.name());
        }
        if let Some(tile) = st.tile {
            let _ = write!(line, " {}", Step::tile_text(tile));
        }
        if let Some(at) = st.rally {
            let _ = write!(line, " @rally({})", position_text(at));
        }
        if let Some(tag) = status_tag(st.status, st.end_frame) {
            let _ = write!(line, " [{tag}]");
        }
        if !st.note.is_empty() {
            let _ = write!(line, "  | {}", escape_note(&st.note));
        }
        *out += line.trim_end();
        out.push('\n');
    }
}

/// What happened to an order, as written after its item: `cancelled 4567`,
/// `lost 9800`, `rejected`, `supply blocked`, `impossible`. `None` for an
/// order carried out.
fn status_tag(status: Status, end: Option<u32>) -> Option<String> {
    let at = |word: &str| end.map_or(word.to_owned(), |f| format!("{word} {f}"));
    match status {
        Status::Ok => None,
        Status::Cancelled => Some(at("cancelled")),
        Status::Lost => Some(at("lost")),
        Status::Rejected => Some("rejected".into()),
        Status::SupplyBlocked => Some("supply blocked".into()),
        Status::NoResources => Some("no resources".into()),
        Status::Impossible => Some("impossible".into()),
    }
}

/// A step's note on one line: as [`escape`], and the note separator `|`
/// becomes `\|`.
fn escape_note(v: &str) -> String {
    escape(v).replace('|', "\\|")
}

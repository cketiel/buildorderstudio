//! Reads the text of a `.bo` file.

use replay::build_order::Status;

use crate::field::unescape;

use super::supply::parse_half;
use super::tile_map::{parse_flight, parse_position};
use super::{Anchor, BoFile, Error, MAGIC, Origin, Place, Step, VERSION, Variation, color_from_name, item_from_name, race_from_name};

/// The part of the file a line belongs to.
enum Section {
    /// The header keys, before any section.
    Header,
    Steps,
    OpponentSteps,
    /// The buildings lifted off and landed.
    Flights,
    OpponentFlights,
    /// A variation, by its id.
    Variation(String),
    /// What the opponent does in a variation, by the variation's id.
    VariationOpponent(String),
    /// The last help added.
    Help,
    /// A section this version does not know: its text is kept.
    Unknown,
}

impl BoFile {
    /// Reads a file from its text.
    ///
    /// # Errors
    ///
    /// An [`Error`] if it is not a build order, a newer version wrote it, or
    /// one of its steps cannot be understood.
    pub fn parse(text: &str) -> Result<BoFile, Error> {
        let mut lines = text.trim_start_matches('\u{feff}').lines().enumerate();
        let first = lines.next().map_or("", |(_, l)| l.trim());
        let version: u32 = first.strip_prefix(MAGIC).and_then(|v| v.trim().parse().ok()).ok_or(Error::NotBuildOrder)?;
        if version > VERSION {
            return Err(Error::NewerVersion(version));
        }
        let mut reader = Reader { file: BoFile::default(), origin: None, section: Section::Header };
        for (i, raw) in lines {
            reader.line(raw, i + 1)?;
        }
        Ok(reader.finish())
    }
}

/// The file read so far.
struct Reader {
    file: BoFile,
    /// The `origin` key, if the file has it.
    origin: Option<Origin>,
    section: Section,
}

impl Reader {
    /// Reads one line, the `number`th of the file.
    fn line(&mut self, raw: &str, number: usize) -> Result<(), Error> {
        let line = raw.trim();
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            self.open(name.trim(), raw);
            return Ok(());
        }
        match self.section {
            Section::Help => self.help_line(raw),
            Section::Unknown => self.keep(raw),
            // Blank lines and comments mean nothing anywhere else.
            _ if line.is_empty() || line.starts_with('#') => {}
            Section::Header => self.header_line(line),
            Section::Steps => self.file.steps.push(parse_step(line, number)?),
            Section::OpponentSteps => {
                let step = parse_step(line, number)?;
                self.file.opponent_mut().steps.push(step);
            }
            Section::Flights => self.file.flights.push(parse_flight(line).ok_or(Error::BadStep(number))?),
            Section::OpponentFlights => {
                let flight = parse_flight(line).ok_or(Error::BadStep(number))?;
                self.file.opponent_mut().flights.push(flight);
            }
            Section::Variation(_) | Section::VariationOpponent(_) => self.variation_line(line, number)?,
        }
        Ok(())
    }

    /// Opens the section `[name]`.
    fn open(&mut self, name: &str, raw: &str) {
        self.section = if let Some(variation) = parse_variation_head(name, &self.file.variations) {
            let id = variation.id.clone();
            self.file.variations.push(variation);
            Section::Variation(id)
        } else if let Some(id) = name.strip_prefix("variation-opponent ") {
            Section::VariationOpponent(id.trim().to_owned())
        } else if let Some(lang) = name.strip_prefix("help ").map(str::trim).filter(|l| !l.is_empty()) {
            self.file.help.push((lang.to_owned(), String::new()));
            Section::Help
        } else if name == "steps" {
            Section::Steps
        } else if name == "opponent-steps" {
            Section::OpponentSteps
        } else if name == "flights" {
            Section::Flights
        } else if name == "opponent-flights" {
            Section::OpponentFlights
        } else {
            self.keep(raw);
            Section::Unknown
        };
    }

    /// Keeps a line of a section this version does not know.
    fn keep(&mut self, raw: &str) {
        self.file.extra_sections += raw;
        self.file.extra_sections.push('\n');
    }

    fn header_line(&mut self, line: &str) {
        let Some((key, value)) = line.split_once('=') else { return };
        let (key, value) = (key.trim(), value.trim());
        let f = &mut self.file;
        match key {
            "origin" => {
                self.origin = Some(match value {
                    "replay" => Origin::Replay,
                    "edited" => Origin::Edited,
                    _ => Origin::Scratch,
                });
            }
            "title" => f.title = unescape(value),
            "race" => f.race = race_from_name(value),
            "matchup" => f.matchup = unescape(value),
            "player" => f.player = unescape(value),
            "map" => f.map = unescape(value),
            "replay" => f.replay = unescape(value),
            "length" => f.length = value.parse().unwrap_or(0),
            "tags" => f.tags = unescape(value),
            "notes" => f.notes = unescape(value),
            "color" => f.color = color_from_name(value),
            "opponent" => f.opponent_mut().player = unescape(value),
            "opponent-race" => f.opponent_mut().race = race_from_name(value),
            "opponent-color" => f.opponent_mut().color = color_from_name(value),
            _ => f.extra_keys.push((key.to_owned(), value.to_owned())),
        }
    }

    /// A key or a step of a variation, or of its opponent. Those of an
    /// opponent whose variation is not in the file are left out.
    fn variation_line(&mut self, line: &str, number: usize) -> Result<(), Error> {
        let (id, opponent) = match &self.section {
            Section::Variation(id) => (id, false),
            Section::VariationOpponent(id) => (id, true),
            _ => return Ok(()),
        };
        let Some(variation) = self.file.variations.iter_mut().find(|v| v.id == *id) else { return Ok(()) };
        if let Some((key, value)) = line.split_once('=') {
            match (opponent, key.trim()) {
                (false, "trigger") => {
                    variation.trigger = unescape(value.trim());
                    return Ok(());
                }
                (true, "id") => {
                    value.trim().clone_into(&mut variation.opponent_id);
                    return Ok(());
                }
                _ => {}
            }
        }
        let step = parse_step(line, number)?;
        if opponent {
            variation.opponent_steps.push(step);
        } else {
            variation.steps.push(step);
        }
        Ok(())
    }

    /// A line of the last help, as it is: only the backslash that protects a
    /// bracket at its start goes away.
    fn help_line(&mut self, raw: &str) {
        let Some((_, text)) = self.file.help.last_mut() else { return };
        let raw = raw.trim_end_matches('\r');
        let body = raw.trim_start();
        if let Some(rest) = body.strip_prefix("\\[") {
            text.push_str(&raw[..raw.len() - body.len()]);
            text.push('[');
            text.push_str(rest);
        } else {
            text.push_str(raw);
        }
        text.push('\n');
    }

    /// The whole file: hand-written ones may list the steps out of order.
    fn finish(self) -> BoFile {
        let mut f = self.file;
        for (_, text) in &mut f.help {
            *text = text.trim_matches('\n').to_owned();
        }
        for v in &mut f.variations {
            v.steps.sort_by_key(|s| s.frame);
            v.opponent_steps.sort_by_key(|s| s.frame);
        }
        f.steps.sort_by_key(|s| s.frame);
        if let Some(o) = &mut f.opponent {
            o.steps.sort_by_key(|s| s.frame);
            o.origin = Origin::Scratch;
        }
        // Files from before the origin key: saved from a replay if they name one.
        f.origin = self.origin.unwrap_or(if f.replay.is_empty() { Origin::Scratch } else { Origin::Replay });
        f
    }
}

/// Reads a step line, the `number`th of the file: `time frame supply/cap item [| note]`.
fn parse_step(line: &str, number: usize) -> Result<Step, Error> {
    let bad = || Error::BadStep(number);
    let (main, note) = match line.split_once('|') {
        Some((main, note)) => (main.trim(), unescape(note.trim())),
        None => (line, String::new()),
    };
    let mut parts = main.split_whitespace();
    let (Some(_time), Some(frame), Some(supply)) = (parts.next(), parts.next(), parts.next()) else { return Err(bad()) };
    let frame: u32 = frame.parse().map_err(|_| bad())?;
    let (supply, manual_supply) = match supply.strip_suffix('*') {
        Some(supply) => (supply, true),
        None => (supply, false),
    };
    let (used, cap) = supply.split_once('/').ok_or_else(bad)?;
    let (supply_x2, cap_x2) = (parse_half(used).ok_or_else(bad)?, parse_half(cap).ok_or_else(bad)?);
    let mut rest = parts.collect::<Vec<_>>().join(" ");
    // What the step waits for and where it goes: "Hatchery @done(Spawning Pool) @at(natural)".
    let (mut anchor, mut place, mut tile, mut rally) = (None, None, None, None);
    while let Some(at) = rest.find('@')
        && let Some(close) = rest[at..].find(')')
    {
        let mark = &rest[at..=(at + close)];
        if let Some(name) = mark.strip_prefix("@at(").and_then(|m| m.strip_suffix(')')) {
            place = Some(Place::from_name(name).ok_or_else(bad)?);
        } else if let Some(text) = mark.strip_prefix("@tile(").and_then(|m| m.strip_suffix(')')) {
            tile = Some(Step::parse_tile(text).ok_or_else(bad)?);
        } else if let Some(text) = mark.strip_prefix("@rally(").and_then(|m| m.strip_suffix(')')) {
            rally = Some(parse_position(text).ok_or_else(bad)?);
        } else {
            anchor = Some(Anchor::parse(mark).ok_or_else(bad)?);
        }
        rest.replace_range(at..=(at + close), "");
    }
    // The item, then what happened to it in brackets: "Nexus [lost 14520]".
    let (name, tag) = match rest.split_once('[') {
        Some((name, tag)) => (name.trim(), Some(tag.trim_end().trim_end_matches(']').trim())),
        None => (rest.trim(), None),
    };
    if name.is_empty() {
        return Err(bad());
    }
    let (item, level) = item_from_name(name).ok_or_else(|| Error::UnknownItem(number, name.to_owned()))?;
    let (status, end_frame) = match tag {
        Some(tag) => parse_status_tag(tag).ok_or_else(bad)?,
        None => (Status::Ok, None),
    };
    Ok(Step { supply_x2, cap_x2, manual_supply, note, status, end_frame, anchor, place, tile, rally, ..Step::new(frame, item, level) })
}

/// Reads a variation's section head: `variation 2.1 "vs 2 Gateway" from 4`.
/// Older files may leave the id out (`variation "vs 9 pool" from 4`): such a
/// variation leaves the main line and takes the next free number.
fn parse_variation_head(name: &str, known: &[Variation]) -> Option<Variation> {
    let (id, rest) = name.strip_prefix("variation ")?.split_once('"')?;
    let (title, tail) = rest.split_once('"')?;
    let from: usize = tail.trim().strip_prefix("from")?.trim().parse().ok()?;
    let id = match id.trim() {
        "" => {
            let used = |n: usize| known.iter().any(|v| v.id == n.to_string());
            (1..=known.len() + 1).find(|&n| !used(n)).unwrap_or(1).to_string()
        }
        id => id.to_owned(),
    };
    Some(Variation { id, name: title.to_owned(), from, ..Variation::default() })
}

/// Reads what happened to an order: the word and, for some, the frame.
fn parse_status_tag(tag: &str) -> Option<(Status, Option<u32>)> {
    let (word, frame) = match tag.rsplit_once(' ') {
        Some((word, frame)) if frame.chars().all(|c| c.is_ascii_digit()) => (word, Some(frame.parse().ok()?)),
        _ => (tag, None),
    };
    let status = match word {
        "cancelled" => Status::Cancelled,
        "lost" => Status::Lost,
        "rejected" => Status::Rejected,
        "supply blocked" => Status::SupplyBlocked,
        "no resources" => Status::NoResources,
        "impossible" => Status::Impossible,
        _ => return None,
    };
    Some((status, frame))
}

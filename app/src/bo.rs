//! `.bo` files: one player's build order, as UTF-8 text (see
//! `docs/FILE-FORMATS.md`).
//!
//! ```text
//! BuildBase build-order 1
//! title = Krasnov - Apolo
//! race = Protoss
//! matchup = PvZ
//!
//! [steps]
//! # time  frame  supply  item  | note
//! 0:50    1197   8/9     Pylon
//! 2:03    2941   12/17   Zealot  | First Zealot to the natural
//! ```
//!
//! A step's `time` is only for people reading the file: the `frame` is the
//! exact moment, and the time is written again from it on save. Completion
//! frames are not stored: they come from the game's production times.
//! Keys and sections this version does not know are kept as they are.

use rep_core::build_order::{BuildOrder, Event, Item, PlayerBuild, Source, Status, frame_to_ms};
use rep_core::container::Format;
use rep_core::data::{self, Kind};
use rep_core::header::{Header, Player, Race, player_type};

/// Signature on the first line.
const MAGIC: &str = "BuildBase build-order";
/// Version written by this application; it reads this one and older ones.
pub const VERSION: u32 = 1;
/// File extension.
pub const EXTENSION: &str = "bo";

/// Why a `.bo` file could not be read.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// The first line is not a build order signature.
    NotBuildOrder,
    /// Written by a newer version of the format.
    NewerVersion(u32),
    /// A step that cannot be understood (line number, from 1).
    BadStep(usize),
    /// An item name that is not a unit, building, tech or upgrade (line number).
    UnknownItem(usize, String),
}

/// One step: an order given at a moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub frame: u32,
    /// Supply used and available before the order, in half units.
    pub supply_x2: u16,
    pub cap_x2: u16,
    pub item: Item,
    /// Upgrade level (1–3); 0 for everything else.
    pub level: u8,
    pub note: String,
}

/// A build order file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoFile {
    pub title: String,
    pub race: Option<Race>,
    pub matchup: String,
    /// Player whose orders these are.
    pub player: String,
    pub map: String,
    /// Replay the build order comes from (its file name).
    pub replay: String,
    /// Length of the game it comes from, in frames (0 = unknown).
    pub length: u32,
    pub tags: String,
    pub notes: String,
    pub steps: Vec<Step>,
    /// Header lines with keys this version does not know, kept as they are.
    extra_keys: Vec<(String, String)>,
    /// Sections this version does not know, kept as they are.
    extra_sections: String,
}

impl BoFile {
    /// The build order of one player of a replay: the orders the game
    /// accepted, in time order. `replay` is the replay's file name.
    pub fn from_replay(bo: &BuildOrder, player: usize, replay: &str) -> BoFile {
        let pb = &bo.players[player];
        let race = pb.player.race;
        let others: String = bo.players.iter().enumerate().filter(|&(i, _)| i != player).map(|(_, p)| p.player.race.letter()).collect();
        let matchup = if others.is_empty() { race.letter().to_string() } else { format!("{}v{}", race.letter(), others) };
        BoFile {
            title: default_name(&pb.player.name, &bo.header.map_name),
            race: Some(race),
            matchup,
            // Values are one trimmed line each, as the file stores them.
            player: pb.player.name.trim().to_owned(),
            map: bo.header.map_name.trim().to_owned(),
            replay: replay.to_owned(),
            length: bo.header.frames,
            steps: pb
                .events
                .iter()
                .filter(|e| e.status == Status::Ok)
                .map(|e| Step {
                    frame: e.frame,
                    supply_x2: e.supply_x2,
                    cap_x2: e.supply_cap_x2,
                    item: e.item,
                    level: e.level,
                    note: String::new(),
                })
                .collect(),
            ..Default::default()
        }
    }

    /// Text of the file.
    pub fn to_text(&self) -> String {
        let mut out = format!("{MAGIC} {VERSION}\n");
        let mut key = |k: &str, v: &str| {
            if !v.is_empty() {
                out += &format!("{k} = {}\n", escape(v));
            }
        };
        key("title", &self.title);
        key("race", self.race.map_or("", race_name));
        key("matchup", &self.matchup);
        key("player", &self.player);
        key("map", &self.map);
        key("replay", &self.replay);
        key("length", &if self.length > 0 { self.length.to_string() } else { String::new() });
        key("tags", &self.tags);
        key("notes", &self.notes);
        for (k, v) in &self.extra_keys {
            out += &format!("{k} = {v}\n");
        }
        out += "\n[steps]\n# time  frame  supply  item  | note\n";
        for st in &self.steps {
            let supply = format!("{}/{}", half(st.supply_x2), half(st.cap_x2));
            let mut line = format!("{:<7} {:<6} {:<7} {}", clock(st.frame), st.frame, supply, item_name(st.item, st.level));
            if !st.note.is_empty() {
                line += &format!("  | {}", escape_note(&st.note));
            }
            out += line.trim_end();
            out.push('\n');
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

    /// Reads a file from its text.
    pub fn parse(text: &str) -> Result<BoFile, Error> {
        let mut lines = text.trim_start_matches('\u{feff}').lines().enumerate();
        let first = lines.next().map_or("", |(_, l)| l.trim());
        let version: u32 = first.strip_prefix(MAGIC).and_then(|v| v.trim().parse().ok()).ok_or(Error::NotBuildOrder)?;
        if version > VERSION {
            return Err(Error::NewerVersion(version));
        }
        let mut f = BoFile::default();
        // Section the line belongs to: None = the header keys.
        let mut section: Option<String> = None;
        for (i, raw) in lines {
            let line = raw.trim();
            if line.starts_with('[') && line.ends_with(']') {
                let name = line[1..line.len() - 1].trim().to_owned();
                if name != "steps" {
                    f.extra_sections += raw;
                    f.extra_sections.push('\n');
                }
                section = Some(name);
                continue;
            }
            match section.as_deref() {
                None => {
                    if line.is_empty() || line.starts_with('#') {
                        continue;
                    }
                    let Some((k, v)) = line.split_once('=') else { continue };
                    let (k, v) = (k.trim(), v.trim());
                    match k {
                        "title" => f.title = unescape(v),
                        "race" => f.race = race_from_name(v),
                        "matchup" => f.matchup = unescape(v),
                        "player" => f.player = unescape(v),
                        "map" => f.map = unescape(v),
                        "replay" => f.replay = unescape(v),
                        "length" => f.length = v.parse().unwrap_or(0),
                        "tags" => f.tags = unescape(v),
                        "notes" => f.notes = unescape(v),
                        _ => f.extra_keys.push((k.to_owned(), v.to_owned())),
                    }
                }
                Some("steps") => {
                    if line.is_empty() || line.starts_with('#') {
                        continue;
                    }
                    f.steps.push(parse_step(line, i + 1)?);
                }
                Some(_) => {
                    f.extra_sections += raw;
                    f.extra_sections.push('\n');
                }
            }
        }
        // Hand-written files may list the steps out of order.
        f.steps.sort_by_key(|s| s.frame);
        Ok(f)
    }

    /// The race: the one written, or the one of the items.
    pub fn race(&self) -> Race {
        self.race.unwrap_or_else(|| self.steps.iter().find_map(|s| item_race(s.item)).unwrap_or(Race::Other(0xff)))
    }

    /// The build order as a one-player game, for the viewer.
    pub fn to_build_order(&self) -> BuildOrder {
        let race = self.race();
        let events: Vec<Event> = self
            .steps
            .iter()
            .map(|s| Event {
                frame: s.frame,
                done_frame: s.frame + build_time(s.item, s.level),
                item: s.item,
                source: source_of(s.item, race),
                level: s.level,
                supply_x2: s.supply_x2,
                supply_cap_x2: s.cap_x2,
                status: Status::Ok,
            })
            .collect();
        let last = events.iter().map(|e| e.done_frame).max().unwrap_or(0);
        let player = Player {
            slot_index: 0,
            slot_id: 0,
            id: 0,
            kind: player_type::HUMAN,
            race,
            team: 1,
            name: if self.player.is_empty() { self.title.clone() } else { self.player.clone() },
            color: None,
        };
        let header = Header {
            engine: 1,
            frames: if self.length > 0 { self.length } else { last },
            start_time: 0,
            title: self.title.clone(),
            map_width: 0,
            map_height: 0,
            speed: 6,
            game_type: rep_core::header::game_type::ONE_ON_ONE,
            sub_type: 0,
            host: String::new(),
            map_name: self.map.clone(),
            players: vec![player.clone()],
        };
        BuildOrder {
            format: Format::Scr121,
            header,
            players: vec![PlayerBuild { player, events, left_frame: None }],
            skipped_blocks: 0,
            truncated: false,
        }
    }
}

/// Name suggested for a build order (and its file): "player - map".
pub fn default_name(player: &str, map: &str) -> String {
    let parts: Vec<&str> = [player.trim(), map.trim()].into_iter().filter(|s| !s.is_empty()).collect();
    parts.join(" - ")
}

/// A file name made from a title: characters Windows forbids are replaced.
pub fn file_name(title: &str) -> String {
    let clean: String = title.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    let clean = clean.trim().trim_end_matches('.').trim();
    format!("{}.{EXTENSION}", if clean.is_empty() { "build order" } else { clean })
}

/// "m:ss" of a frame.
fn clock(frame: u32) -> String {
    let s = frame_to_ms(frame) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// A supply in half units as the game shows it, with ".5" for an odd half
/// (a single zergling).
fn half(x2: u16) -> String {
    if x2.is_multiple_of(2) { (x2 / 2).to_string() } else { format!("{}.5", x2 / 2) }
}

/// Reads a supply written by [`half`].
fn parse_half(s: &str) -> Option<u16> {
    match s.split_once('.') {
        Some((w, "5")) => Some(w.parse::<u16>().ok()? * 2 + 1),
        Some((w, "0")) | Some((w, "")) => Some(w.parse::<u16>().ok()? * 2),
        Some(_) => None,
        None => Some(s.parse::<u16>().ok()? * 2),
    }
}

/// Reads a step line: `time frame supply/cap item [| note]`.
fn parse_step(line: &str, n: usize) -> Result<Step, Error> {
    let (main, note) = match line.split_once('|') {
        Some((m, note)) => (m.trim(), unescape(note.trim())),
        None => (line, String::new()),
    };
    let mut parts = main.split_whitespace();
    let (Some(_time), Some(frame), Some(supply)) = (parts.next(), parts.next(), parts.next()) else { return Err(Error::BadStep(n)) };
    let frame: u32 = frame.parse().map_err(|_| Error::BadStep(n))?;
    let (used, cap) = supply.split_once('/').ok_or(Error::BadStep(n))?;
    let (supply_x2, cap_x2) = (parse_half(used).ok_or(Error::BadStep(n))?, parse_half(cap).ok_or(Error::BadStep(n))?);
    let name = parts.collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err(Error::BadStep(n));
    }
    let (item, level) = item_from_name(&name).ok_or_else(|| Error::UnknownItem(n, name.clone()))?;
    Ok(Step { frame, supply_x2, cap_x2, item, level, note })
}

/// Name of an item as written in the file: the game's English name, with the
/// level after an upgrade's ("Protoss Ground Weapons 2").
pub fn item_name(item: Item, level: u8) -> String {
    let name = match item {
        Item::Unit(id) | Item::Building(id) => data::unit(id).map_or("?", |d| d.name),
        Item::Tech(id) => data::tech(id).map_or("?", |d| d.name),
        Item::Upgrade(id) => data::upgrade(id).map_or("?", |d| d.name),
    };
    if matches!(item, Item::Upgrade(_)) && level > 0 { format!("{name} {level}") } else { name.to_owned() }
}

/// The item a name stands for (see [`item_name`]); letter case does not matter.
pub fn item_from_name(name: &str) -> Option<(Item, u8)> {
    let name = name.trim();
    if let Some(d) = data::UNITS.iter().find(|d| d.name.eq_ignore_ascii_case(name)) {
        let item = if d.kind == Kind::Building { Item::Building(d.id) } else { Item::Unit(d.id) };
        return Some((item, 0));
    }
    if let Some(d) = data::TECHS.iter().find(|d| d.name.eq_ignore_ascii_case(name)) {
        return Some((Item::Tech(d.id), 0));
    }
    if let Some(d) = data::UPGRADES.iter().find(|d| d.name.eq_ignore_ascii_case(name)) {
        // Only 3-level upgrades have a level; without a number it is the first.
        return Some((Item::Upgrade(d.id), u8::from(d.cost_factor > 0)));
    }
    let (base, level) = name.rsplit_once(' ')?;
    let level: u8 = level.parse().ok().filter(|l| (1..=3).contains(l))?;
    let d = data::UPGRADES.iter().find(|d| d.name.eq_ignore_ascii_case(base.trim()) && d.cost_factor > 0)?;
    Some((Item::Upgrade(d.id), level))
}

/// Race an item belongs to.
fn item_race(item: Item) -> Option<Race> {
    match item {
        Item::Unit(id) | Item::Building(id) => data::unit(id).map(|d| d.race),
        Item::Tech(id) => data::tech(id).map(|d| d.race),
        Item::Upgrade(id) => data::upgrade(id).map(|d| d.race),
    }
}

/// Production time of an item, in frames.
fn build_time(item: Item, level: u8) -> u32 {
    (match item {
        Item::Unit(id) | Item::Building(id) => data::unit(id).map_or(0, |d| d.time),
        Item::Tech(id) => data::tech(id).map_or(0, |d| d.time),
        Item::Upgrade(id) => data::upgrade(id).map_or(0, |d| d.time_at(level)),
    }) as u32
}

/// The command that orders an item, as a replay would record it.
fn source_of(item: Item, race: Race) -> Source {
    // Lair, Hive, Greater Spire, Spore and Sunken Colony morph from a building.
    const BUILDING_MORPHS: [u16; 5] = [132, 133, 137, 144, 146];
    match item {
        Item::Tech(_) | Item::Upgrade(_) => Source::Research,
        Item::Building(id) if BUILDING_MORPHS.contains(&id) => Source::BuildingMorph,
        Item::Building(_) => Source::Build,
        // Archon and Dark Archon.
        Item::Unit(68 | 63) => Source::Merge,
        Item::Unit(_) if race == Race::Zerg => Source::UnitMorph,
        Item::Unit(_) => Source::Train,
    }
}

/// English name of a race, as written in the file.
fn race_name(r: Race) -> &'static str {
    match r {
        Race::Zerg => "Zerg",
        Race::Terran => "Terran",
        Race::Protoss => "Protoss",
        Race::Other(_) => "",
    }
}

fn race_from_name(s: &str) -> Option<Race> {
    match s.to_ascii_lowercase().as_str() {
        "zerg" | "z" => Some(Race::Zerg),
        "terran" | "t" => Some(Race::Terran),
        "protoss" | "p" => Some(Race::Protoss),
        _ => None,
    }
}

/// A value on one line: line breaks become `\n` and a backslash `\\`.
fn escape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    for c in v.chars() {
        match c {
            '\\' => out += "\\\\",
            '\n' => out += "\\n",
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// A step's note on one line: as [`escape`], and the note separator `|`
/// becomes `\|`.
fn escape_note(v: &str) -> String {
    escape(v).replace('|', "\\|")
}

/// Reads a value written by [`escape`] or [`escape_note`].
fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> BoFile {
        BoFile {
            title: "2 Gate Zealot".into(),
            race: Some(Race::Protoss),
            matchup: "PvZ".into(),
            player: "Krasnov".into(),
            map: "Apolo".into(),
            replay: "game.rep".into(),
            length: 16320,
            tags: "early, aggressive".into(),
            notes: "Line one\nLine two with a \\ and a |".into(),
            steps: vec![
                Step { frame: 1197, supply_x2: 16, cap_x2: 18, item: Item::Building(156), level: 0, note: String::new() },
                Step { frame: 2941, supply_x2: 24, cap_x2: 34, item: Item::Unit(65), level: 0, note: "To the natural | fast".into() },
                Step { frame: 9000, supply_x2: 61, cap_x2: 100, item: Item::Upgrade(0), level: 2, note: String::new() },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn round_trip() {
        let f = sample();
        let text = f.to_text();
        assert!(text.starts_with("BuildBase build-order 1\n"));
        assert!(text.contains("0:50    1197   8/9     Pylon\n"), "{text}");
        assert!(text.contains("30.5/50"), "{text}");
        assert_eq!(BoFile::parse(&text).unwrap(), f);
    }

    #[test]
    fn unknown_keys_and_sections_are_kept() {
        let text = "BuildBase build-order 1\ntitle = X\ncolour = red\n\n[steps]\n0:00 0 4/9 Probe\n\n[variation \"vs 9 pool\" from 1]\n0:10 240 5/9 Pylon\n";
        let f = BoFile::parse(text).unwrap();
        assert_eq!(f.steps.len(), 1);
        let again = f.to_text();
        assert!(again.contains("colour = red\n"));
        assert!(again.contains("[variation \"vs 9 pool\" from 1]\n0:10 240 5/9 Pylon\n"));
        assert_eq!(BoFile::parse(&again).unwrap(), f);
    }

    #[test]
    fn errors_name_the_line() {
        assert_eq!(BoFile::parse("hello"), Err(Error::NotBuildOrder));
        assert_eq!(BoFile::parse("BuildBase build-order 9"), Err(Error::NewerVersion(9)));
        assert_eq!(BoFile::parse("BuildBase build-order 1\n[steps]\n0:00 x 4/9 Probe"), Err(Error::BadStep(3)));
        assert_eq!(BoFile::parse("BuildBase build-order 1\n\n[steps]\n0:00 0 4/9 Banana"), Err(Error::UnknownItem(4, "Banana".into())));
    }

    #[test]
    fn every_item_name_reads_back() {
        for d in data::UNITS {
            let item = if d.kind == Kind::Building { Item::Building(d.id) } else { Item::Unit(d.id) };
            assert_eq!(item_from_name(&item_name(item, 0)), Some((item, 0)), "{}", d.name);
        }
        for d in data::TECHS {
            assert_eq!(item_from_name(d.name), Some((Item::Tech(d.id), 0)), "{}", d.name);
        }
        for d in data::UPGRADES.iter().filter(|d| d.cost_factor == 0) {
            assert_eq!(item_from_name(d.name), Some((Item::Upgrade(d.id), 0)), "{}", d.name);
        }
        for d in data::UPGRADES.iter().filter(|d| d.cost_factor > 0) {
            for level in 1..=3 {
                assert_eq!(item_from_name(&item_name(Item::Upgrade(d.id), level)), Some((Item::Upgrade(d.id), level)), "{}", d.name);
            }
        }
    }

    #[test]
    fn replays_become_build_orders_and_back() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../tests/corpus");
        let mut checked = 0;
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten().take(20) {
            let Ok(bytes) = std::fs::read(entry.path()) else { continue };
            let Ok(bo) = rep_core::parse(&bytes) else { continue };
            for i in 0..bo.players.len() {
                let f = BoFile::from_replay(&bo, i, "x.rep");
                let back = BoFile::parse(&f.to_text()).unwrap();
                assert_eq!(back, f);
                let doc = back.to_build_order();
                let ok: Vec<&Event> = bo.players[i].events.iter().filter(|e| e.status == Status::Ok).collect();
                assert_eq!(doc.players[0].events.len(), ok.len());
                for (a, b) in doc.players[0].events.iter().zip(ok) {
                    assert_eq!((a.frame, a.item, a.level, a.supply_x2), (b.frame, b.item, b.level, b.supply_x2));
                    assert_eq!(a.source, b.source, "{:?}", a.item);
                }
                checked += 1;
            }
        }
        assert!(checked > 0);
    }

    #[test]
    fn file_names_are_safe() {
        assert_eq!(file_name("a/b: c?"), "a_b_ c_.bo");
        assert_eq!(file_name("  "), "build order.bo");
        assert_eq!(default_name("Krasnov", "Apolo"), "Krasnov - Apolo");
        assert_eq!(default_name("Krasnov", ""), "Krasnov");
    }
}

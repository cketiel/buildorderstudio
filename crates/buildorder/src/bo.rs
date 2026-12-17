//! `.bo` files: one player's build order, as UTF-8 text (see
//! `docs/FILE-FORMATS.md`).
//!
//! ```text
//! BuildOrderStudio build-order 1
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

use replay::build_order::{BuildOrder, Event, Item, PlayerBuild, Source, Status, frame_to_ms};
use replay::container::Format;
use replay::data::{self, Kind};
use replay::header::{Header, Player, Race, player_type};

/// Signature on the first line.
const MAGIC: &str = "BuildOrderStudio build-order";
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
    /// The supply was typed by the user: it is kept, and the steps after it
    /// count from it.
    pub manual_supply: bool,
    pub item: Item,
    /// Upgrade level (1–3); 0 for everything else.
    pub level: u8,
    pub note: String,
    /// What happened to the order in the game (only steps saved from a
    /// replay are anything but `Ok`).
    pub status: Status,
    /// When a cancelled or lost order stopped being there.
    pub end_frame: Option<u32>,
    /// What the order waits for, when it is written that way ("when the
    /// Spawning Pool finishes"): its moment can be worked out from it.
    pub anchor: Option<Anchor>,
}

/// What a step waits for (see `docs/FILE-FORMATS.md`): written after the item
/// as `@done(Spawning Pool)`, `@pct(50 Lair)`, `@gas(100)` or `@min(300)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// When an item ordered before finishes.
    Done(Item, u8),
    /// When an item ordered before is that far done (per cent).
    Percent(u8, Item, u8),
    /// When the player has that much gas.
    Gas(u16),
    /// When the player has that many minerals.
    Minerals(u16),
}

impl Anchor {
    /// The anchor as written in a step line.
    pub fn text(self) -> String {
        match self {
            Anchor::Done(item, level) => format!("@done({})", item_name(item, level)),
            Anchor::Percent(pct, item, level) => format!("@pct({pct} {})", item_name(item, level)),
            Anchor::Gas(n) => format!("@gas({n})"),
            Anchor::Minerals(n) => format!("@min({n})"),
        }
    }

    /// Reads what [`Self::text`] writes.
    pub fn parse(text: &str) -> Option<Anchor> {
        let text = text.trim();
        let (kind, rest) = text.strip_prefix('@')?.split_once('(')?;
        let arg = rest.strip_suffix(')')?.trim();
        match kind.trim() {
            "done" => item_from_name(arg).map(|(i, l)| Anchor::Done(i, l)),
            "pct" => {
                let (pct, name) = arg.split_once(' ')?;
                let (i, l) = item_from_name(name)?;
                Some(Anchor::Percent(pct.trim().parse().ok().filter(|p| *p <= 100)?, i, l))
            }
            "gas" => arg.parse().ok().map(Anchor::Gas),
            "min" => arg.parse().ok().map(Anchor::Minerals),
            _ => None,
        }
    }
}

/// A variation: another line of steps that leaves the main line (or another
/// variation) at one of its steps, usually as an answer to something the
/// opponent does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Variation {
    /// "2", or "2.1" for a variation of variation 2.
    pub id: String,
    pub name: String,
    /// Step of the line it leaves (from 1) where it starts: its own steps
    /// replace that line's from there on.
    pub from: usize,
    /// What makes the player take it: "1:45 | Two Gateways and no Nexus".
    pub trigger: String,
    /// The opponent's steps that lead to it (what is seen), if written.
    pub opponent_steps: Vec<Step>,
    /// The opponent's line as a build order of the database, by its id
    /// (`zvp-9-pool`), written instead of its steps. It is shown, not edited.
    pub opponent_id: String,
    pub steps: Vec<Step>,
}

impl Variation {
    /// Id of the line it leaves: `None` for the main line.
    pub fn parent(&self) -> Option<&str> {
        self.id.rsplit_once('.').map(|(p, _)| p)
    }

    /// Number shown on its badge: the last part of its id.
    pub fn number(&self) -> &str {
        self.id.rsplit_once('.').map_or(self.id.as_str(), |(_, n)| n)
    }

    /// Time and text of the trigger ("1:45", "Two Gateways"), either may be empty.
    pub fn trigger_parts(&self) -> (&str, &str) {
        match self.trigger.split_once('|') {
            Some((t, x)) => (t.trim(), x.trim()),
            None => ("", self.trigger.trim()),
        }
    }
}

impl Step {
    /// A new step, carried out, whose supply is worked out later.
    pub fn new(frame: u32, item: Item, level: u8) -> Step {
        Step {
            frame,
            supply_x2: 0,
            cap_x2: 0,
            manual_supply: false,
            item,
            level,
            note: String::new(),
            status: Status::Ok,
            end_frame: None,
            anchor: None,
        }
    }

    /// The order went through in the game: it counts for supply and for the
    /// tech tree (a lost building counted until it was gone).
    pub fn carried_out(&self) -> bool {
        matches!(self.status, Status::Ok | Status::Lost)
    }
}

/// Where a build order comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Origin {
    /// Written by hand.
    #[default]
    Scratch,
    /// Saved from a replay and untouched: the replay's own orders.
    Replay,
    /// Saved from a replay and changed afterwards: no longer the replay's
    /// original values.
    Edited,
}

impl Origin {
    fn key(self) -> &'static str {
        match self {
            Origin::Scratch => "scratch",
            Origin::Replay => "replay",
            Origin::Edited => "edited",
        }
    }
}

/// A supply difference found in a build order: the supply typed in a step is
/// not what the steps before it give.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SupplyWarning {
    pub step: usize,
    /// Supply used and available the steps give, in half units.
    pub supply_x2: u16,
    pub cap_x2: u16,
}

/// Someone credited on a build order: `contributor = name | what | date | link`.
// The editor panel is its first user.
#[allow(dead_code)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contributor {
    /// The name they chose to be credited with.
    pub name: String,
    /// What they did, in a few words.
    pub what: String,
    /// When, as `YYYY-MM-DD`.
    pub date: String,
    /// Where to find them (a profile, a channel, a site); may be empty.
    pub link: String,
}

#[allow(dead_code)]
impl Contributor {
    /// Reads a `contributor` value; `None` without a name.
    pub fn parse(v: &str) -> Option<Contributor> {
        let mut parts = v.splitn(4, '|').map(str::trim);
        let name = parts.next().filter(|n| !n.is_empty())?.to_owned();
        let mut next = || parts.next().unwrap_or("").to_owned();
        Some(Contributor { name, what: next(), date: next(), link: next() })
    }

    /// The value as written in the file.
    pub fn text(&self) -> String {
        let base = format!("{} | {} | {}", self.name, self.what.replace('|', "/"), self.date);
        if self.link.is_empty() { base } else { format!("{base} | {}", self.link) }
    }
}

/// A build order file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoFile {
    pub origin: Origin,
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
    /// Colour of the player (palette index, see [`COLORS`]).
    pub color: Option<u32>,
    /// The other player of the game, if the file holds both: its name
    /// (`player`), race, colour and steps; its other fields stay empty.
    pub opponent: Option<Box<BoFile>>,
    /// Other lines of steps, in file order (see [`Variation`]).
    pub variations: Vec<Variation>,
    /// The help that explains the build order, in Markdown, per language
    /// code (`[help es]`), in file order. The official database keeps its
    /// help in `help/<lang>/builds/<id>.md` instead.
    pub help: Vec<(String, String)>,
    /// Header lines with keys this version does not know, kept as they are.
    extra_keys: Vec<(String, String)>,
    /// Sections this version does not know, kept as they are.
    extra_sections: String,
}

impl BoFile {
    /// The build order of one player of a replay, faithful to it: every
    /// order in time order, with what happened to it (accepted, cancelled,
    /// lost, turned down). `replay` is the replay's file name.
    pub fn from_replay(bo: &BuildOrder, player: usize, replay: &str) -> BoFile {
        let pb = &bo.players[player];
        let race = pb.player.race;
        let others: String = bo.players.iter().enumerate().filter(|&(i, _)| i != player).map(|(_, p)| p.player.race.letter()).collect();
        let matchup = if others.is_empty() { race.letter().to_string() } else { format!("{}v{}", race.letter(), others) };
        BoFile {
            origin: Origin::Replay,
            title: default_name(&pb.player.name, &bo.header.map_name),
            race: Some(race),
            matchup,
            // Values are one trimmed line each, as the file stores them.
            player: pb.player.name.trim().to_owned(),
            map: bo.header.map_name.trim().to_owned(),
            replay: replay.to_owned(),
            length: bo.header.frames,
            color: pb.player.color,
            steps: pb
                .events
                .iter()
                .map(|e| Step {
                    frame: e.frame,
                    supply_x2: e.supply_x2,
                    cap_x2: e.supply_cap_x2,
                    manual_supply: false,
                    item: e.item,
                    // A turned-down 3-level upgrade has no level of its own:
                    // the file names it as the first.
                    level: match e.item {
                        Item::Upgrade(id) if e.level == 0 && data::upgrade(id).is_some_and(|d| d.max_level() > 1) => 1,
                        _ => e.level,
                    },
                    note: String::new(),
                    status: e.status,
                    end_frame: e.end_frame,
                    anchor: None,
                })
                .collect(),
            ..Default::default()
        }
    }

    /// The build orders of two players of a replay in one file: `player`'s
    /// own, and `other`'s as its opponent.
    pub fn from_replay_both(bo: &BuildOrder, player: usize, other: usize, replay: &str) -> BoFile {
        let mut f = BoFile::from_replay(bo, player, replay);
        let o = BoFile::from_replay(bo, other, replay);
        let (pa, pb) = (&bo.players[player].player, &bo.players[other].player);
        f.title = default_name(&format!("{} vs {}", pa.name.trim(), pb.name.trim()), &bo.header.map_name);
        f.matchup = format!("{}v{}", pa.race.letter(), pb.race.letter());
        let mut side = BoFile::new_player(&o.player, o.race.unwrap_or(pb.race), o.color.unwrap_or(1));
        side.color = o.color;
        side.steps = o.steps;
        f.opponent = Some(Box::new(side));
        f
    }

    /// Text of the file.
    pub fn to_text(&self) -> String {
        let mut out = format!("{MAGIC} {VERSION}\n");
        let mut key = |k: &str, v: &str| {
            if !v.is_empty() {
                out += &format!("{k} = {}\n", escape(v));
            }
        };
        key("origin", self.origin.key());
        key("title", &self.title);
        key("race", self.race.map_or("", race_name));
        key("matchup", &self.matchup);
        key("player", &self.player);
        key("map", &self.map);
        key("replay", &self.replay);
        key("length", &if self.length > 0 { self.length.to_string() } else { String::new() });
        key("tags", &self.tags);
        key("notes", &self.notes);
        key("color", self.color.map_or("", color_name));
        if let Some(o) = &self.opponent {
            key("opponent", &o.player);
            key("opponent-race", o.race.map_or("", race_name));
            key("opponent-color", o.color.map_or("", color_name));
        }
        for (k, v) in &self.extra_keys {
            out += &format!("{k} = {v}\n");
        }
        out += "\n[steps]\n# time  frame  supply  item  | note\n";
        write_steps(&mut out, &self.steps);
        if let Some(o) = &self.opponent {
            out += "\n[opponent-steps]\n";
            write_steps(&mut out, &o.steps);
        }
        for v in &self.variations {
            out += &format!("\n[variation {} \"{}\" from {}]\n", v.id, v.name.replace('"', "'"), v.from);
            if !v.trigger.is_empty() {
                out += &format!("trigger = {}\n", escape(&v.trigger));
            }
            write_steps(&mut out, &v.steps);
            if !v.opponent_id.is_empty() {
                out += &format!("\n[variation-opponent {}]\nid = {}\n", v.id, v.opponent_id);
            } else if !v.opponent_steps.is_empty() {
                out += &format!("\n[variation-opponent {}]\n", v.id);
                write_steps(&mut out, &v.opponent_steps);
            }
        }
        for (lang, text) in &self.help {
            out += &format!("\n[help {lang}]\n");
            for line in text.trim_end().lines() {
                let body = line.trim_start();
                out += &line[..line.len() - body.len()];
                if body.starts_with('[') {
                    out.push('\\');
                }
                out += body;
                out.push('\n');
            }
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

    /// Values of a header key this version keeps as it is (database
    /// fields such as `id`, `alias` or `counters`), in file order.
    pub fn values<'a>(&'a self, key: &'a str) -> impl Iterator<Item = String> + 'a {
        self.extra_keys.iter().filter(move |(k, _)| k == key).map(|(_, v)| unescape(v))
    }

    /// Replaces the values of a kept header key (see [`Self::values`]).
    /// They take the place of the first old value, so the file keeps its order.
    pub fn set_values(&mut self, key: &str, values: &[&str]) {
        let at = self.extra_keys.iter().position(|(k, _)| k == key).unwrap_or(self.extra_keys.len());
        let before = self.extra_keys[..at].iter().filter(|(k, _)| k == key).count();
        self.extra_keys.retain(|(k, _)| k != key);
        let at = at - before;
        let new: Vec<(String, String)> = values.iter().map(|v| (key.to_owned(), escape(v))).collect();
        self.extra_keys.splice(at..at, new);
    }

    /// The people credited on the build order (`contributor` keys), in
    /// file order: the original author first.
    #[allow(dead_code)]
    pub fn contributors(&self) -> Vec<Contributor> {
        self.values("contributor").filter_map(|v| Contributor::parse(&v)).collect()
    }

    /// Credits someone, after the existing contributors.
    #[allow(dead_code)]
    pub fn add_contributor(&mut self, c: &Contributor) {
        let mut all: Vec<String> = self.values("contributor").collect();
        all.push(c.text());
        self.set_values("contributor", &all.iter().map(String::as_str).collect::<Vec<_>>());
    }

    /// The help in a language, if the file has it.
    #[allow(dead_code)]
    pub fn help_in(&self, lang: &str) -> Option<&str> {
        self.help.iter().find(|(l, _)| l == lang).map(|(_, t)| t.as_str())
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
        let mut origin = None;
        // Section the line belongs to: None = the header keys.
        let mut section: Option<String> = None;
        for (i, raw) in lines {
            let line = raw.trim();
            if line.starts_with('[') && line.ends_with(']') {
                let name = line[1..line.len() - 1].trim().to_owned();
                if let Some(v) = parse_variation_head(&name, &f.variations) {
                    section = Some(format!("variation {}", v.id));
                    f.variations.push(v);
                    continue;
                }
                if let Some(id) = name.strip_prefix("variation-opponent ") {
                    section = Some(format!("variation-opponent {}", id.trim()));
                    continue;
                }
                if let Some(lang) = name.strip_prefix("help ").map(str::trim).filter(|l| !l.is_empty()) {
                    f.help.push((lang.to_owned(), String::new()));
                    section = Some("help".to_owned());
                    continue;
                }
                if name != "steps" && name != "opponent-steps" {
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
                        "origin" => {
                            origin = Some(match v {
                                "replay" => Origin::Replay,
                                "edited" => Origin::Edited,
                                _ => Origin::Scratch,
                            })
                        }
                        "title" => f.title = unescape(v),
                        "race" => f.race = race_from_name(v),
                        "matchup" => f.matchup = unescape(v),
                        "player" => f.player = unescape(v),
                        "map" => f.map = unescape(v),
                        "replay" => f.replay = unescape(v),
                        "length" => f.length = v.parse().unwrap_or(0),
                        "tags" => f.tags = unescape(v),
                        "notes" => f.notes = unescape(v),
                        "color" => f.color = color_from_name(v),
                        "opponent" => f.opponent_mut().player = unescape(v),
                        "opponent-race" => f.opponent_mut().race = race_from_name(v),
                        "opponent-color" => f.opponent_mut().color = color_from_name(v),
                        _ => f.extra_keys.push((k.to_owned(), v.to_owned())),
                    }
                }
                Some("steps") => {
                    if line.is_empty() || line.starts_with('#') {
                        continue;
                    }
                    f.steps.push(parse_step(line, i + 1)?);
                }
                Some("opponent-steps") => {
                    if line.is_empty() || line.starts_with('#') {
                        continue;
                    }
                    let st = parse_step(line, i + 1)?;
                    f.opponent_mut().steps.push(st);
                }
                Some(s) if s.starts_with("variation ") || s.starts_with("variation-opponent ") => {
                    if line.is_empty() || line.starts_with('#') {
                        continue;
                    }
                    let (opp, id) = match s.strip_prefix("variation-opponent ") {
                        Some(id) => (true, id),
                        None => (false, &s["variation ".len()..]),
                    };
                    let Some(v) = f.variations.iter_mut().find(|v| v.id == id) else { continue };
                    if let Some((k, val)) = line.split_once('=') {
                        match (opp, k.trim()) {
                            (false, "trigger") => {
                                v.trigger = unescape(val.trim());
                                continue;
                            }
                            (true, "id") => {
                                v.opponent_id = val.trim().to_owned();
                                continue;
                            }
                            _ => {}
                        }
                    }
                    let st = parse_step(line, i + 1)?;
                    if opp { v.opponent_steps.push(st) } else { v.steps.push(st) }
                }
                Some("help") => {
                    let text = &mut f.help.last_mut().expect("a help section was opened").1;
                    let raw = raw.trim_end_matches('\r');
                    let indent = raw.len() - raw.trim_start().len();
                    match raw.trim_start().strip_prefix("\\[") {
                        Some(rest) => {
                            text.push_str(&raw[..indent]);
                            text.push('[');
                            text.push_str(rest);
                        }
                        None => text.push_str(raw),
                    }
                    text.push('\n');
                }
                Some(_) => {
                    f.extra_sections += raw;
                    f.extra_sections.push('\n');
                }
            }
        }
        for (_, text) in &mut f.help {
            let trimmed = text.trim_matches('\n').to_owned();
            *text = trimmed;
        }
        for v in &mut f.variations {
            v.steps.sort_by_key(|s| s.frame);
            v.opponent_steps.sort_by_key(|s| s.frame);
        }
        // Hand-written files may list the steps out of order.
        f.steps.sort_by_key(|s| s.frame);
        if let Some(o) = &mut f.opponent {
            o.steps.sort_by_key(|s| s.frame);
            o.origin = Origin::Scratch;
        }
        // Files from before the origin key: saved from a replay if they name one.
        f.origin = origin.unwrap_or(if f.replay.is_empty() { Origin::Scratch } else { Origin::Replay });
        Ok(f)
    }

    /// Supply used and available before each step, as the steps give it:
    /// four workers and the main building at the start, each order's supply,
    /// and each supply building or Overlord once it is done (until it is
    /// lost). A supply typed by the user is taken as it is, and the steps
    /// after it count from it.
    fn supply_by_steps(&self) -> Vec<(u16, u16)> {
        let race = self.race();
        let mut used: i32 = 8;
        // Supply providers: (done frame, gone frame, supply).
        let mut providers: Vec<(u32, u32, u16)> = Vec::new();
        self.steps
            .iter()
            .map(|st| {
                let alive = providers.iter().filter(|&&(done, gone, _)| done <= st.frame && st.frame < gone).map(|&(_, _, p)| p);
                let cap = (data::start_supply_cap_x2(race) + alive.sum::<u16>()).min(MAX_SUPPLY_X2);
                let here = (used.max(0) as u16, cap);
                if st.manual_supply {
                    used = st.supply_x2 as i32;
                }
                if st.carried_out() {
                    used += supply_delta(st.item, race);
                    if let Item::Unit(id) | Item::Building(id) = st.item
                        && let Some(d) = data::unit(id)
                        && d.provides_x2 > 0
                    {
                        let gone = if st.status == Status::Lost { st.end_frame.unwrap_or(u32::MAX) } else { u32::MAX };
                        providers.push((st.frame + d.time as u32, gone, d.provides_x2));
                    }
                }
                here
            })
            .collect()
    }

    /// Works out the supply of every step again (see [`Self::supply_by_steps`]);
    /// a supply typed by the user stays.
    pub fn recompute_supply(&mut self) {
        if let Some(o) = &mut self.opponent {
            o.recompute_supply();
        }
        let by_steps = self.supply_by_steps();
        for (st, (used, cap)) in self.steps.iter_mut().zip(by_steps) {
            if !st.manual_supply {
                st.supply_x2 = used;
                st.cap_x2 = cap;
            }
        }
    }

    /// Works out the moment of every step again from the game's costs and
    /// times (see `retime`), for build orders written by hand: the main line,
    /// the opponent and each variation. The steps keep their order; supply is
    /// worked out again too.
    pub fn retime(&mut self) {
        let race = self.race();
        let main = crate::retime::frames(&self.steps, race);
        for (st, f) in self.steps.iter_mut().zip(main) {
            st.frame = f;
        }
        if let Some(o) = &mut self.opponent {
            let frames = crate::retime::frames(&o.steps, o.race());
            for (st, f) in o.steps.iter_mut().zip(frames) {
                st.frame = f;
            }
        }
        let other = self.opponent_race();
        // Parents come before their variations in the list, so each line is
        // built from lines already worked out.
        let mut order: Vec<usize> = (0..self.variations.len()).collect();
        order.sort_by_key(|&i| self.variations[i].id.matches('.').count());
        for i in order {
            let id = self.variations[i].id.clone();
            let shared = self.shared_steps(&id).min(self.line(self.variations[i].parent()).len());
            let line = self.line(Some(&id));
            let mut tmp = BoFile { race: Some(race), steps: line, ..Default::default() };
            let frames = crate::retime::frames(&tmp.steps, race);
            for (st, f) in tmp.steps.iter_mut().zip(frames) {
                st.frame = f;
            }
            tmp.recompute_supply();
            let v = &mut self.variations[i];
            for (st, done) in v.steps.iter_mut().zip(tmp.steps.into_iter().skip(shared)) {
                st.frame = done.frame;
                if !st.manual_supply {
                    st.supply_x2 = done.supply_x2;
                    st.cap_x2 = done.cap_x2;
                }
            }
            let mut opp = BoFile { race: Some(other), steps: v.opponent_steps.clone(), ..Default::default() };
            let frames = crate::retime::frames(&opp.steps, other);
            for (st, f) in opp.steps.iter_mut().zip(frames) {
                st.frame = f;
            }
            opp.recompute_supply();
            v.opponent_steps = opp.steps;
        }
        self.recompute_supply();
    }

    /// The step's order takes more supply than is available at its moment.
    pub fn over_supply(&self, i: usize) -> bool {
        let Some(st) = self.steps.get(i) else { return false };
        let delta = supply_delta(st.item, self.race());
        st.carried_out() && delta > 0 && st.supply_x2 as i32 + delta > st.cap_x2 as i32
    }

    /// Steps whose typed supply is not what the steps before them give.
    pub fn supply_warnings(&self) -> Vec<SupplyWarning> {
        self.supply_by_steps()
            .into_iter()
            .enumerate()
            .filter(|&(i, (used, cap))| {
                let st = &self.steps[i];
                st.manual_supply && (st.supply_x2, st.cap_x2) != (used, cap)
            })
            .map(|(step, (supply_x2, cap_x2))| SupplyWarning { step, supply_x2, cap_x2 })
            .collect()
    }

    /// Puts a step where its frame belongs (after the steps of the same frame)
    /// and returns its index.
    pub fn insert_step(&mut self, step: Step) -> usize {
        let i = self.steps.partition_point(|s| s.frame <= step.frame);
        self.steps.insert(i, step);
        i
    }

    /// Changes the frame of a step, keeping the steps in time order. Returns
    /// the step's new index.
    pub fn move_step(&mut self, i: usize, frame: u32) -> usize {
        let mut step = self.steps.remove(i);
        step.frame = frame;
        self.insert_step(step)
    }

    /// Moves a step later and pushes back, by the same amount, what depends
    /// on it: a unit of the building, the next unit of the same building,
    /// whatever needs it finished, and what depends on those in turn. Each
    /// pushed step keeps its distance to what holds it back. Moving a step
    /// earlier pushes nothing (it is moved alone). Returns the step's new
    /// index and the steps pushed, with how many frames, in time order.
    pub fn move_step_pushing(&mut self, i: usize, frame: u32) -> (usize, Vec<(Item, u8, u32, u32)>) {
        let Some(old_frame) = self.steps.get(i).map(|s| s.frame) else { return (i, Vec::new()) };
        if frame <= old_frame {
            return (self.move_step(i, frame), Vec::new());
        }
        let race = self.race();
        let original: Vec<u32> = self.steps.iter().map(|s| s.frame).collect();
        let before = replay::tech::bounds(race, &self.player_build(0, "").events);
        self.steps[i].frame = frame;
        for _ in 0..self.steps.len().max(1) {
            let now = replay::tech::bounds(race, &self.player_build(0, "").events);
            let mut changed = false;
            for j in 0..self.steps.len() {
                if j == i {
                    continue;
                }
                let (Some(o), Some(n)) = (before[j], now[j]) else { continue };
                if n.at <= o.at {
                    continue;
                }
                // Same distance to what holds it back as before.
                let target = (n.at as i64 + original[j] as i64 - o.at as i64).max(0) as u32;
                if target > self.steps[j].frame {
                    self.steps[j].frame = target;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        let pushed: Vec<(usize, u32)> = (0..self.steps.len())
            .filter(|&j| j != i && self.steps[j].frame != original[j])
            .map(|j| (j, self.steps[j].frame - original[j]))
            .collect();
        // Back in time order; a moved step goes after those of its frame.
        let mut idx: Vec<usize> = (0..self.steps.len()).collect();
        idx.sort_by_key(|&k| (self.steps[k].frame, k == i || pushed.iter().any(|p| p.0 == k), k));
        let new_i = idx.iter().position(|&k| k == i).unwrap_or(i);
        let mut list: Vec<(Item, u8, u32, u32)> =
            pushed.iter().map(|&(j, d)| (self.steps[j].item, self.steps[j].level, self.steps[j].frame, d)).collect();
        list.sort_by_key(|x| x.2);
        let mut steps: Vec<Option<Step>> = std::mem::take(&mut self.steps).into_iter().map(Some).collect();
        self.steps = idx.iter().filter_map(|&k| steps[k].take()).collect();
        (new_i, list)
    }

    /// Moves every step that breaks a game rule (too early for what it needs,
    /// a busy building, no larva) to the first frame the rules allow. Works
    /// in time order from step `from` (earlier steps are left alone); a later
    /// step moves only if it then breaks a rule itself, and only by what it
    /// lacks. Returns each step moved: item, level, old frame and new frame.
    pub fn fix_rules(&mut self, from: usize) -> Vec<(Item, u8, u32, u32)> {
        let race = self.race();
        let mut moved: Vec<(Item, u8, u32, u32)> = Vec::new();
        for _ in 0..self.steps.len() * 4 + 1 {
            let ev = self.player_build(0, "").events;
            let bounds = replay::tech::bounds(race, &ev);
            let Some((i, lack)) = (from..self.steps.len())
                .filter_map(|k| bounds.get(k).copied().flatten().map(|b| (k, b.early(ev[k].frame))).filter(|x| x.1 > 0))
                .next()
            else {
                break;
            };
            let old = self.steps[i].frame;
            let (item, level) = (self.steps[i].item, self.steps[i].level);
            let mut step = self.steps.remove(i);
            step.frame = old + lack;
            let at = from + self.steps[from..].partition_point(|s| s.frame <= step.frame);
            self.steps.insert(at, step);
            match moved.iter_mut().find(|m| m.0 == item && m.1 == level && m.3 == old) {
                Some(m) => m.3 = old + lack,
                None => moved.push((item, level, old, old + lack)),
            }
        }
        self.recompute_supply();
        moved
    }

    /// `fix_rules` on a variation's own steps, and on its opponent's steps.
    /// Returns the moves of the line and of the opponent.
    #[allow(clippy::type_complexity)]
    pub fn fix_variation_rules(&mut self, id: &str) -> Option<(Vec<(Item, u8, u32, u32)>, Vec<(Item, u8, u32, u32)>)> {
        let shared = self.shared_steps(id);
        let mut view = self.variation_view(id)?;
        let own = view.fix_rules(shared);
        let line = view.steps;
        if !self.set_variation_line(id, line) {
            return None;
        }
        let other = self.opponent_race();
        let v = self.variations.iter_mut().find(|v| v.id == id)?;
        let mut opp = BoFile { race: Some(other), steps: v.opponent_steps.clone(), ..Default::default() };
        let theirs = opp.fix_rules(0);
        v.opponent_steps = opp.steps;
        Some((own, theirs))
    }

    /// A file of one player with nothing in it yet.
    pub fn new_player(name: &str, race: Race, color: u32) -> BoFile {
        BoFile { player: name.trim().to_owned(), race: Some(race), color: Some(color), ..Default::default() }
    }

    /// The opponent, created empty if the file has none yet.
    pub fn opponent_mut(&mut self) -> &mut BoFile {
        self.opponent.get_or_insert_with(Box::default)
    }

    /// Number of players the file holds (1 or 2).
    pub fn sides(&self) -> usize {
        1 + usize::from(self.opponent.is_some())
    }

    /// A player of the file: 0 = its own, 1 = the opponent.
    pub fn side(&self, i: usize) -> &BoFile {
        match (&self.opponent, i) {
            (Some(o), 1) => o,
            _ => self,
        }
    }

    /// A variation's whole line as a build order of its own, to edit it.
    pub fn variation_view(&self, id: &str) -> Option<BoFile> {
        self.variation(id)?;
        let mut v = self.clone();
        v.steps = self.line(Some(id));
        v.variations.clear();
        v.opponent = None;
        Some(v)
    }

    /// Takes back an edited whole line of a variation. Returns false (and
    /// changes nothing) when the steps it shares with its line were touched:
    /// those belong to that line.
    pub fn set_variation_line(&mut self, id: &str, line: Vec<Step>) -> bool {
        let shared = self.shared_steps(id);
        let base = self.line(Some(id));
        let key = |s: &Step| (s.frame, s.item, s.level, s.note.clone());
        if line.len() < shared || line[..shared].iter().map(key).ne(base[..shared].iter().map(key)) {
            return false;
        }
        match self.variations.iter_mut().find(|v| v.id == id) {
            Some(v) => {
                v.steps = line[shared..].to_vec();
                true
            }
            None => false,
        }
    }

    #[allow(clippy::unnecessary_unwrap)] // a match on `self.opponent` cannot also return `self`
    pub fn side_mut(&mut self, i: usize) -> &mut BoFile {
        if i == 1 && self.opponent.is_some() {
            return self.opponent.as_mut().expect("checked");
        }
        self
    }

    /// The matchup the players' races give ("PvZ"), or the first race and
    /// "vX" when there is no opponent.
    pub fn races_matchup(&self) -> String {
        let me = self.race().letter();
        match &self.opponent {
            Some(o) => format!("{me}v{}", o.race().letter()),
            None => format!("{me}vX"),
        }
    }

    /// The opponent's race: the opponent's own, or the one the matchup names.
    pub fn opponent_race(&self) -> Race {
        // Their header, else the matchup's second letter (ZvP: Protoss).
        let from_matchup = match self.matchup.as_bytes().get(2).map(u8::to_ascii_uppercase) {
            Some(b'P') => Some(Race::Protoss),
            Some(b'T') => Some(Race::Terran),
            Some(b'Z') => Some(Race::Zerg),
            _ => None,
        };
        self.opponent.as_ref().map(|o| o.race()).or(from_matchup).unwrap_or(self.race())
    }

    /// The race: the one written, or the one of the items.
    pub fn race(&self) -> Race {
        self.race.unwrap_or_else(|| self.steps.iter().find_map(|s| item_race(s.item)).unwrap_or(Race::Other(0xff)))
    }

    /// A variation by its id.
    pub fn variation(&self, id: &str) -> Option<&Variation> {
        self.variations.iter().find(|v| v.id == id)
    }

    /// Variations that leave a line (`None` = the main line), in file order.
    pub fn branches_of<'a>(&'a self, line: Option<&'a str>) -> impl Iterator<Item = &'a Variation> + 'a {
        self.variations.iter().filter(move |v| v.parent() == line)
    }

    /// Every step of a line, from the start of the game: the main line's, or a
    /// variation's own steps after the steps of the line it leaves.
    pub fn line(&self, id: Option<&str>) -> Vec<Step> {
        let Some(v) = id.and_then(|id| self.variation(id)) else { return self.steps.clone() };
        let mut steps = self.line(v.parent());
        steps.truncate(v.from.saturating_sub(1));
        steps.extend(v.steps.iter().cloned());
        steps
    }

    /// Number of steps a line shares with the line it leaves.
    pub fn shared_steps(&self, id: &str) -> usize {
        self.variation(id).map_or(0, |v| v.from.saturating_sub(1))
    }

    /// The build order as the viewer shows it with a variation open: the main
    /// line next to the variation's whole line (and nothing else).
    pub fn to_build_order_with(&self, variation: Option<&str>, lookup: &dyn Fn(&str) -> Option<BoFile>, word: &str) -> BuildOrder {
        let mine = self.color.unwrap_or(1);
        // A reference line's colour: chosen in the file, or apart from ours.
        let theirs = self.values("reference-color").find_map(|v| color_from_name(&v)).unwrap_or(if mine == 0 { 1 } else { 0 });
        // The opponent's line shown on the left: read from the database by
        // its id, or written in the file; never edited here.
        let reference = |file: Option<BoFile>, steps: &[Step], name: &str, slot: u8| -> Option<PlayerBuild> {
            let mut r = match file {
                Some(f) => f,
                None if !steps.is_empty() => BoFile { race: Some(self.opponent_race()), steps: steps.to_vec(), ..Default::default() },
                None => return None,
            };
            r.opponent = None;
            r.color = Some(theirs);
            if r.race.is_none() {
                r.race = Some(self.opponent_race());
            }
            r.recompute_supply();
            let name = if name.is_empty() { r.title.clone() } else { name.to_owned() };
            let mut p = r.player_build(slot, &name);
            p.reference = true;
            Some(p)
        };
        let Some(v) = variation.and_then(|id| self.variation(id)) else {
            let mut bo = self.to_build_order();
            if self.opponent.is_none()
                && let Some(id) = self.values("main-vs").next()
                && let Some(p) = reference(lookup(&id), &[], "", 1)
            {
                bo.header.players.push(p.player.clone());
                bo.players.push(p);
            }
            return bo;
        };
        let mut side = BoFile::new_player(&variation_title(word, v), self.race(), mine);
        side.steps = self.line(Some(&v.id));
        side.recompute_supply();
        let them = if v.opponent_id.is_empty() { None } else { lookup(&v.opponent_id) };
        let name = if them.is_some() { String::new() } else { v.name.trim_start_matches("vs ").to_owned() };
        let mut left = reference(them, &v.opponent_steps, &name, 0);
        if left.is_none() {
            // No opponent line written: the main line, for comparison.
            let mut main = self.clone();
            main.variations.clear();
            main.opponent = None;
            left = reference(Some(main), &[], &self.title, 0);
        }
        let mut line = side.player_build(u8::from(left.is_some()), &variation_title(word, v));
        line.shared = self.shared_steps(&v.id);
        let mut bo = side.to_build_order();
        bo.players = match left {
            Some(r) => vec![r, line],
            None => vec![line],
        };
        bo.header.players = bo.players.iter().map(|p| p.player.clone()).collect();
        bo
    }

    /// The build order as a one-player game, for the viewer.
    pub fn to_build_order(&self) -> BuildOrder {
        let mut players = vec![self.player_build(0, if self.player.is_empty() { &self.title } else { &self.player })];
        if let Some(o) = &self.opponent {
            players.push(o.player_build(1, &o.player));
        }
        let last = players.iter().flat_map(|p| p.events.iter().map(|e| e.done_frame)).max().unwrap_or(0);
        let header = Header {
            engine: 1,
            frames: if self.length > 0 { self.length } else { last },
            start_time: 0,
            title: self.title.clone(),
            map_width: 0,
            map_height: 0,
            speed: 6,
            game_type: replay::header::game_type::ONE_ON_ONE,
            sub_type: 0,
            host: String::new(),
            map_name: self.map.clone(),
            players: players.iter().map(|p| p.player.clone()).collect(),
        };
        BuildOrder { format: Format::Scr121, header, players, skipped_blocks: 0, truncated: false }
    }

    /// This side's steps as the viewer's events of one player.
    fn player_build(&self, slot: u8, name: &str) -> PlayerBuild {
        let race = self.race();
        let worker = data::worker(race);
        let mut last_worker_done: Option<u32> = None;
        let events: Vec<Event> = self
            .steps
            .iter()
            .map(|s| {
                // A worker that starts right after the previous one was queued
                // when half of that one's time remained.
                let mut order_frame = s.frame;
                if s.item == Item::Unit(worker) && race != Race::Zerg {
                    let half = build_time(s.item, 0) / 2;
                    if let Some(done) = last_worker_done
                        && s.frame <= done + data::NEXT_IN_QUEUE_FRAMES + 2
                    {
                        order_frame = s.frame.saturating_sub(half);
                    }
                    last_worker_done = Some(s.frame + build_time(s.item, 0));
                }
                (s, order_frame)
            })
            .map(|(s, order_frame)| Event {
                frame: s.frame,
                order_frame,
                slot: 0,
                done_frame: s.frame + build_time(s.item, s.level),
                item: s.item,
                source: source_of(s.item, race),
                level: s.level,
                supply_x2: s.supply_x2,
                supply_cap_x2: s.cap_x2,
                status: s.status,
                end_frame: s.end_frame,
                note: s.note.clone(),
            })
            .collect();
        let player = Player {
            slot_index: slot,
            slot_id: slot as u16,
            id: slot,
            kind: player_type::HUMAN,
            race,
            team: 1 + slot,
            name: name.to_owned(),
            color: self.color,
        };
        PlayerBuild { player, events, left_frame: None, shared: 0, reference: false }
    }
}

/// Writes step lines: `time frame supply item [status] | note`.
fn write_steps(out: &mut String, steps: &[Step]) {
    for st in steps {
        let manual = if st.manual_supply { "*" } else { "" };
        let supply = format!("{}/{}{manual}", half(st.supply_x2), half(st.cap_x2));
        let mut line = format!("{:<7} {:<6} {:<7} {}", clock(st.frame), st.frame, supply, item_name(st.item, st.level));
        if let Some(a) = st.anchor {
            line += &format!(" {}", a.text());
        }
        if let Some(tag) = status_tag(st.status, st.end_frame) {
            line += &format!(" [{tag}]");
        }
        if !st.note.is_empty() {
            line += &format!("  | {}", escape_note(&st.note));
        }
        *out += line.trim_end();
        out.push('\n');
    }
}

/// Player colours as the file names them, in the game's palette order (see
/// `theme::player_color`).
/// The game's 16 player colours, in its order (`game/tminimap.pcx`).
pub const COLORS: [&str; 16] = [
    "red",
    "blue",
    "teal",
    "purple",
    "orange",
    "brown",
    "white",
    "yellow",
    "green",
    "pale-yellow",
    "tan",
    "azure",
    "pale-green",
    "bluish-grey",
    "light-yellow",
    "cyan",
];

pub fn color_name(index: u32) -> &'static str {
    COLORS.get(index as usize).copied().unwrap_or("")
}

pub fn color_from_name(name: &str) -> Option<u32> {
    COLORS.iter().position(|c| c.eq_ignore_ascii_case(name.trim())).map(|i| i as u32)
}

/// Generic name suggested for a player of a race: "Protoss X".
pub fn generic_player(race: Race) -> String {
    format!("{} X", race_name(race))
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

/// Supply cap (200), in half units.
const MAX_SUPPLY_X2: u16 = 400;

/// Change of supply used an order brings, in half units.
pub(crate) fn supply_delta(item: Item, race: Race) -> i32 {
    let supply = |id: u16| data::unit(id).map_or(0, |d| d.supply_x2 as i32);
    match item {
        // Morphs replace the units they come from.
        Item::Unit(103) => supply(103) - supply(38),
        Item::Unit(id @ (44 | 62)) => supply(id) - supply(43),
        Item::Unit(68) => supply(68) - 2 * supply(67),
        Item::Unit(63) => supply(63) - 2 * supply(61),
        Item::Unit(id) => supply(id),
        // A Drone becomes the building, except for the buildings that morph.
        Item::Building(_) if race == Race::Zerg && source_of(item, race) == Source::Build => -2,
        _ => 0,
    }
}

/// Reads a time written "m:ss" (seconds may have a fraction, "1:05.5"), or
/// "h:mm:ss", as a frame.
pub fn parse_clock(text: &str) -> Option<u32> {
    let mut secs = 0.0f64;
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.len() > 3 || parts.iter().any(|p| p.trim().is_empty()) {
        return None;
    }
    for (i, p) in parts.iter().enumerate() {
        let v: f64 = p.trim().parse().ok().filter(|v: &f64| *v >= 0.0)?;
        // Only the seconds may have a fraction, and they stay under a minute.
        if i + 1 < parts.len() && (v.fract() != 0.0 || (i > 0 && v >= 60.0)) {
            return None;
        }
        if i + 1 == parts.len() && parts.len() > 1 && v >= 60.0 {
            return None;
        }
        secs = secs * 60.0 + v;
    }
    // The first frame whose clock reads the time written: 0:15 is frame 358 (15.036 s), not 357 (14.994 s),
    // which `clock` would show as 0:14.
    let frames = secs * 1000.0 / replay::build_order::MS_PER_FRAME as f64;
    Some((frames - 1e-9).ceil().max(0.0) as u32)
}

/// "m:ss" of a frame.
pub fn clock(frame: u32) -> String {
    let s = frame_to_ms(frame) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// A supply in half units as the game shows it, with ".5" for an odd half
/// (a single zergling).
fn half(x2: u16) -> String {
    if x2.is_multiple_of(2) { (x2 / 2).to_string() } else { format!("{}.5", x2 / 2) }
}

/// A supply as "used/available", as the editor shows it.
pub fn supply_text(used_x2: u16, cap_x2: u16) -> String {
    format!("{}/{}", half(used_x2), half(cap_x2))
}

/// Reads a supply typed as "used/available" or just "used" (then the
/// available supply is `cap_x2`), in half units.
pub fn parse_supply(text: &str, cap_x2: u16) -> Option<(u16, u16)> {
    let text = text.replace(' ', "");
    let (used, cap) = match text.split_once('/') {
        Some((u, c)) => (parse_half(u)?, parse_half(c)?),
        None => (parse_half(&text)?, cap_x2),
    };
    (used <= MAX_SUPPLY_X2 && cap <= MAX_SUPPLY_X2).then_some((used, cap))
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
    let (supply, manual_supply) = match supply.strip_suffix('*') {
        Some(s) => (s, true),
        None => (supply, false),
    };
    let (used, cap) = supply.split_once('/').ok_or(Error::BadStep(n))?;
    let (supply_x2, cap_x2) = (parse_half(used).ok_or(Error::BadStep(n))?, parse_half(cap).ok_or(Error::BadStep(n))?);
    let mut rest = parts.collect::<Vec<_>>().join(" ");
    // What the step waits for: "Zergling @done(Spawning Pool)".
    let mut anchor = None;
    if let Some(at) = rest.find('@')
        && let Some(close) = rest[at..].find(')')
    {
        anchor = Some(Anchor::parse(&rest[at..at + close + 1]).ok_or(Error::BadStep(n))?);
        rest = format!("{} {}", &rest[..at], &rest[at + close + 1..]).trim().to_owned();
    }
    // The item, then what happened to it in brackets: "Nexus [lost 14520]".
    let (name, tag) = match rest.split_once('[') {
        Some((name, tag)) => (name.trim().to_owned(), Some(tag.trim_end().trim_end_matches(']').trim())),
        None => (rest.clone(), None),
    };
    if name.is_empty() {
        return Err(Error::BadStep(n));
    }
    let (item, level) = item_from_name(&name).ok_or_else(|| Error::UnknownItem(n, name.clone()))?;
    let (status, end_frame) = match tag {
        Some(tag) => parse_status_tag(tag).ok_or(Error::BadStep(n))?,
        None => (Status::Ok, None),
    };
    Ok(Step { frame, supply_x2, cap_x2, manual_supply, item, level, note, status, end_frame, anchor })
}

/// Reads a variation's section head: `variation 2.1 "vs 2 Gateway" from 4`.
/// Older files may leave the id out (`variation "vs 9 pool" from 4`): such a
/// variation leaves the main line and takes the next free number.
fn parse_variation_head(name: &str, known: &[Variation]) -> Option<Variation> {
    let rest = name.strip_prefix("variation ")?.trim();
    let (id, rest) = match rest.split_once('"') {
        Some((id, rest)) => (id.trim(), rest),
        None => return None,
    };
    let (title, tail) = rest.split_once('"')?;
    let from: usize = tail.trim().strip_prefix("from")?.trim().parse().ok()?;
    let id = if id.is_empty() {
        let used = |n: usize| known.iter().any(|v| v.id == n.to_string());
        (1..).find(|&n| !used(n)).unwrap_or(1).to_string()
    } else {
        id.to_owned()
    };
    Some(Variation { id, name: title.to_owned(), from, ..Default::default() })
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

/// Reads what [`status_tag`] writes.
fn parse_status_tag(tag: &str) -> Option<(Status, Option<u32>)> {
    let (word, frame) = match tag.rsplit_once(' ') {
        Some((w, f)) if f.chars().all(|c| c.is_ascii_digit()) => (w, Some(f.parse().ok()?)),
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

/// The full name of a variation: "Variation 1 (vs 9 Pool)".
pub fn variation_title(word: &str, v: &Variation) -> String {
    if v.name.is_empty() { format!("{word} {}", v.id) } else { format!("{word} {} ({})", v.id, v.name) }
}

/// Name of the scouting step in files ("Scout" is a Protoss unit).
pub const SCOUTING: &str = "Scouting";

/// Name of an item as written in the file: the game's English name, with the
/// level after an upgrade's ("Protoss Ground Weapons 2").
pub fn item_name(item: Item, level: u8) -> String {
    let name = match item {
        Item::Unit(id) | Item::Building(id) => data::unit(id).map_or("?", |d| d.name),
        Item::Tech(id) => data::tech(id).map_or("?", |d| d.name),
        Item::Upgrade(id) => data::upgrade(id).map_or("?", |d| d.name),
        Item::Scout => SCOUTING,
    };
    if matches!(item, Item::Upgrade(_)) && level > 0 { format!("{name} {level}") } else { name.to_owned() }
}

/// The item a name stands for (see [`item_name`]); letter case does not matter.
pub fn item_from_name(name: &str) -> Option<(Item, u8)> {
    let name = name.trim();
    if name.eq_ignore_ascii_case(SCOUTING) {
        return Some((Item::Scout, 0));
    }
    if let Some(d) = data::UNITS.iter().find(|d| d.name.eq_ignore_ascii_case(name)) {
        let item = if d.kind == Kind::Building { Item::Building(d.id) } else { Item::Unit(d.id) };
        return Some((item, 0));
    }
    if let Some(d) = data::TECHS.iter().find(|d| d.name.eq_ignore_ascii_case(name)) {
        return Some((Item::Tech(d.id), 0));
    }
    if let Some(d) = data::UPGRADES.iter().find(|d| d.name.eq_ignore_ascii_case(name)) {
        // Only 3-level upgrades have a level; without a number it is the first.
        return Some((Item::Upgrade(d.id), u8::from(d.max_level() > 1)));
    }
    let (base, level) = name.rsplit_once(' ')?;
    let level: u8 = level.parse().ok().filter(|l| (1..=3).contains(l))?;
    let d = data::UPGRADES.iter().find(|d| d.name.eq_ignore_ascii_case(base.trim()) && d.max_level() > 1)?;
    Some((Item::Upgrade(d.id), level))
}

/// Race an item belongs to.
fn item_race(item: Item) -> Option<Race> {
    match item {
        Item::Unit(id) | Item::Building(id) => data::unit(id).map(|d| d.race),
        Item::Tech(id) => data::tech(id).map(|d| d.race),
        Item::Upgrade(id) => data::upgrade(id).map(|d| d.race),
        Item::Scout => None,
    }
}

/// Production time of an item, in frames.
pub fn build_time(item: Item, level: u8) -> u32 {
    (match item {
        Item::Unit(id) | Item::Building(id) => return data::total_time(id),
        Item::Tech(id) => data::tech(id).map_or(0, |d| d.time),
        Item::Upgrade(id) => data::upgrade(id).map_or(0, |d| d.time_at(level)),
        Item::Scout => 0,
    }) as u32
}

/// The command that orders an item, as a replay would record it.
fn source_of(item: Item, race: Race) -> Source {
    // Lair, Hive, Greater Spire, Spore and Sunken Colony morph from a building.
    const BUILDING_MORPHS: [u16; 5] = [132, 133, 137, 144, 146];
    match item {
        Item::Tech(_) | Item::Upgrade(_) => Source::Research,
        Item::Scout => Source::Scout,
        Item::Building(id) if BUILDING_MORPHS.contains(&id) => Source::BuildingMorph,
        Item::Building(_) => Source::Build,
        // Archon and Dark Archon.
        Item::Unit(68 | 63) => Source::Merge,
        Item::Unit(_) if race == Race::Zerg => Source::UnitMorph,
        Item::Unit(_) => Source::Train,
    }
}

/// English name of a race, as written in the file.
pub(crate) fn race_name(r: Race) -> &'static str {
    match r {
        Race::Zerg => "Zerg",
        Race::Terran => "Terran",
        Race::Protoss => "Protoss",
        Race::Other(_) => "",
    }
}

pub fn race_from_name(s: &str) -> Option<Race> {
    match s.to_ascii_lowercase().as_str() {
        "zerg" | "z" => Some(Race::Zerg),
        "terran" | "t" => Some(Race::Terran),
        "protoss" | "p" => Some(Race::Protoss),
        _ => None,
    }
}

/// A value on one line: line breaks become `\n` and a backslash `\\`.
pub(crate) fn escape(v: &str) -> String {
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
pub(crate) fn unescape(v: &str) -> String {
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

    #[test]
    fn a_later_gateway_pushes_its_zealot() {
        let gate = data::total_time(160);
        let mut f = BoFile { race: Some(Race::Protoss), ..Default::default() };
        f.steps = vec![
            Step::new(1000, Item::Building(156), 0),
            Step::new(2000, Item::Building(160), 0),
            Step::new(2000 + gate + 50, Item::Unit(65), 0),
            Step::new(2100, Item::Building(156), 0),
        ];
        let (i, pushed) = f.move_step_pushing(1, 2200);
        assert_eq!(i, 2);
        assert_eq!(pushed, vec![(Item::Unit(65), 0, 2200 + gate + 50, 200)]);
        assert_eq!(f.steps.iter().map(|s| s.frame).collect::<Vec<_>>(), vec![1000, 2100, 2200, 2200 + gate + 50]);
        // Earlier: alone.
        let (_, pushed) = f.move_step_pushing(2, 2000);
        assert!(pushed.is_empty());
    }

    #[test]
    fn help_sections_round_trip() {
        let text = "BuildOrderStudio build-order 1\ntitle = X\nrace = Zerg\n\n[steps]\n0:00    0      4/9     Drone\n\n\
                    [help es]\n## Misión\n\nPresión temprana.\n\\[nota] entre corchetes\n  \\[sangrado]\n\n[help en]\n## Mission\n\n[future]\nkept\n";
        let f = BoFile::parse(text).unwrap();
        assert_eq!(f.help.len(), 2);
        assert_eq!(f.help_in("es"), Some("## Misión\n\nPresión temprana.\n[nota] entre corchetes\n  [sangrado]"));
        assert_eq!(f.help_in("en"), Some("## Mission"));
        let again = BoFile::parse(&f.to_text()).unwrap();
        assert_eq!(again, f);
        assert!(f.to_text().contains("\\[nota]"));
        assert!(f.to_text().contains("[future]\nkept"));
    }

    #[test]
    fn contributors() {
        let mut f =
            BoFile::parse("BuildOrderStudio build-order 1\ncontributor = Build Order Studio | first version | 2026-12-01\n\n[steps]\n")
                .unwrap();
        f.add_contributor(&Contributor {
            name: "Flash".into(),
            what: "timings | variation 2".into(),
            date: "2026-12-05".into(),
            link: String::new(),
        });
        let c = BoFile::parse(&f.to_text()).unwrap().contributors();
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].name, "Build Order Studio");
        assert_eq!(
            c[1],
            Contributor { name: "Flash".into(), what: "timings / variation 2".into(), date: "2026-12-05".into(), link: String::new() }
        );
        assert_eq!(Contributor::parse("A | b | 2026-01-01 | https://x.y").unwrap().link, "https://x.y");
        assert_eq!(Contributor::parse(" | x"), None);
    }

    fn sample() -> BoFile {
        let mut lost = Step::new(5000, Item::Building(154), 0);
        lost.status = Status::Lost;
        lost.end_frame = Some(9000);
        let mut manual = Step::new(6000, Item::Unit(64), 0);
        manual.supply_x2 = 40;
        manual.cap_x2 = 50;
        manual.manual_supply = true;
        BoFile {
            origin: Origin::Edited,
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
                Step { supply_x2: 16, cap_x2: 18, ..Step::new(1197, Item::Building(156), 0) },
                Step { supply_x2: 24, cap_x2: 34, note: "To the natural | fast".into(), ..Step::new(2941, Item::Unit(65), 0) },
                lost,
                manual,
                Step { supply_x2: 61, cap_x2: 100, ..Step::new(9000, Item::Upgrade(0), 2) },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn two_players_and_colours_round_trip() {
        let mut f = sample();
        f.color = Some(1);
        f.opponent = Some(Box::new(BoFile {
            player: "Zerg X".into(),
            race: Some(Race::Zerg),
            color: Some(0),
            steps: vec![Step { supply_x2: 8, cap_x2: 18, ..Step::new(300, Item::Unit(41), 0) }],
            ..Default::default()
        }));
        let text = f.to_text();
        assert!(text.contains(
            "color = blue
opponent = Zerg X
opponent-race = Zerg
opponent-color = red
"
        ));
        assert!(text.contains(
            "
[opponent-steps]
"
        ));
        let back = BoFile::parse(&text).unwrap();
        assert_eq!(back, f);
        assert_eq!(back.sides(), 2);
        assert_eq!(back.races_matchup(), "PvZ");
        let bo = back.to_build_order();
        assert_eq!(bo.players.len(), 2);
        assert_eq!(bo.players[1].player.color, Some(0));
    }

    #[test]
    fn round_trip() {
        let f = sample();
        let text = f.to_text();
        assert!(text.starts_with("BuildOrderStudio build-order 1\n"));
        assert!(text.contains("0:50    1197   8/9     Pylon\n"), "{text}");
        assert!(text.contains("30.5/50"), "{text}");
        assert!(text.contains("Nexus [lost 9000]\n"), "{text}");
        assert!(text.contains("20/25*"), "{text}");
        assert!(text.contains("origin = edited\n"), "{text}");
        assert_eq!(BoFile::parse(&text).unwrap(), f);
    }

    #[test]
    fn unknown_keys_and_sections_are_kept() {
        let text = "BuildOrderStudio build-order 1\ntitle = X\ncolour = red\n\n[steps]\n0:00 0 4/9 Probe\n\n[study-notes]\nkept as it is\n";
        let f = BoFile::parse(text).unwrap();
        assert_eq!(f.steps.len(), 1);
        let again = f.to_text();
        assert!(again.contains("colour = red\n"));
        assert!(again.contains("[study-notes]\nkept as it is\n"));
        assert_eq!(BoFile::parse(&again).unwrap(), f);
    }

    #[test]
    fn variations_and_anchors_round_trip() {
        let text = "BuildOrderStudio build-order 1\nrace = Zerg\n\n[steps]\n0:00 0 4/9 Drone\n0:50 1200 9/9 Spawning Pool\n1:40 2400 8/9 Zergling @done(Spawning Pool)\n\n\
[variation \"vs 9 pool\" from 3]\n1:00 1400 8/9 Drone\n\n\
[variation 1.1 \"Deeper\" from 2]\ntrigger = 1:30 | Two Gateways\n1:30 2100 9/9 Creep Colony @pct(50 Spawning Pool)\n\n\
[variation-opponent 1.1]\n1:20 1900 10/17 Gateway\n";
        let f = BoFile::parse(text).unwrap();
        assert_eq!(f.steps[2].anchor, Some(Anchor::Done(Item::Building(142), 0)));
        assert_eq!(f.variations.len(), 2);
        assert_eq!(f.variations[0].id, "1");
        let deep = &f.variations[1];
        assert_eq!((deep.parent(), deep.number(), deep.trigger_parts()), (Some("1"), "1", ("1:30", "Two Gateways")));
        assert_eq!(deep.opponent_steps.len(), 1);
        // 1.1 keeps step 1 of variation 1's line (Drone), then its own step.
        let line: Vec<Item> = f.line(Some("1.1")).iter().map(|s| s.item).collect();
        assert_eq!(line, [Item::Unit(41), Item::Building(143)]);
        assert_eq!(f.line(Some("1")).len(), 3);
        assert_eq!(f.branches_of(None).count(), 1);
        let back = BoFile::parse(&f.to_text()).unwrap();
        assert_eq!(back, f);
        assert_eq!(f.to_build_order_with(Some("1.1"), &|_| None, "Variation").players.len(), 2);
    }

    #[test]
    fn variation_opponent_by_id_round_trips() {
        let text = "BuildOrderStudio build-order 1
race = Protoss
matchup = PvZ

[steps]
0:00 0 4/9 Probe

[variation 1 \"vs 9 Pool\" from 1]
0:10 238 4/9 Pylon

[variation-opponent 1]
id = zvp-9-pool
";
        let f = BoFile::parse(text).unwrap();
        assert_eq!(f.variations[0].opponent_id, "zvp-9-pool");
        assert!(f.variations[0].opponent_steps.is_empty());
        let again = BoFile::parse(&f.to_text()).unwrap();
        assert_eq!(again.variations[0].opponent_id, "zvp-9-pool");
    }

    #[test]
    fn errors_name_the_line() {
        assert_eq!(BoFile::parse("hello"), Err(Error::NotBuildOrder));
        assert_eq!(BoFile::parse("BuildOrderStudio build-order 9"), Err(Error::NewerVersion(9)));
        assert_eq!(BoFile::parse("BuildOrderStudio build-order 1\n[steps]\n0:00 x 4/9 Probe"), Err(Error::BadStep(3)));
        assert_eq!(
            BoFile::parse("BuildOrderStudio build-order 1\n\n[steps]\n0:00 0 4/9 Banana"),
            Err(Error::UnknownItem(4, "Banana".into()))
        );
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
        for d in data::UPGRADES.iter().filter(|d| d.max_level() == 1) {
            assert_eq!(item_from_name(d.name), Some((Item::Upgrade(d.id), 0)), "{}", d.name);
        }
        for d in data::UPGRADES.iter().filter(|d| d.max_level() > 1) {
            for level in 1..=3 {
                assert_eq!(item_from_name(&item_name(Item::Upgrade(d.id), level)), Some((Item::Upgrade(d.id), level)), "{}", d.name);
            }
        }
    }

    #[test]
    fn replays_become_build_orders_and_back() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/corpus");
        let mut checked = 0;
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten().take(20) {
            let Ok(bytes) = std::fs::read(entry.path()) else { continue };
            let Ok(bo) = replay::parse(&bytes) else { continue };
            for i in 0..bo.players.len() {
                let f = BoFile::from_replay(&bo, i, "x.rep");
                let back = BoFile::parse(&f.to_text()).unwrap();
                assert_eq!(back, f);
                let doc = back.to_build_order();
                let all = &bo.players[i].events;
                assert_eq!(doc.players[0].events.len(), all.len());
                for (a, b) in doc.players[0].events.iter().zip(all) {
                    assert_eq!((a.frame, a.item, a.supply_x2), (b.frame, b.item, b.supply_x2));
                    assert!(a.level == b.level || b.level == 0);
                    assert_eq!((a.status, a.end_frame), (b.status, b.end_frame));
                    assert_eq!(a.source, b.source, "{:?}", a.item);
                }
                checked += 1;
            }
        }
        if checked == 0 {
            eprintln!("no replays in tests/corpus; skipped (see docs/CORPUS.md)");
        }
    }

    #[test]
    fn supply_is_worked_out_from_the_steps() {
        let mut f = BoFile { race: Some(Race::Protoss), ..Default::default() };
        for (frame, id) in [(66, 64), (1350, 156), (1500, 64), (2400, 64)] {
            let item = if id == 156 { Item::Building(id) } else { Item::Unit(id) };
            f.insert_step(Step::new(frame, item, 0));
        }
        f.recompute_supply();
        let got: Vec<(u16, u16)> = f.steps.iter().map(|s| (s.supply_x2 / 2, s.cap_x2 / 2)).collect();
        // The Pylon takes 450 frames: done at 1800.
        assert_eq!(got, [(4, 9), (5, 9), (5, 9), (6, 17)]);
        assert!(f.supply_warnings().is_empty());
        // A typed supply stays, the steps after it count from it, and it is
        // pointed out when it is not what the steps give.
        f.steps[2].supply_x2 = 14;
        f.steps[2].manual_supply = true;
        f.recompute_supply();
        assert_eq!((f.steps[2].supply_x2, f.steps[3].supply_x2), (14, 16));
        assert_eq!(f.supply_warnings(), [SupplyWarning { step: 2, supply_x2: 10, cap_x2: 18 }]);
        let i = f.move_step(3, 100);
        assert_eq!((i, f.steps[1].frame), (1, 100));
    }

    #[test]
    fn clocks_read_back() {
        assert_eq!(parse_clock("0:50"), Some(1191));
        assert_eq!(parse_clock(&clock(2941)), Some(2929));
        assert_eq!(parse_clock("1:05.5"), Some(1560));
        assert_eq!(parse_clock("90"), Some(2143));
        assert_eq!(parse_clock("1:75"), None);
        assert_eq!(parse_clock("a:00"), None);
        assert_eq!(parse_clock(""), None);
    }

    #[test]
    fn file_names_are_safe() {
        assert_eq!(file_name("a/b: c?"), "a_b_ c_.bo");
        assert_eq!(file_name("  "), "build order.bo");
        assert_eq!(default_name("Krasnov", "Apolo"), "Krasnov - Apolo");
        assert_eq!(default_name("Krasnov", ""), "Krasnov");
    }

    #[test]
    fn set_values_keeps_the_place() {
        let mut f = BoFile::parse(
            "BuildOrderStudio build-order 1
id = a
type = aggressive
era = both

[steps]
",
        )
        .unwrap();
        f.set_values("type", &["all-in"]);
        assert!(f.to_text().contains(
            "id = a
type = all-in
era = both
"
        ));
    }
}

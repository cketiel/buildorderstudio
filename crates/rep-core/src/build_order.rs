//! Build order extraction from the command stream, using heuristics.
//!
//! Commands record what the player asked for, and players often repeat orders
//! the game rejects (full queue, no larva, no supply, no resources). To flag
//! them, each player gets a lightweight model of:
//!
//! - production queues: each building trains its units one after another and
//!   accepts at most one waiting order;
//! - Zerg larvae: up to 3 per hatchery, a new one every 342 frames;
//! - supply: used and available, with providers counting once finished.
//!
//! Resources and deaths are not modelled, so supply is an estimate (exact in
//! the early game). No heuristic removes data: every event keeps its
//! [`Status`] and the user interface decides what to show.

use crate::commands::{Action, commands};
use crate::container::Format;
use crate::data::{self, Kind};
use crate::header::{Header, Player, Race, game_type, player_type};

/// Duration of one frame at Fastest speed, in milliseconds.
pub const MS_PER_FRAME: u32 = 42;

/// Window within which a building placement counts as repeated (about 10 s).
const BUILD_REPEAT_FRAMES: u32 = 240;
/// Extra time to cancel a building: the worker has to reach the site first.
const BUILD_TRAVEL_FRAMES: u32 = 600;
/// Larva spawn interval, in frames.
const LARVA_FRAMES: u32 = 342;
/// Maximum larvae per hatchery.
const MAX_LARVA: u32 = 3;
/// Supply cap (200), in half units.
const MAX_SUPPLY_X2: u16 = 400;
/// Terran add-ons, which have their own cancel command.
const ADDONS: [u16; 6] = [107, 108, 115, 117, 118, 120];

/// What an event produces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Unit(u16),
    Building(u16),
    Tech(u8),
    Upgrade(u8),
}

/// Command that produced the event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Build,
    Train,
    UnitMorph,
    BuildingMorph,
    Research,
    Merge,
}

/// Outcome the heuristics assign to an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Accepted order.
    Ok,
    /// Cancelled later by the player.
    Cancelled,
    /// The game would not have accepted it (full queue or no larva), or it
    /// repeats a placement or research already in progress.
    Rejected,
    /// Not enough supply available.
    SupplyBlocked,
    /// Inconsistent: another race's item, or a missing requirement.
    Impossible,
    /// A building that was gone later: the player placed the same building on
    /// the same spot afterwards, so it was destroyed (or cancelled without a
    /// cancel command, such as a worker killed on the way). Replays do not
    /// record deaths: `end_frame` is the latest moment it can have been lost.
    Lost,
}

/// One build order entry.
#[derive(Debug, Clone)]
pub struct Event {
    /// Frame of the order.
    pub frame: u32,
    /// Estimated completion frame (including the production queue for units).
    pub done_frame: u32,
    pub item: Item,
    pub source: Source,
    /// Upgrade level (1–3); 0 for everything else.
    pub level: u8,
    /// Supply used right before the order, in half units.
    pub supply_x2: u16,
    /// Supply available at that moment, in half units.
    pub supply_cap_x2: u16,
    pub status: Status,
    /// When the item stopped being there: the cancel command of a cancelled
    /// order, or the new placement that shows a building was lost.
    pub end_frame: Option<u32>,
}

impl Event {
    /// English name of the item.
    pub fn name(&self) -> &'static str {
        match self.item {
            Item::Unit(id) | Item::Building(id) => data::unit(id).map_or("?", |d| d.name),
            Item::Tech(id) => data::tech(id).map_or("?", |d| d.name),
            Item::Upgrade(id) => data::upgrade(id).map_or("?", |d| d.name),
        }
    }

    /// Supply used, in whole units (as the game shows it).
    pub fn supply(&self) -> u16 {
        self.supply_x2 / 2
    }

    /// Supply available, in whole units.
    pub fn supply_cap(&self) -> u16 {
        self.supply_cap_x2 / 2
    }
}

/// Build order of one player.
#[derive(Debug, Clone)]
pub struct PlayerBuild {
    pub player: Player,
    pub events: Vec<Event>,
    /// Frame the player left the game at, if recorded.
    pub left_frame: Option<u32>,
}

/// Build order of a whole replay.
#[derive(Debug, Clone)]
pub struct BuildOrder {
    pub format: Format,
    pub header: Header,
    /// Players with a build order (observers and idle slots are left out).
    pub players: Vec<PlayerBuild>,
    /// Command blocks that could not be decoded.
    pub skipped_blocks: u32,
    /// The command stream ends in the middle of a block.
    pub truncated: bool,
}

impl BuildOrder {
    /// Tells whether the game is a 1v1 (exactly two players with a build order).
    pub fn is_1v1(&self) -> bool {
        self.players.len() == 2
    }
}

/// Converts frames to game milliseconds (Fastest speed).
pub fn frame_to_ms(frame: u32) -> u64 {
    frame as u64 * MS_PER_FRAME as u64
}

/// Builds the build order of every player from the decoded header and the
/// raw command stream.
pub fn build(format: Format, header: Header, command_data: &[u8]) -> BuildOrder {
    let check_requirements = header.game_type != game_type::UMS;
    let mut states: Vec<State> = header.players.iter().map(|p| State::new(p.clone())).collect();
    let mut index = [u8::MAX; 256];
    for (i, p) in header.players.iter().enumerate() {
        if p.id != u8::MAX {
            index[p.id as usize] = i as u8;
        }
    }

    let mut iter = commands(command_data);
    for cmd in iter.by_ref() {
        let Some(action) = cmd.action() else { continue };
        let Some(st) = states.get_mut(index[cmd.player as usize] as usize) else { continue };
        st.apply(cmd.frame, action, check_requirements);
    }

    let mut all: Vec<PlayerBuild> = states.into_iter().map(State::finish).collect();
    if check_requirements {
        all.iter_mut().for_each(restore_needed);
    }
    let has_orders = |pb: &PlayerBuild| pb.events.iter().any(|e| e.status == Status::Ok);
    // Observers and slots without orders are left out. If fewer than two
    // players remain, humans without orders are brought back (very short games).
    let humans_without = all.iter().filter(|pb| !has_orders(pb) && pb.player.kind == player_type::HUMAN).count();
    let with = all.iter().filter(|pb| has_orders(pb)).count();
    let refill = 2usize.saturating_sub(with).min(humans_without);
    let mut taken = 0;
    let players: Vec<PlayerBuild> = all
        .into_iter()
        .filter(|pb| {
            has_orders(pb)
                || (pb.player.kind == player_type::HUMAN && taken < refill && {
                    taken += 1;
                    true
                })
        })
        .collect();
    BuildOrder { format, header, players, skipped_blocks: iter.skipped, truncated: iter.truncated }
}

/// Corrects the heuristics with the tech tree. Gives back buildings marked
/// as cancelled that later orders needed, and turns down morphs repeated. A
/// cancel command does not say what it cancels, so it is put on the last
/// matching order; when a later order could not have been given without that
/// building (research at an Armory that was "cancelled"), the cancel was for
/// something else and the building stays.
fn restore_needed(pb: &mut PlayerBuild) {
    for _ in 0..8 {
        let mut changed = false;
        for p in crate::tech::check(pb.player.race, &pb.events) {
            let crate::tech::Missing::Unit(need) = p.missing else { continue };
            let at = pb.events[p.event].frame;
            let found = (0..p.event).rev().find(|&k| {
                let e = &pb.events[k];
                e.status == Status::Cancelled
                    && e.done_frame <= at
                    && matches!(e.item, Item::Building(id) if crate::tech::counts_as(id, need))
            });
            if let Some(k) = found {
                pb.events[k].status = Status::Ok;
                pb.events[k].end_frame = None;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    // A morph with nothing left to morph from repeats one already given
    // (two clicks on the same Creep Colony): the game turned it down.
    for p in crate::tech::check(pb.player.race, &pb.events) {
        if let crate::tech::Missing::Source(..) = p.missing {
            pb.events[p.event].status = Status::Rejected;
        }
    }
}

// --- Per-player state ---------------------------------------------------------

/// A unit producer and the frame its queue becomes free.
#[derive(Clone, Copy)]
struct Producer {
    /// Building ID.
    building: u16,
    /// Frame the building finishes.
    ready_at: u32,
    /// Frame its queue becomes free.
    free_at: u32,
}

/// A Zerg hatchery and its larvae.
#[derive(Clone, Copy)]
struct Hatchery {
    ready_at: u32,
    larva: u32,
    /// Frame the next larva starts counting from.
    since: u32,
}

/// Model of one player's production while the commands are replayed.
struct State {
    player: Player,
    events: Vec<Event>,
    /// Placement position of each event, parallel to `events`.
    positions: Vec<Option<(u16, u16)>>,
    /// Producer index used by each train event, parallel to `events`.
    producer_of: Vec<Option<usize>>,
    producers: Vec<Producer>,
    hatcheries: Vec<Hatchery>,
    used_x2: u16,
    /// Supply from finished providers, in half units.
    cap_x2: u16,
    /// Providers under construction: (completion frame, supply, event index).
    pending_supply: Vec<(u32, u16, usize)>,
    /// Count of accepted buildings per ID (for requirements).
    built: [u16; 256],
    /// Research in progress: (item, completion frame).
    researching: Vec<(Item, u32)>,
    left_frame: Option<u32>,
}

impl State {
    fn new(player: Player) -> Self {
        let race = player.race;
        let mut st = State {
            player,
            events: Vec::new(),
            positions: Vec::new(),
            producer_of: Vec::new(),
            producers: Vec::new(),
            hatcheries: Vec::new(),
            used_x2: 8, // four workers
            cap_x2: data::start_supply_cap_x2(race),
            pending_supply: Vec::new(),
            built: [0; 256],
            researching: Vec::new(),
            left_frame: None,
        };
        // Starting main building.
        match race {
            Race::Terran => st.producers.push(Producer { building: 106, ready_at: 0, free_at: 0 }),
            Race::Protoss => st.producers.push(Producer { building: 154, ready_at: 0, free_at: 0 }),
            Race::Zerg => st.hatcheries.push(Hatchery { ready_at: 0, larva: MAX_LARVA, since: 0 }),
            Race::Other(_) => {}
        }
        st
    }

    /// Assigns upgrade levels and returns the finished build order.
    fn finish(mut self) -> PlayerBuild {
        let mut levels = [0u8; 64];
        for e in &mut self.events {
            if let Item::Upgrade(id) = e.item
                && e.status == Status::Ok
            {
                // Only 3-level upgrades get a number; levels 2 and 3 take longer.
                if let Some(d) = data::upgrade(id)
                    && d.cost_factor > 0
                {
                    let c = &mut levels[id as usize % 64];
                    *c = (*c + 1).min(3);
                    e.level = *c;
                    e.done_frame = e.frame + d.time_at(e.level) as u32;
                }
            }
        }
        PlayerBuild { player: self.player, events: self.events, left_frame: self.left_frame }
    }

    /// Supply available at `frame`, adding the providers that have finished.
    fn supply_cap_x2(&mut self, frame: u32) -> u16 {
        let mut i = 0;
        while i < self.pending_supply.len() {
            if self.pending_supply[i].0 <= frame {
                self.cap_x2 += self.pending_supply.swap_remove(i).1;
            } else {
                i += 1;
            }
        }
        self.cap_x2.min(MAX_SUPPLY_X2)
    }

    /// Applies one decoded command to the player's state.
    fn apply(&mut self, frame: u32, action: Action, check_requirements: bool) {
        let (item, source, pos) = match action {
            Action::Build { unit, x, y } => (Item::Building(unit), Source::Build, Some((x, y))),
            Action::Train(unit) => (Item::Unit(unit), Source::Train, None),
            Action::UnitMorph(unit) => (Item::Unit(unit), Source::UnitMorph, None),
            Action::BuildingMorph(unit) => (Item::Building(unit), Source::BuildingMorph, None),
            Action::MergeArchon => (Item::Unit(68), Source::Merge, None),
            Action::MergeDarkArchon => (Item::Unit(63), Source::Merge, None),
            Action::Tech(id) => (Item::Tech(id), Source::Research, None),
            Action::Upgrade(id) => (Item::Upgrade(id), Source::Research, None),
            Action::CancelTrain => return self.cancel(frame, |e| e.source == Source::Train, 0),
            Action::CancelMorph => {
                return self.cancel(frame, |e| matches!(e.source, Source::UnitMorph | Source::BuildingMorph), 0);
            }
            Action::CancelBuild => {
                return self.cancel(frame, |e| e.source == Source::Build && !is_addon(e.item), BUILD_TRAVEL_FRAMES);
            }
            Action::CancelAddon => return self.cancel(frame, |e| is_addon(e.item), BUILD_TRAVEL_FRAMES),
            Action::CancelTech => return self.cancel(frame, |e| matches!(e.item, Item::Tech(_)), 0),
            Action::CancelUpgrade => return self.cancel(frame, |e| matches!(e.item, Item::Upgrade(_)), 0),
            Action::LeaveGame(_) => {
                self.left_frame.get_or_insert(frame);
                return;
            }
            Action::Land { .. } | Action::LiftOff => return,
        };

        // Only known items of the kind the command expects.
        let (time, race, unit_data) = match item {
            Item::Unit(id) | Item::Building(id) => {
                let Some(d) = data::unit(id) else { return };
                let want = if matches!(item, Item::Unit(_)) { Kind::Unit } else { Kind::Building };
                if d.kind != want {
                    return;
                }
                (d.time as u32, d.race, Some(d))
            }
            Item::Tech(id) => match data::tech(id) {
                Some(d) => (d.time as u32, d.race, None),
                None => return,
            },
            Item::Upgrade(id) => match data::upgrade(id) {
                Some(d) => (d.time as u32, d.race, None),
                None => return,
            },
        };

        let mut ev = Event {
            frame,
            done_frame: frame + time,
            item,
            source,
            level: 0,
            supply_x2: self.used_x2,
            supply_cap_x2: self.supply_cap_x2(frame),
            status: Status::Ok,
            end_frame: None,
        };
        let mut producer = None;

        let own_race = matches!(self.player.race, Race::Other(_)) || race == self.player.race;
        if !own_race || (check_requirements && !self.requirement_met(item)) {
            ev.status = Status::Impossible;
        } else {
            let d = unit_data;
            let needs_x2 = d.map_or(0, |d| self.supply_delta_x2(d.id, source));
            if needs_x2 > 0 && self.used_x2 + needs_x2 > ev.supply_cap_x2 {
                ev.status = Status::SupplyBlocked;
            } else {
                match source {
                    Source::Train => match self.take_producer(frame, item, time) {
                        Some((i, done)) => {
                            producer = Some(i);
                            ev.done_frame = done;
                        }
                        None => ev.status = Status::Rejected,
                    },
                    Source::UnitMorph if from_larva(item) => {
                        if !self.take_larva(frame) {
                            ev.status = Status::Rejected;
                        }
                    }
                    Source::Build => {
                        self.mark_repeated_placement(frame, item, pos);
                        self.mark_lost(frame, item, pos);
                    }
                    Source::Research => {
                        self.researching.retain(|(_, done)| frame < *done);
                        if self.researching.iter().any(|(it, _)| *it == item) {
                            ev.status = Status::Rejected;
                        }
                    }
                    _ => {}
                }
            }
            if ev.status == Status::Ok {
                self.used_x2 = (self.used_x2 + needs_x2).saturating_sub(self.supply_freed_x2(item, source));
                self.add_producer(item, ev.done_frame);
                if let Some(d) = d.filter(|d| d.provides_x2 > 0) {
                    self.pending_supply.push((ev.done_frame, d.provides_x2, self.events.len()));
                }
                match item {
                    Item::Building(id) => self.built[id as usize % 256] += 1,
                    Item::Tech(_) | Item::Upgrade(_) => self.researching.push((item, ev.done_frame)),
                    Item::Unit(_) => {}
                }
            }
        }

        self.events.push(ev);
        self.positions.push(pos);
        self.producer_of.push(producer);
    }

    /// Supply the order takes, in half units.
    fn supply_delta_x2(&self, id: u16, source: Source) -> u16 {
        let Some(d) = data::unit(id) else { return 0 };
        match source {
            Source::Train => d.supply_x2,
            Source::UnitMorph => match id {
                103 => d.supply_x2 - 2, // lurker: morphs from a hydralisk
                44 | 62 => 0,           // guardian, devourer: morph from a mutalisk
                _ => d.supply_x2,
            },
            _ => 0,
        }
    }

    /// Supply freed when a Zerg drone turns into the building.
    fn supply_freed_x2(&self, item: Item, source: Source) -> u16 {
        match (item, source) {
            (Item::Building(_), Source::Build) if self.player.race == Race::Zerg => 2,
            _ => 0,
        }
    }

    /// Tells whether the item's required building exists.
    fn requirement_met(&self, item: Item) -> bool {
        let requires = match item {
            Item::Unit(id) | Item::Building(id) => data::unit(id).map_or(0, |d| d.requires),
            _ => 0,
        };
        requires == 0 || self.built[requires as usize % 256] > 0
    }

    /// Takes a free producer for the unit (or one with a single order queued).
    fn take_producer(&mut self, frame: u32, item: Item, time: u32) -> Option<(usize, u32)> {
        let Item::Unit(id) = item else { return None };
        let building = producer_of(id)?;
        let (i, p) = self
            .producers
            .iter_mut()
            .enumerate()
            .filter(|(_, p)| p.building == building && p.ready_at <= frame)
            .min_by_key(|(_, p)| p.free_at)?;
        // At most one full unit ahead in the queue.
        if p.free_at > frame + time {
            return None;
        }
        let done = p.free_at.max(frame) + time;
        p.free_at = done;
        Some((i, done))
    }

    /// Takes a larva from the hatchery that has the most, if any.
    fn take_larva(&mut self, frame: u32) -> bool {
        let mut best: Option<&mut Hatchery> = None;
        for h in self.hatcheries.iter_mut().filter(|h| h.ready_at <= frame) {
            if h.larva < MAX_LARVA {
                let born = (frame - h.since.max(h.ready_at)) / LARVA_FRAMES;
                h.larva = (h.larva + born).min(MAX_LARVA);
                h.since = if h.larva == MAX_LARVA { frame } else { h.since.max(h.ready_at) + born * LARVA_FRAMES };
            }
            if h.larva > 0 && best.as_ref().is_none_or(|b| h.larva > b.larva) {
                best = Some(h);
            }
        }
        match best {
            Some(h) => {
                if h.larva == MAX_LARVA {
                    h.since = frame;
                }
                h.larva -= 1;
                true
            }
            None => false,
        }
    }

    /// Registers new producers and hatcheries, available once finished.
    fn add_producer(&mut self, item: Item, done: u32) {
        let Item::Building(id) = item else { return };
        match id {
            131 => self.hatcheries.push(Hatchery { ready_at: done, larva: 1, since: done }),
            106 | 111 | 113 | 114 | 154 | 155 | 160 | 167 => self.producers.push(Producer { building: id, ready_at: done, free_at: done }),
            _ => {}
        }
    }

    /// Placement retried on the same spot: only the latest one is kept.
    fn mark_repeated_placement(&mut self, frame: u32, item: Item, pos: Option<(u16, u16)>) {
        let Some((x, y)) = pos else { return };
        for i in (0..self.events.len()).rev() {
            let e = &self.events[i];
            if frame - e.frame > BUILD_REPEAT_FRAMES {
                break;
            }
            if e.status == Status::Ok
                && e.item == item
                && e.source == Source::Build
                && self.positions[i].is_some_and(|(px, py)| px.abs_diff(x) <= 1 && py.abs_diff(y) <= 1)
            {
                self.revert(i);
                self.events[i].status = Status::Rejected;
            }
        }
    }

    /// A building placed again on the spot of an older one of the same kind:
    /// the older one was gone by then.
    fn mark_lost(&mut self, frame: u32, item: Item, pos: Option<(u16, u16)>) {
        let Some((x, y)) = pos else { return };
        for i in 0..self.events.len() {
            let e = &self.events[i];
            if e.status == Status::Ok
                && e.item == item
                && e.source == Source::Build
                && frame - e.frame > BUILD_REPEAT_FRAMES
                && self.positions[i].is_some_and(|(px, py)| px.abs_diff(x) <= 1 && py.abs_diff(y) <= 1)
            {
                self.events[i].status = Status::Lost;
                self.events[i].end_frame = Some(frame);
            }
        }
    }

    /// Cancels the latest accepted order that matches `pred` and is still in progress.
    fn cancel(&mut self, frame: u32, pred: impl Fn(&Event) -> bool, margin: u32) {
        if let Some(i) = (0..self.events.len()).rev().find(|&i| {
            let e = &self.events[i];
            e.status == Status::Ok && pred(e) && frame <= e.done_frame + margin
        }) {
            self.revert(i);
            self.events[i].status = Status::Cancelled;
            self.events[i].end_frame = Some(frame);
        }
    }

    /// Undoes the effects of an accepted event (supply, queue, producer).
    fn revert(&mut self, i: usize) {
        let e = self.events[i].clone();
        if let Item::Unit(id) | Item::Building(id) = e.item {
            self.used_x2 = (self.used_x2 + self.supply_freed_x2(e.item, e.source)).saturating_sub(self.supply_delta_x2(id, e.source));
        }
        if let Some(p) = self.producer_of[i] {
            let time = e.done_frame.saturating_sub(e.frame).min(
                data::unit(match e.item {
                    Item::Unit(id) => id,
                    _ => 0,
                })
                .map_or(0, |d| d.time as u32),
            );
            let p = &mut self.producers[p];
            p.free_at = p.free_at.saturating_sub(time);
        }
        // Supply provider: if it already finished, take it off the available supply.
        if let Some(k) = self.pending_supply.iter().position(|p| p.2 == i) {
            self.pending_supply.swap_remove(k);
        } else if let Item::Unit(id) | Item::Building(id) = e.item
            && let Some(d) = data::unit(id).filter(|d| d.provides_x2 > 0)
        {
            self.cap_x2 = self.cap_x2.saturating_sub(d.provides_x2);
        }
        match e.item {
            Item::Tech(_) | Item::Upgrade(_) => {
                if let Some(k) = self.researching.iter().position(|r| *r == (e.item, e.done_frame)) {
                    self.researching.swap_remove(k);
                }
            }
            Item::Building(id) => self.built[id as usize % 256] = self.built[id as usize % 256].saturating_sub(1),
            Item::Unit(_) => {}
        }
        if let Item::Building(id) = e.item {
            // The producer this building would have added will never exist.
            if let Some(k) = self.producers.iter().rposition(|p| p.building == id && p.ready_at == e.done_frame) {
                self.producers[k].ready_at = u32::MAX;
            }
            if id == 131
                && let Some(k) = self.hatcheries.iter().rposition(|h| h.ready_at == e.done_frame)
            {
                self.hatcheries[k].ready_at = u32::MAX;
            }
        }
    }
}

// --- Helpers ---------------------------------------------------------------------

/// Tells whether the item is a Terran add-on.
fn is_addon(item: Item) -> bool {
    matches!(item, Item::Building(id) if ADDONS.contains(&id))
}

/// Zerg units that morph from a larva.
fn from_larva(item: Item) -> bool {
    matches!(item, Item::Unit(id) if !matches!(id, 44 | 62 | 103))
}

/// Building that trains each Terran or Protoss unit.
fn producer_of(unit: u16) -> Option<u16> {
    Some(match unit {
        7 => 106,                    // SCV: Command Center
        0 | 1 | 32 | 34 => 111,      // Barracks
        2 | 3 | 5 => 113,            // Factory
        8 | 9 | 11 | 12 | 58 => 114, // Starport
        64 => 154,                   // Probe: Nexus
        61 | 65 | 66 | 67 => 160,    // Gateway
        69 | 83 | 84 => 155,         // Robotics Facility
        60 | 70 | 71 | 72 => 167,    // Stargate
        _ => return None,
    })
}

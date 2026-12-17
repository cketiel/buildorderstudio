//! Build order extraction from the command stream, using heuristics.
//!
//! Commands record what the player asked for, and players often repeat orders
//! the game rejects (full queue, no larva, no supply, no resources). To flag
//! them, each player gets a lightweight model of:
//!
//! - production queues: each building trains one unit at a time and holds
//!   five orders in all (the one in production and four waiting); an order
//!   enters with its minerals and gas, paid on entering;
//! - Zerg larvae: up to 3 per hatchery, a new one every 342 frames;
//! - supply: used and available, with providers counting once finished;
//! - an estimated economy: minerals and gas from the workers mining (see
//!   [`Economy`]), so an order the player could not pay is turned down.
//!
//! Each event is placed when production really starts; `order_frame` keeps
//! the click (a queued unit waits for the one ahead, a worker walks to the
//! building site). See `docs/PRODUCTION-QUEUES.md`.
//!
//! Mining and deaths are estimated, not simulated: the times are estimates
//! (close in the early game) until our own game engine simulator exists. No
//! heuristic removes data: every event keeps its [`Status`] and the user
//! interface decides what to show.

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
pub const LARVA_FRAMES: u32 = 342;
/// Maximum larvae per hatchery.
pub const MAX_LARVA: u32 = 3;
/// Supply cap (200), in half units.
const MAX_SUPPLY_X2: u16 = 400;
/// Terran add-ons, which have their own cancel command.
const ADDONS: [u16; 6] = [107, 108, 115, 117, 118, 120];
/// Orders a building's production queue holds: the one in production and
/// four waiting.
const QUEUE_SLOTS: usize = 5;
/// Time from the click to the start of a building: the walk of a nearby
/// worker, 0.8 s by convention (`docs/PRODUCTION-QUEUES.md`).
const BUILD_WALK_FRAMES: u32 = 19;
/// Walk of a Probe from the main base to the natural expansion: about 8 s (it leaves at 0:38 and arrives at
/// 0:46 in a Forge FE). Used for a building placed at least a quarter of the map away from the base.
const NATURAL_WALK_FRAMES: u32 = 8 * 1000 / MS_PER_FRAME;
/// How long before a far Build command a move toward its site counts as the worker sent ahead.
const SENT_AHEAD_FRAMES: u32 = 30 * 1000 / MS_PER_FRAME;
/// A move ends this close to the site, in pixels, to count as the worker sent there.
const SENT_AHEAD_RADIUS: u32 = 320;
/// Minerals (or gas) a worker gathers per frame, on average, and the frames
/// before a worker's first trip pays (it walks to the minerals and back).
/// Estimates calibrated on pro replays (the sixth Probe ordered at 0:14.8,
/// the seventh queued at 0:24.8 in Krasnov - El_Probe - 3.rep); to be
/// replaced by our own game engine simulator.
const GATHER_PER_FRAME: f64 = 0.042;
const FIRST_TRIP_FRAMES: u32 = 50;
/// Workers per mineral patch that mine at full rate, and patches per base.
const FULL_RATE_PER_PATCH: u32 = 2;
const PATCHES_PER_BASE: u32 = 8;
/// Workers a refinery takes.
const GAS_WORKERS: u32 = 3;
/// Share of a building's cost given back when it is cancelled.
const BUILDING_REFUND: f64 = 0.75;

/// What an event produces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Unit(u16),
    Building(u16),
    Tech(u8),
    Upgrade(u8),
    /// A worker sent to scout: no cost, no supply, no card of its own kind.
    Scout,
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
    /// A worker sent to scout (selections and a far right click).
    Scout,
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
    /// Not enough minerals or gas (by the estimated economy).
    NoResources,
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
    /// Frame production starts: the step's moment.
    pub frame: u32,
    /// Frame of the click: earlier than `frame` when the unit waited in a
    /// production queue, or the worker walked to the building site.
    pub order_frame: u32,
    /// Producer (1-based, per player) that trains the unit; 0 = none.
    pub slot: u16,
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
    /// The author's note on the step, for build orders written by hand; empty in a replay.
    pub note: String,
}

impl Event {
    /// English name of the item.
    pub fn name(&self) -> &'static str {
        match self.item {
            Item::Unit(id) | Item::Building(id) => data::unit(id).map_or("?", |d| d.name),
            Item::Tech(id) => data::tech(id).map_or("?", |d| d.name),
            Item::Upgrade(id) => data::upgrade(id).map_or("?", |d| d.name),
            // "Scout" is a Protoss unit: the step is named for what it does.
            Item::Scout => "Scouting",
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
    /// Events before this index are the steps a variation shares with the
    /// line it leaves (0: none).
    pub shared: usize,
    /// A line shown for reference (the opponent's, from the database): not edited.
    pub reference: bool,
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

    // The moves of each player's workers, to time a building placed far from the base.
    let near = crate::scout::natural_distance(header.map_width, header.map_height);
    let mut moves: Vec<crate::scout::Scouting> = header.players.iter().map(|p| crate::scout::Scouting::new(p.race == Race::Zerg)).collect();
    let mut iter = commands(command_data);
    for cmd in iter.by_ref() {
        let i = index[cmd.player as usize] as usize;
        if let Some(m) = moves.get_mut(i) {
            m.feed(&cmd, u32::MAX);
        }
        let Some(action) = cmd.action() else { continue };
        let Some(st) = states.get_mut(i) else { continue };
        let walk = match (action, moves.get(i)) {
            (Action::Build { x, y, .. }, Some(m)) => build_walk(m, cmd.frame, (x, y), near),
            _ => BUILD_WALK_FRAMES,
        };
        st.apply(cmd.frame, action, check_requirements, walk);
    }

    let mut all: Vec<PlayerBuild> = states.into_iter().map(State::finish).collect();
    if check_requirements {
        all.iter_mut().for_each(restore_needed);
    }
    let (skipped, truncated) = (iter.skipped, iter.truncated);
    assemble(format, header, command_data, all, skipped, truncated)
}

/// Frames from a Build command to the start of construction. Near the base, the walk of a nearby worker
/// (0.8 s). At the natural expansion or further, the walk from the main base (about 8 s), counted from the
/// move that sent the worker toward the site if there was one: a worker sent ahead and given the command on
/// arrival starts at once.
fn build_walk(m: &crate::scout::Scouting, frame: u32, tile: (u16, u16), near: u32) -> u32 {
    let site = (tile.0 as u32 * 32 + 16, tile.1 as u32 * 32 + 16);
    let dist = |a: (u32, u32), b: (u32, u32)| (a.0.abs_diff(b.0).pow(2) + a.1.abs_diff(b.1).pow(2)).isqrt();
    let Some(base) = m.base().map(|(x, y)| (x as u32, y as u32)) else { return BUILD_WALK_FRAMES };
    if dist(site, base) < near {
        return BUILD_WALK_FRAMES;
    }
    let sent = m
        .moves
        .iter()
        .rev()
        .take_while(|mv| mv.0 + SENT_AHEAD_FRAMES >= frame)
        .find(|mv| mv.0 <= frame && dist((mv.1 as u32, mv.2 as u32), site) <= SENT_AHEAD_RADIUS);
    match sent {
        Some(&(at, _, _)) => (at + NATURAL_WALK_FRAMES).saturating_sub(frame).max(BUILD_WALK_FRAMES),
        None => NATURAL_WALK_FRAMES,
    }
}

/// Finishes a build order from each player's events: adds the scouting step and leaves out observers and
/// slots without orders. Shared by the model above and by the game simulator.
pub fn assemble(
    format: Format,
    header: Header,
    command_data: &[u8],
    mut all: Vec<PlayerBuild>,
    skipped_blocks: u32,
    truncated: bool,
) -> BuildOrder {
    let far = crate::scout::far_distance(header.map_width, header.map_height);
    let mut index = [u8::MAX; 256];
    for (i, p) in header.players.iter().enumerate() {
        if p.id != u8::MAX {
            index[p.id as usize] = i as u8;
        }
    }
    let mut scouting: Vec<crate::scout::Scouting> =
        header.players.iter().map(|p| crate::scout::Scouting::new(p.race == crate::header::Race::Zerg)).collect();
    for cmd in commands(command_data) {
        if let Some(sc) = scouting.get_mut(index[cmd.player as usize] as usize) {
            sc.feed(&cmd, far);
        }
    }
    for pb in all.iter_mut() {
        let at = header.players.iter().position(|h| h.slot_index == pb.player.slot_index && h.id == pb.player.id);
        for &frame in at.map(|i| scouting[i].found.as_slice()).unwrap_or_default() {
            add_scout(pb, frame);
        }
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
    BuildOrder { format, header, players, skipped_blocks, truncated }
}

/// Puts a scouting step among the events, by time, with the supply of the
/// moment (it takes none).
fn add_scout(pb: &mut PlayerBuild, frame: u32) {
    let at = pb.events.iter().position(|e| e.frame > frame).unwrap_or(pb.events.len());
    let before = pb.events[..at].iter().rev().find(|e| e.status == Status::Ok);
    let (supply_x2, supply_cap_x2) = before.map_or((8, 18), |e| {
        let made = match e.item {
            Item::Unit(id) => data::unit(id).map_or(0, |d| d.supply_x2),
            _ => 0,
        };
        (e.supply_x2 + made, e.supply_cap_x2)
    });
    pb.events.insert(
        at,
        Event {
            frame,
            order_frame: frame,
            slot: 0,
            done_frame: frame,
            item: Item::Scout,
            source: Source::Scout,
            level: 0,
            supply_x2,
            supply_cap_x2,
            status: Status::Ok,
            end_frame: None,
            note: String::new(),
        },
    );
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
#[derive(Clone)]
struct Producer {
    /// Building ID.
    building: u16,
    /// Frame the building finishes.
    ready_at: u32,
    /// Frame its queue becomes free.
    free_at: u32,
    /// Completion frames of the orders in its queue.
    queue: Vec<u32>,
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
    economy: Economy,
    /// Minerals and gas paid by each event, parallel to `events`.
    paid: Vec<(u16, u16)>,
    /// Research levels ordered so far, per upgrade.
    levels: [u8; 64],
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
            economy: Economy::new(),
            paid: Vec::new(),
            levels: [0; 64],
        };
        // Starting main building.
        match race {
            Race::Terran => st.producers.push(Producer { building: 106, ready_at: 0, free_at: 0, queue: Vec::new() }),
            Race::Protoss => st.producers.push(Producer { building: 154, ready_at: 0, free_at: 0, queue: Vec::new() }),
            Race::Zerg => st.hatcheries.push(Hatchery { ready_at: 0, larva: MAX_LARVA, since: 0 }),
            Race::Other(_) => {}
        }
        st
    }

    /// Assigns upgrade levels and returns the finished build order.
    fn finish(mut self) -> PlayerBuild {
        // Steps in the order production started (a stable sort keeps the
        // order of the clicks for the same moment).
        self.events.sort_by_key(|e| e.frame);
        PlayerBuild { player: self.player, events: self.events, left_frame: self.left_frame, shared: 0, reference: false }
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

    /// Supply available at `frame` (a later moment), without moving the
    /// providers that finish by then.
    fn cap_at(&self, frame: u32) -> u16 {
        let pending: u16 = self.pending_supply.iter().filter(|p| p.0 <= frame).map(|p| p.1).sum();
        (self.cap_x2 + pending).min(MAX_SUPPLY_X2)
    }

    /// Applies one decoded command to the player's state.
    fn apply(&mut self, frame: u32, action: Action, check_requirements: bool, walk: u32) {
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
                // The production time and what follows it: a unit leaving, a warp-in (PRD-CST-006/007).
                (data::total_time(id), d.race, Some(d))
            }
            Item::Scout => return,
            Item::Tech(id) => match data::tech(id) {
                Some(d) => (d.time as u32, d.race, None),
                None => return,
            },
            Item::Upgrade(id) => match data::upgrade(id) {
                Some(d) => (d.time as u32, d.race, None),
                None => return,
            },
        };

        // Upgrade level: only 3-level upgrades get a number; levels 2 and 3
        // cost more and take longer.
        let mut level = 0;
        let mut time = time;
        if let Item::Upgrade(id) = item
            && let Some(d) = data::upgrade(id).filter(|d| d.max_level() > 1)
        {
            level = (self.levels[id as usize % 64] + 1).min(3);
            time = d.time_at(level) as u32;
        }
        let cost = cost_of(item, level);
        // A building starts when the worker reaches the site (add-ons and
        // morphs are made by the building itself).
        let start = if source == Source::Build && !is_addon(item) { frame + walk } else { frame };
        let mut ev = Event {
            frame: start,
            order_frame: frame,
            slot: 0,
            done_frame: start + time,
            item,
            source,
            level,
            supply_x2: self.used_x2,
            supply_cap_x2: self.supply_cap_x2(frame),
            status: Status::Ok,
            end_frame: None,
            note: String::new(),
        };
        let mut producer = None;
        let mut paid = (0, 0);

        let own_race = matches!(self.player.race, Race::Other(_)) || race == self.player.race;
        if own_race && check_requirements && !self.requirement_met(item, level, frame) {
            self.prove_requirements(item, level, frame);
            self.prove_tech(item, level, frame);
        }
        if !own_race || (check_requirements && !self.requirement_met(item, level, frame)) {
            ev.status = Status::Impossible;
        } else {
            let d = unit_data;
            let needs_x2 = d.map_or(0, |d| self.supply_delta_x2(d.id, source));
            // A queued unit needs supply only when its turn comes; the first
            // of the queue needs it now.
            let queued = source == Source::Train && self.queue_busy(frame, item);
            if needs_x2 > 0 && !queued && self.used_x2 + needs_x2 > ev.supply_cap_x2 {
                ev.status = Status::SupplyBlocked;
            } else if !self.economy.can_pay(start, cost) {
                ev.status = Status::NoResources;
            } else {
                match source {
                    Source::Train => match self.take_producer(frame, item, time) {
                        Some((i, begin, done)) => {
                            // Its turn comes at `begin`; without supply then,
                            // the building waits for the next provider.
                            let fits = |cap: u16| self.used_x2 + needs_x2 <= cap;
                            let start = if needs_x2 == 0 || fits(self.cap_at(begin)) {
                                Some(begin)
                            } else {
                                let mut later: Vec<u32> = self.pending_supply.iter().map(|p| p.0).filter(|&f| f > begin).collect();
                                later.sort_unstable();
                                later.into_iter().find(|&f| fits(self.cap_at(f)))
                            };
                            match start {
                                Some(start) => {
                                    let done = done + (start - begin);
                                    let p = &mut self.producers[i];
                                    p.free_at = done + data::NEXT_IN_QUEUE_FRAMES;
                                    if let Some(last) = p.queue.last_mut() {
                                        *last = done;
                                    }
                                    producer = Some(i);
                                    ev.slot = i as u16 + 1;
                                    ev.frame = start;
                                    ev.done_frame = done;
                                    ev.supply_cap_x2 = self.cap_at(start);
                                }
                                None => {
                                    let p = &mut self.producers[i];
                                    p.free_at = begin;
                                    p.queue.pop();
                                    ev.status = Status::SupplyBlocked;
                                }
                            }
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
                        // The same research twice, or every building that
                        // researches it already busy: the click did nothing.
                        let race = self.player.race;
                        let busy = crate::tech::producer(race, item, level).is_some_and(|p| {
                            let free = self.finished(p, frame);
                            let taken = self
                                .researching
                                .iter()
                                .filter(|(it, _)| {
                                    crate::tech::producer(race, *it, 1).is_some_and(|q| crate::tech::counts_as(q, p) || q == p)
                                })
                                .count();
                            taken >= free
                        });
                        if busy || self.researching.iter().any(|(it, _)| *it == item) {
                            ev.status = Status::Rejected;
                        }
                    }
                    _ => {}
                }
            }
            if ev.status == Status::Ok {
                self.economy.pay(start, cost);
                paid = cost;
                if let Item::Upgrade(id) = item {
                    self.levels[id as usize % 64] = level;
                }
                self.economy.on_accepted(item, source, ev.frame, ev.done_frame);
                self.used_x2 = (self.used_x2 + needs_x2).saturating_sub(self.supply_freed_x2(item, source));
                self.add_producer(item, ev.done_frame);
                if let Some(d) = d.filter(|d| d.provides_x2 > 0) {
                    self.pending_supply.push((ev.done_frame, d.provides_x2, self.events.len()));
                }
                match item {
                    Item::Building(id) => self.built[id as usize % 256] += 1,
                    Item::Tech(_) | Item::Upgrade(_) => self.researching.push((item, ev.done_frame)),
                    Item::Unit(_) | Item::Scout => {}
                }
            }
        }

        self.events.push(ev);
        self.positions.push(pos);
        self.producer_of.push(producer);
        self.paid.push(paid);
    }

    /// Tells whether every producer of the unit is busy at `frame`: the
    /// order would wait in a queue.
    fn queue_busy(&self, frame: u32, item: Item) -> bool {
        let Item::Unit(id) = item else { return false };
        let Some(building) = producer_of(id) else { return false };
        self.producers.iter().filter(|p| p.building == building && p.ready_at <= frame).all(|p| p.free_at > frame)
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

    /// A command that needs something finished proves that it was made: the
    /// game would not have offered it otherwise. The latest attempt at what
    /// it needs that could be finished by then, turned down only by the
    /// estimate of the economy or supply, or taken as cancelled (a cancel
    /// meant for something else), went through after all.
    fn prove_requirements(&mut self, item: Item, level: u8, frame: u32) {
        let r = crate::tech::rule(item, level);
        for &need in r.requires {
            if self.finished(need, frame) > 0 {
                continue;
            }
            // The latest attempt that could be finished by then, counting
            // from the click (the walk to the site may have been shorter).
            let k = (0..self.events.len()).rev().find(|&k| {
                let e = &self.events[k];
                matches!(e.status, Status::Ok | Status::NoResources | Status::SupplyBlocked | Status::Cancelled)
                    && e.done_frame - e.frame + e.order_frame <= frame
                    && matches!(e.item, Item::Building(id) | Item::Unit(id) if crate::tech::counts_as(id, need))
            });
            let Some(k) = k else { continue };
            {
                let e = &mut self.events[k];
                if e.done_frame > frame {
                    let shift = e.done_frame - frame;
                    e.frame -= shift;
                    e.done_frame -= shift;
                }
                if e.status == Status::Ok {
                    continue;
                }
            }
            // What the cancel took back is given again.
            self.events[k].status = Status::Ok;
            self.events[k].end_frame = None;
            let (it, done) = (self.events[k].item, self.events[k].done_frame);
            self.add_producer(it, done);
            if let Item::Building(id) | Item::Unit(id) = it {
                if let Some(d) = data::unit(id).filter(|d| d.provides_x2 > 0) {
                    self.pending_supply.push((done, d.provides_x2, k));
                }
                if matches!(it, Item::Building(_)) {
                    self.built[id as usize % 256] += 1;
                }
            }
        }
    }

    /// [`Self::prove_requirements`] for a tech: a Lurker proves Lurker Aspect.
    fn prove_tech(&mut self, item: Item, level: u8, frame: u32) {
        let Some(t) = crate::tech::rule(item, level).tech else { return };
        let done = |e: &Event| e.item == Item::Tech(t) && e.done_frame <= frame;
        if self.events.iter().any(|e| e.status == Status::Ok && done(e)) {
            return;
        }
        let k = (0..self.events.len()).rev().find(|&k| {
            matches!(self.events[k].status, Status::NoResources | Status::Cancelled | Status::Rejected) && done(&self.events[k])
        });
        if let Some(k) = k {
            self.events[k].status = Status::Ok;
            self.events[k].end_frame = None;
        }
    }

    /// How many of a building (or what it became) are finished at `frame`,
    /// the town hall the player starts with included.
    fn finished(&self, kind: u16, frame: u32) -> usize {
        let start = usize::from(matches!((self.player.race, kind), (Race::Protoss, 154) | (Race::Terran, 106) | (Race::Zerg, 131)));
        start
            + self
                .events
                .iter()
                .filter(|e| matches!(e.status, Status::Ok | Status::Lost) && e.done_frame <= frame)
                .filter(|e| e.status == Status::Ok || e.end_frame.is_none_or(|end| frame < end))
                .filter(|e| matches!(e.item, Item::Building(id) | Item::Unit(id) if crate::tech::counts_as(id, kind)))
                .count()
    }

    /// Tells whether what the item needs is finished at `frame` (the game
    /// refuses the command otherwise): its buildings, its tech, the
    /// previous level of an upgrade.
    fn requirement_met(&self, item: Item, level: u8, frame: u32) -> bool {
        let r = crate::tech::rule(item, level);
        let done = |it: Item, lv: u8| {
            self.events.iter().any(|e| e.status == Status::Ok && e.item == it && (lv == 0 || e.level == lv) && e.done_frame <= frame)
        };
        r.requires.iter().all(|&need| self.finished(need, frame) > 0)
            && r.tech.is_none_or(|t| done(Item::Tech(t), 0))
            && match item {
                Item::Upgrade(id) if level > 1 => done(Item::Upgrade(id), level - 1),
                _ => true,
            }
    }

    /// Puts the unit in the queue of the producer that frees up first, if
    /// one has room. Returns the producer, and when production starts and
    /// ends.
    fn take_producer(&mut self, frame: u32, item: Item, time: u32) -> Option<(usize, u32, u32)> {
        let Item::Unit(id) = item else { return None };
        let building = producer_of(id)?;
        let (i, p) = self
            .producers
            .iter_mut()
            .enumerate()
            .filter(|(_, p)| p.building == building && p.ready_at <= frame)
            .filter(|(_, p)| p.queue.iter().filter(|&&d| d > frame).count() < QUEUE_SLOTS)
            .min_by_key(|(_, p)| p.free_at)?;
        let begin = p.free_at.max(frame);
        let done = begin + time;
        // The next order starts the frame after this one completes.
        p.free_at = done + data::NEXT_IN_QUEUE_FRAMES;
        p.queue.retain(|&d| d > frame);
        p.queue.push(done);
        Some((i, begin, done))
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
            106 | 111 | 113 | 114 | 154 | 155 | 160 | 167 => {
                self.producers.push(Producer { building: id, ready_at: done, free_at: done, queue: Vec::new() })
            }
            _ => {}
        }
    }

    /// Placement retried on the same spot: only the latest one is kept.
    fn mark_repeated_placement(&mut self, frame: u32, item: Item, pos: Option<(u16, u16)>) {
        let Some((x, y)) = pos else { return };
        for i in (0..self.events.len()).rev() {
            let e = &self.events[i];
            if frame.saturating_sub(e.order_frame) > BUILD_REPEAT_FRAMES {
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
                && frame.saturating_sub(e.order_frame) > BUILD_REPEAT_FRAMES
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
        // Money back: all of it for a unit or research, part of it for a
        // building already started.
        let (m, g) = std::mem::take(&mut self.paid[i]);
        let share = if matches!(e.item, Item::Building(_)) && e.source != Source::BuildingMorph { BUILDING_REFUND } else { 1.0 };
        self.economy.refund(m as f64 * share, g as f64 * share);
        self.economy.on_reverted(e.item, e.source, e.frame, e.done_frame);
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
            if let Some(k) = p.queue.iter().position(|&d| d == e.done_frame) {
                p.queue.remove(k);
            }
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
            Item::Unit(_) | Item::Scout => {}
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

// --- Estimated economy ---------------------------------------------------------

/// Minerals and gas of a player, estimated from the workers mining.
///
/// Every worker gathers [`GATHER_PER_FRAME`] on average; past two workers a
/// patch (eight patches a base) the extra ones gather half as much, and
/// each finished refinery takes three workers to gas. Deaths, scouting and
/// distance mining are not known: an estimate, until our own game engine
/// simulator replaces it.
#[derive(Clone)]
struct Economy {
    minerals: f64,
    gas: f64,
    /// Frame the amounts are counted up to.
    at: u32,
    /// Changes in workers, bases and refineries: (frame, kind, +1 or -1).
    changes: Vec<(u32, Change, i32)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Change {
    Worker,
    Base,
    Refinery,
}

impl Economy {
    fn new() -> Self {
        // Four workers, a base and 50 minerals.
        Economy { minerals: 50.0, gas: 0.0, at: 0, changes: vec![(FIRST_TRIP_FRAMES, Change::Worker, 4), (0, Change::Base, 1)] }
    }

    /// Minerals and gas gathered per frame at `frame`.
    fn rates(&self, frame: u32) -> (f64, f64) {
        let (mut workers, mut bases, mut refineries) = (0i32, 0i32, 0i32);
        for &(f, kind, d) in &self.changes {
            if f <= frame {
                match kind {
                    Change::Worker => workers += d,
                    Change::Base => bases += d,
                    Change::Refinery => refineries += d,
                }
            }
        }
        let workers = workers.max(0) as u32;
        let gas_workers = (refineries.max(0) as u32 * GAS_WORKERS).min(workers);
        let miners = workers - gas_workers;
        let full = bases.max(0) as u32 * PATCHES_PER_BASE * FULL_RATE_PER_PATCH;
        let extra = miners.saturating_sub(full).min(bases.max(0) as u32 * PATCHES_PER_BASE);
        let mining = miners.min(full) as f64 + extra as f64 * 0.5;
        (mining * GATHER_PER_FRAME, gas_workers as f64 * GATHER_PER_FRAME)
    }

    /// Minerals and gas at `frame` (later than or equal to `at`).
    fn amounts_at(&self, frame: u32) -> (f64, f64) {
        let mut stops: Vec<u32> = self.changes.iter().map(|c| c.0).filter(|&f| f > self.at && f < frame).collect();
        stops.sort_unstable();
        stops.push(frame);
        let (mut m, mut g, mut from) = (self.minerals, self.gas, self.at);
        for to in stops {
            if to <= from {
                continue;
            }
            let (rm, rg) = self.rates(from);
            m += rm * (to - from) as f64;
            g += rg * (to - from) as f64;
            from = to;
        }
        (m, g)
    }

    fn can_pay(&self, frame: u32, (m, g): (u16, u16)) -> bool {
        let (have_m, have_g) = self.amounts_at(frame.max(self.at));
        have_m + 1e-6 >= m as f64 && have_g + 1e-6 >= g as f64
    }

    fn pay(&mut self, frame: u32, (m, g): (u16, u16)) {
        let frame = frame.max(self.at);
        (self.minerals, self.gas) = self.amounts_at(frame);
        self.at = frame;
        self.minerals -= m as f64;
        self.gas -= g as f64;
    }

    fn refund(&mut self, m: f64, g: f64) {
        self.minerals += m;
        self.gas += g;
    }

    /// What an accepted order changes: a worker once trained, a Drone
    /// taken by its building, a base or a refinery once finished.
    fn on_accepted(&mut self, item: Item, source: Source, start: u32, done: u32) {
        for c in changes_of(item, source, start, done) {
            self.changes.push(c);
        }
    }

    fn on_reverted(&mut self, item: Item, source: Source, start: u32, done: u32) {
        for c in changes_of(item, source, start, done) {
            if let Some(k) = self.changes.iter().position(|x| *x == c) {
                self.changes.swap_remove(k);
            }
        }
    }
}

/// Economy changes an order brings.
fn changes_of(item: Item, source: Source, start: u32, done: u32) -> Vec<(u32, Change, i32)> {
    let mut out = Vec::new();
    match item {
        Item::Unit(7 | 41 | 64) => out.push((done + FIRST_TRIP_FRAMES, Change::Worker, 1)),
        Item::Building(id) => {
            if source == Source::Build && data::unit(id).is_some_and(|d| d.race == Race::Zerg) {
                out.push((start, Change::Worker, -1));
            }
            match id {
                106 | 131 | 154 if source == Source::Build => out.push((done, Change::Base, 1)),
                110 | 149 | 157 => out.push((done, Change::Refinery, 1)),
                _ => {}
            }
        }
        _ => {}
    }
    out
}

/// Minerals and gas an order costs. A Zerg building's Drone is not counted
/// (it was paid as a unit).
fn cost_of(item: Item, level: u8) -> (u16, u16) {
    match item {
        Item::Unit(id) | Item::Building(id) => data::unit(id).map_or((0, 0), |d| (d.minerals, d.gas)),
        Item::Tech(id) => data::tech(id).map_or((0, 0), |d| (d.cost, d.cost)),
        Item::Upgrade(id) => data::upgrade(id).map_or((0, 0), |d| (d.cost_at(level.max(1)), d.gas_at(level.max(1)))),
        Item::Scout => (0, 0),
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

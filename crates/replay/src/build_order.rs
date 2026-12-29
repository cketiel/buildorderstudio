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
//!   `economy::Economy`), so an order the player could not pay is turned down.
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
use crate::data;
use crate::header::{Header, Player, Race, game_type, player_type};
use crate::ids::{TechType, UnitType, UpgradeType};
use crate::position::{Position, TilePosition};
use crate::scout::{Scouting, far_distance, natural_distance};
use crate::tech::{Missing, check, counts_as};

mod economy;
mod model;
mod rally;
mod sites;

use model::State;
use rally::Rallies;
pub use sites::{Site, center, sites, start_hall, tile_of};

/// Duration of one frame at Fastest speed, in milliseconds.
pub const MS_PER_FRAME: u32 = 42;

/// Larva spawn interval, in frames.
pub const LARVA_FRAMES: u32 = 342;
/// Maximum larvae per hatchery.
pub const MAX_LARVA: u32 = 3;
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

/// Supply used at the start, in half units: four workers.
const START_SUPPLY_X2: u16 = 8;

/// What an event produces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Item {
    /// A unit.
    Unit(UnitType),
    /// A building.
    Building(UnitType),
    /// A tech.
    Tech(TechType),
    /// A level of an upgrade.
    Upgrade(UpgradeType),
    /// A worker sent to scout: no cost, no supply, no card of its own kind.
    Scout,
}

/// Command that produced the event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// A building placed by a worker, or an add-on.
    Build,
    /// A unit trained by a building.
    Train,
    /// A Zerg unit, from a larva or another unit.
    UnitMorph,
    /// A Zerg building, from another one.
    BuildingMorph,
    /// A tech or an upgrade.
    Research,
    /// Two templars merged.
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
    /// What it produces.
    pub item: Item,
    /// Command that gave it.
    pub source: Source,
    /// Upgrade level (1–3); 0 for everything else.
    pub level: u8,
    /// Supply used right before the order, in half units.
    pub supply_x2: u16,
    /// Supply available at that moment, in half units.
    pub supply_cap_x2: u16,
    /// What became of the order.
    pub status: Status,
    /// When the item stopped being there: the cancel command of a cancelled
    /// order, or the new placement that shows a building was lost.
    pub end_frame: Option<u32>,
    /// The author's note on the step, for build orders written by hand; empty in a replay.
    pub note: String,
    /// Where a building was placed (its top left tile), when it is known; not for morphs, which stay where they
    /// were (see [`sites`]).
    pub tile: Option<TilePosition>,
    /// Where a unit goes when it is made: the rally point of its building, when it has one and it is known.
    pub rally: Option<Position>,
}

impl Event {
    /// An accepted order given, started and finished at `frame`, with no supply yet: the fields to change
    /// are set from here.
    pub fn new(frame: u32, item: Item, source: Source) -> Self {
        Event {
            frame,
            order_frame: frame,
            slot: 0,
            done_frame: frame,
            item,
            source,
            level: 0,
            supply_x2: 0,
            supply_cap_x2: 0,
            status: Status::Ok,
            end_frame: None,
            note: String::new(),
            tile: None,
            rally: None,
        }
    }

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

/// A Terran building lifted off or landed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flight {
    /// Frame of the order.
    pub frame: u32,
    /// What was ordered.
    pub action: FlightAction,
}

/// What a [`Flight`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlightAction {
    /// The building whose middle is there lifts off.
    LiftOff {
        /// Its middle.
        at: Position,
    },
    /// A building of a kind lands.
    Land {
        /// The kind.
        building: UnitType,
        /// Its top left tile.
        tile: TilePosition,
    },
}

/// Build order of one player.
#[derive(Debug, Clone)]
pub struct PlayerBuild {
    /// The player.
    pub player: Player,
    /// Its orders, in time order.
    pub events: Vec<Event>,
    /// Its buildings lifted off and landed, in time order.
    pub flights: Vec<Flight>,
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
    /// Replay family.
    pub format: Format,
    /// Game and players.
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
    u64::from(frame) * u64::from(MS_PER_FRAME)
}

/// Finds the player each command belongs to.
struct PlayerIndex([Option<usize>; 256]);

impl PlayerIndex {
    fn new(header: &Header) -> Self {
        let mut index = [None; 256];
        for (i, p) in header.players.iter().enumerate() {
            // 255 marks the slots that give no commands.
            if p.id != u8::MAX {
                index[usize::from(p.id)] = Some(i);
            }
        }
        PlayerIndex(index)
    }

    /// Position in the header of the player with this command id.
    fn of(&self, id: u8) -> Option<usize> {
        self.0[usize::from(id)]
    }
}

/// Builds the build order of every player from the decoded header and the
/// raw command stream.
pub fn build(format: Format, header: Header, command_data: &[u8]) -> BuildOrder {
    let check_requirements = header.game_type != game_type::UMS;
    let mut states: Vec<State> = header.players.iter().map(|p| State::new(p.clone())).collect();
    let index = PlayerIndex::new(&header);

    // The moves of each player's workers, to time a building placed far from the base.
    let near = natural_distance(header.map_width, header.map_height);
    let mut moves: Vec<Scouting> = header.players.iter().map(|p| Scouting::new(p.race == Race::Zerg)).collect();
    let mut rallies: Vec<Rallies> = header.players.iter().map(|_| Rallies::default()).collect();
    let mut iter = commands(command_data);
    for cmd in iter.by_ref() {
        let Some(i) = index.of(cmd.player) else { continue };
        moves[i].feed(&cmd, u32::MAX);
        let maker = rallies[i].feed(&cmd);
        let Some(action) = cmd.action() else { continue };
        let walk = match action {
            Action::Build { tile, .. } => build_walk(&moves[i], cmd.frame, tile, near),
            _ => BUILD_WALK_FRAMES,
        };
        states[i].apply(cmd.frame, action, check_requirements, walk);
        states[i].made_by(maker);
    }

    let mut all: Vec<PlayerBuild> = states.into_iter().zip(&rallies).map(|(state, rallies)| state.finish(rallies)).collect();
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
fn build_walk(m: &Scouting, frame: u32, tile: TilePosition, near: u32) -> u32 {
    let site: Position = tile.center();
    if m.base().is_none_or(|base| site.is_within(base, near)) {
        return BUILD_WALK_FRAMES;
    }
    let sent = m
        .moves
        .iter()
        .rev()
        .take_while(|mv| mv.frame + SENT_AHEAD_FRAMES >= frame)
        .find(|mv| mv.frame <= frame && mv.target.is_within(site, SENT_AHEAD_RADIUS + 1));
    match sent {
        Some(sent) => (sent.frame + NATURAL_WALK_FRAMES).saturating_sub(frame).max(BUILD_WALK_FRAMES),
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
    let scouting = scouting(&header, command_data);
    for pb in &mut all {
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

/// Follows the scouts of every player of the header, in its order: where each base is, when the scouts
/// left and where each one was sent.
pub fn scouting(header: &Header, command_data: &[u8]) -> Vec<Scouting> {
    let far = far_distance(header.map_width, header.map_height);
    let index = PlayerIndex::new(header);
    let mut scouting: Vec<Scouting> = header.players.iter().map(|p| Scouting::new(p.race == Race::Zerg)).collect();
    for cmd in commands(command_data) {
        if let Some(i) = index.of(cmd.player) {
            scouting[i].feed(&cmd, far);
        }
    }
    scouting
}

/// Puts a scouting step among the events, by time, with the supply of the
/// moment (it takes none).
fn add_scout(pb: &mut PlayerBuild, frame: u32) {
    let at = pb.events.iter().position(|e| e.frame > frame).unwrap_or(pb.events.len());
    let before = pb.events[..at].iter().rev().find(|e| e.status == Status::Ok);
    let (supply_x2, supply_cap_x2) = before.map_or((START_SUPPLY_X2, data::start_supply_cap_x2(Race::Protoss)), |e| {
        let made = match e.item {
            Item::Unit(id) => data::unit(id).map_or(0, |d| d.supply_x2),
            _ => 0,
        };
        (e.supply_x2 + made, e.supply_cap_x2)
    });
    pb.events.insert(at, Event { supply_x2, supply_cap_x2, ..Event::new(frame, Item::Scout, Source::Scout) });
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
        for p in check(pb.player.race, &pb.events) {
            let Missing::Unit(need) = p.missing else { continue };
            let at = pb.events[p.event].frame;
            let found = (0..p.event).rev().find(|&k| {
                let e = &pb.events[k];
                e.status == Status::Cancelled && e.done_frame <= at && matches!(e.item, Item::Building(id) if counts_as(id, need))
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
    for p in check(pb.player.race, &pb.events) {
        if let Missing::Source(..) = p.missing {
            pb.events[p.event].status = Status::Rejected;
        }
    }
}

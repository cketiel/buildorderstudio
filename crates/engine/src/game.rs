//! The frame loop.
//!
//! Phase order of a frame: commands, construction arrivals, production and research, eggs and buildings,
//! larvae, income.

use std::collections::{BTreeMap, HashMap, VecDeque};

use replay::build_order::{Item, Source, Status};
use replay::commands::{Action, RawCommand};
use replay::header::{Header, Race, game_type};
use replay::position::{Position, TilePosition};

use crate::Precision;
use crate::economy::{Economy, RateEconomy};
use crate::gather::GatherEconomy;
use crate::map::Map;
use crate::rng::Rng;
use crate::select::{Selection, SelectionCommand, TagResolver};
use crate::slots::Place;
use crate::world::{PlayerId, UnitId, World};

mod cancel;
mod orders;
mod setup;
mod systems;

/// Larvae a hatchery holds (LRV-GEN-002).
const MAX_LARVAE: usize = 3;
/// Frames before the place of a unit removed without dying comes back (MDL-WLD-021a). A cancelled building
/// is taken as such; its death animation is *to be checked*.
const REMOVAL_DELAY: u32 = 1;
/// Supply of a Drone, in half units.
const DRONE_SUPPLY_X2: u16 = 2;

/// One build order entry: an order given by a player and what became of it.
#[derive(Debug, Clone)]
pub struct Entry {
    /// Player that gave it.
    pub owner: PlayerId,
    /// What it produces.
    pub item: Item,
    /// Command that gave it.
    pub source: Source,
    /// Upgrade level (1–3); 0 otherwise.
    pub level: u8,
    /// Frame of the command.
    pub order_frame: u32,
    /// Frame production or construction started.
    pub start: Option<u32>,
    /// Frame it finished, or will finish.
    pub done: Option<u32>,
    /// What became of it.
    pub status: Status,
    /// Frame of the cancel command, or of the order that replaced it.
    pub end_frame: Option<u32>,
    /// Supply used when the command was given, in half units.
    pub supply_x2: u16,
    /// Supply provided when the command was given, in half units.
    pub supply_cap_x2: u16,
    /// The producer (1-based, per player); 0 = none.
    pub slot: u16,
    /// How far its times can be trusted.
    pub precision: Precision,
}

/// Identifies an entry of a [`Game`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EntryId(usize);

/// A command waiting for its frame.
#[derive(Debug)]
struct Pending {
    frame: u32,
    owner: PlayerId,
    command: Command,
}

#[derive(Debug)]
enum Command {
    Select(SelectionCommand),
    Act(Action),
    /// Cancel an order of a production queue.
    CancelTrain {
        slot: u8,
    },
}

impl Command {
    /// `None` for the commands the engine does not use.
    fn read(command: &RawCommand) -> Option<Self> {
        if let Some(selection) = SelectionCommand::read(command) {
            return Some(Command::Select(selection));
        }
        match command.action()? {
            Action::CancelTrain => Some(Command::CancelTrain { slot: command.payload.first().copied().unwrap_or(0) }),
            action => Some(Command::Act(action)),
        }
    }
}

/// A Terran or Protoss building's production: orders waiting, the one in production first.
#[derive(Debug, Default)]
struct Queue {
    orders: VecDeque<EntryId>,
    current: Option<Production>,
}

/// A unit in production.
#[derive(Debug, Clone, Copy)]
struct Production {
    unit: UnitId,
    done: u32,
}

/// Research in a building.
#[derive(Debug, Clone, Copy)]
struct Research {
    entry: EntryId,
    done: u32,
}

/// A building that will be started when its worker arrives.
#[derive(Debug)]
struct Site {
    entry: EntryId,
    /// `None` for an add-on.
    worker: Option<UnitId>,
    arrival: u32,
    /// Top left tile of the building.
    tile: TilePosition,
}

/// A geyser of the map.
#[derive(Debug, Clone, Copy)]
struct Geyser {
    position: Position,
    /// Its place in the unit table.
    place: Place,
}

/// A unit proven dead by replay tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Death {
    /// The unit.
    pub unit: UnitId,
    /// Frame of the proof.
    pub frame: u32,
}

/// A replay being played.
pub struct Game {
    frame: u32,
    world: World,
    rng: Rng,
    entries: Vec<Entry>,
    /// Whether requirements are checked (not in use-map-settings games).
    check_requirements: bool,
    economy: Box<dyn Economy>,
    queues: BTreeMap<UnitId, Queue>,
    research: HashMap<UnitId, Research>,
    /// The entry that made a unit being built or morphed.
    made_by: HashMap<UnitId, EntryId>,
    /// Larva checks left until each hatchery's next Larva.
    larva_timers: HashMap<UnitId, u8>,
    sites: Vec<Site>,
    /// Of each player, by [`PlayerId::index`].
    selections: Vec<Selection>,
    tags: TagResolver,
    geysers: Vec<Geyser>,
    deaths: Vec<Death>,
    /// Number of each producing building among its player's.
    producer_numbers: HashMap<UnitId, u16>,
    /// The player of each command-stream id.
    players_by_id: HashMap<u8, PlayerId>,
    pending: VecDeque<Pending>,
}

impl Game {
    /// A game at frame 0 with each player's starting units (ECO-STA-001), on `map` (the replay's CHK), with a
    /// unit table of `unit_limit` places.
    pub fn new(header: &Header, map: &[u8], unit_limit: u32) -> Game {
        let map = Map::parse(map);
        let mut game = Game {
            frame: 0,
            world: World::new(unit_limit),
            rng: Rng::new(header.start_time),
            entries: Vec::new(),
            check_requirements: header.game_type != game_type::UMS,
            economy: if map.starts.is_empty() { Box::new(RateEconomy::default()) } else { Box::new(GatherEconomy::new(map.clone())) },
            queues: BTreeMap::new(),
            research: HashMap::new(),
            made_by: HashMap::new(),
            larva_timers: HashMap::new(),
            sites: Vec::new(),
            selections: Vec::new(),
            tags: TagResolver::default(),
            geysers: Vec::new(),
            deaths: Vec::new(),
            producer_numbers: HashMap::new(),
            players_by_id: HashMap::new(),
            pending: VecDeque::new(),
        };
        game.set_up(header, &map);
        game
    }

    /// The frame that will be played next.
    pub fn frame(&self) -> u32 {
        self.frame
    }

    /// Players and units as they are now.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// The game's random numbers, as they are now.
    pub fn rng(&self) -> &Rng {
        &self.rng
    }

    /// Every order given so far, in order.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Units proven dead so far.
    pub fn deaths(&self) -> &[Death] {
        &self.deaths
    }

    /// Player of a command-stream player id.
    pub fn player_of(&self, id: u8) -> Option<PlayerId> {
        self.players_by_id.get(&id).copied()
    }

    /// Queues a replay command; it is applied when the game reaches its frame.
    pub fn feed(&mut self, command: &RawCommand) {
        if let Some(owner) = self.player_of(command.player)
            && let Some(read) = Command::read(command)
        {
            self.pending.push_back(Pending { frame: command.frame, owner, command: read });
        }
    }

    /// Plays every frame up to `frame`, included.
    pub fn run_to(&mut self, frame: u32) {
        while self.frame <= frame {
            self.step();
        }
    }

    /// Plays one frame.
    pub fn step(&mut self) {
        while self.pending.front().is_some_and(|c| c.frame <= self.frame)
            && let Some(Pending { owner, command, .. }) = self.pending.pop_front()
        {
            match command {
                Command::Select(selection) => self.selections[owner.index()].apply(selection),
                Command::Act(action) => self.apply(owner, action),
                Command::CancelTrain { slot } => self.cancel_train(owner, slot),
            }
        }
        self.world.slots.step(self.frame);
        self.arrive_at_sites();
        self.produce();
        self.finish_research();
        self.complete();
        self.spawn_larvae();
        self.economy.step(&mut self.world, self.frame);
        self.frame += 1;
    }

    fn entry(&mut self, id: EntryId) -> &mut Entry {
        &mut self.entries[id.0]
    }

    /// An entry whose making starts now.
    fn start(&mut self, id: EntryId, done: u32) {
        let frame = self.frame;
        let entry = self.entry(id);
        entry.start = Some(frame);
        entry.done = Some(done);
    }

    fn cancel_entry(&mut self, id: EntryId) {
        let frame = self.frame;
        let entry = self.entry(id);
        entry.status = Status::Cancelled;
        entry.end_frame = Some(frame);
    }

    fn is_race(&self, owner: PlayerId, race: Race) -> bool {
        self.world[owner].race == race
    }
}

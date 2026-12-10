//! The frame loop and the systems that run in it.
//!
//! Phase order of a frame: commands, construction arrivals, production and research, eggs and buildings,
//! larvae, income.

use std::collections::{HashMap, VecDeque};

use replay::build_order::{Item, Source, Status};
use replay::commands::{Action, RawCommand};
use replay::data::{self, Kind};
use replay::header::{Header, Race};

use crate::economy::{Economy, RateEconomy};
use crate::gather::GatherEconomy;
use crate::map::Map;
use crate::rng::Rng;
use crate::select::{self, Selection, Tags};
use crate::world::{Player, Unit, UnitId, UnitState, World};
use crate::{Approximation, Precision};

/// Orders a Terran or Protoss building holds (PRD-QUE-001).
const QUEUE_SLOTS: usize = 5;
/// Larvae a hatchery holds (LRV-GEN-002).
const MAX_LARVAE: usize = 3;
/// Frames between two larva checks of a hatchery: one order cycle (LRV-GEN-001).
const ORDER_CYCLE: u32 = 9;
/// Larva timer after a spawn (LRV-GEN-001).
const LARVA_TIMER: u8 = 37;
/// Frames from a Build command to the start of construction. Players usually send the worker ahead, so the
/// delay barely depends on the distance; the walk is not simulated until unit tags are exact (A2).
const WORKER_WALK: u32 = 19;
/// Frames before the place of a unit removed without dying comes back (MDL-WLD-021a). A cancelled building
/// is taken as such; its death animation is *to be checked*.
const REMOVAL_DELAY: u32 = 1;
/// Cancel train slot meaning "the last order" (PRD-CAN-001).
const LAST_SLOT: u8 = 254;

const LARVA: u16 = 35;
const EGG: u16 = 36;
const DRONE: u16 = 41;

/// One build order entry: an order given by a player and what became of it.
#[derive(Debug, Clone)]
pub struct Entry {
    pub owner: usize,
    pub item: Item,
    pub source: Source,
    /// Upgrade level (1–3); 0 otherwise.
    pub level: u8,
    /// Frame of the command.
    pub order_frame: u32,
    /// Frame production or construction started.
    pub start: Option<u32>,
    /// Frame it finished, or will finish.
    pub done: Option<u32>,
    pub status: Status,
    /// Frame of the cancel command, or of the order that replaced it.
    pub end_frame: Option<u32>,
    /// Supply used and provided when the command was given, in half units.
    pub supply_x2: u16,
    pub cap_x2: u16,
    /// The producer (1-based, per player); 0 = none.
    pub slot: u16,
    pub precision: Precision,
}

/// A command waiting for its frame.
#[derive(Debug)]
enum Pending {
    Select(u8, Vec<u8>),
    Act(Action, u8),
}

/// A Terran or Protoss building's production: entries waiting, and the unit in production.
#[derive(Debug, Default)]
struct Queue {
    orders: VecDeque<usize>,
    current: Option<(UnitId, u32)>,
}

/// A worker on its way to a building site.
#[derive(Debug)]
struct Site {
    entry: usize,
    worker: Option<UnitId>,
    arrive: u32,
    /// Top-left tile of the building.
    tile: (u16, u16),
}

/// A replay being played.
pub struct Game {
    pub frame: u32,
    pub world: World,
    pub rng: Rng,
    pub entries: Vec<Entry>,
    /// Whether requirements are checked (not in use-map-settings games).
    pub check_requirements: bool,
    economy: Box<dyn Economy>,
    queues: HashMap<UnitId, Queue>,
    /// Research in a building: the entry and the frame it finishes.
    research: HashMap<UnitId, (usize, u32)>,
    /// The entry that made a unit being built or morphed.
    made_by: HashMap<UnitId, usize>,
    larva_timers: HashMap<UnitId, u8>,
    sites: Vec<Site>,
    selections: Vec<Selection>,
    tags: Tags,
    /// Geysers: centre and place in the unit table.
    geysers: Vec<((i32, i32), u16)>,
    /// Units proven dead by replay tags, and the frame of the proof.
    pub deaths: Vec<(UnitId, u32)>,
    producer_no: HashMap<UnitId, u16>,
    left: Vec<Option<u32>>,
    by_id: HashMap<u8, usize>,
    pending: VecDeque<(u32, u8, Pending)>,
}

impl Game {
    /// A game at frame 0 with each player's starting units (ECO-STA-001), on `map` (the replay's CHK), with a
    /// unit table of `unit_limit` places.
    pub fn new(header: &Header, map: &[u8], unit_limit: u32) -> Game {
        let map = Map::parse(map);
        let mut world = World { slots: crate::slots::Slots::new(unit_limit), ..World::default() };
        let mut by_id = HashMap::new();
        for (slot, p) in header.players.iter().enumerate() {
            if p.id == u8::MAX || matches!(p.race, Race::Other(_)) {
                continue;
            }
            by_id.insert(p.id, world.players.len());
            world.players.push(Player { slot, race: p.race, minerals: 50, gas: 0, supply_used: 0, active: true, gathered: (0, 0) });
        }
        let n = world.players.len();
        let mut game = Game {
            frame: 0,
            world,
            rng: Rng::new(header.start_time),
            entries: Vec::new(),
            check_requirements: header.game_type != replay::header::game_type::UMS,
            economy: if map.starts.is_empty() { Box::new(RateEconomy::default()) } else { Box::new(GatherEconomy::new(map.clone())) },
            queues: HashMap::new(),
            research: HashMap::new(),
            made_by: HashMap::new(),
            larva_timers: HashMap::new(),
            sites: Vec::new(),
            selections: vec![Selection::default(); n],
            tags: Tags::default(),
            deaths: Vec::new(),
            geysers: Vec::new(),
            producer_no: HashMap::new(),
            left: vec![None; n],
            by_id,
            pending: VecDeque::new(),
        };
        // Units are created in the order of MDL-WLD-022: the map's, then each player's from the highest slot
        // down, then the Zerg players' third Larva.
        let places: Vec<Option<u16>> = (0..map.preplaced).map(|_| game.world.slots.take(None)).collect();
        game.geysers = map
            .resources
            .iter()
            .filter(|r| !r.is_minerals())
            .filter_map(|r| Some(((r.x as i32, r.y as i32), (*places.get(r.order as usize)?)?)))
            .collect();
        let mut players: Vec<(usize, u8)> = header
            .players
            .iter()
            .filter(|p| p.id != u8::MAX && !matches!(p.race, Race::Other(_)))
            .enumerate()
            .map(|(owner, p)| (owner, p.slot_id as u8))
            .collect();
        players.sort_by_key(|&(_, slot)| std::cmp::Reverse(slot));
        for &(owner, slot) in &players {
            game.add_starting_units(owner);
            // The town hall stands on the start location (MAP-STA-001).
            if let Some((x, y)) = map.start_of(slot) {
                let hall = game.world.units.iter().position(|u| u.owner == owner).unwrap();
                game.world.units[hall].pos = (x as i32, y as i32);
            }
        }
        for &(owner, _) in &players {
            if game.world.players[owner].race == Race::Zerg {
                let hall = game.world.units.iter().position(|u| u.owner == owner).unwrap();
                let l = game.world.add_unit(LARVA, owner, UnitState::Complete, 0);
                game.world.units[l].parent = Some(hall);
            }
        }
        game
    }

    fn add_starting_units(&mut self, owner: usize) {
        let race = self.world.players[owner].race;
        let (hall, worker) = match race {
            Race::Terran => (106, 7),
            Race::Protoss => (154, 64),
            _ => (131, DRONE),
        };
        let h = self.world.add_unit(hall, owner, UnitState::Complete, 0);
        self.number_producer(h);
        if race == Race::Zerg {
            // Two Larvae and the Overlord; the third Larva comes after every player's units (MDL-WLD-022).
            for _ in 0..MAX_LARVAE - 1 {
                let l = self.world.add_unit(LARVA, owner, UnitState::Complete, 0);
                self.world.units[l].parent = Some(h);
            }
            self.world.add_unit(42, owner, UnitState::Complete, 0);
        }
        for _ in 0..4 {
            self.world.add_unit(worker, owner, UnitState::Complete, 0);
        }
        self.world.players[owner].supply_used = 8;
    }

    /// Gives a producing building its number among the player's producers.
    fn number_producer(&mut self, unit: UnitId) {
        let owner = self.world.units[unit].owner;
        let n = self.producer_no.keys().filter(|&&u| self.world.units[u].owner == owner).count() as u16 + 1;
        self.producer_no.entry(unit).or_insert(n);
    }

    /// Frame a player left, if they did.
    pub fn left_frame(&self, owner: usize) -> Option<u32> {
        self.left[owner]
    }

    /// Player index of a command-stream player id.
    pub fn owner_of(&self, id: u8) -> Option<usize> {
        self.by_id.get(&id).copied()
    }

    /// Queues a replay command; it is applied when the game reaches its frame.
    pub fn feed(&mut self, cmd: &RawCommand) {
        let p = if select::is_selection(cmd.op) {
            Pending::Select(cmd.op, cmd.payload.to_vec())
        } else if let Some(action) = cmd.action() {
            Pending::Act(action, cmd.payload.first().copied().unwrap_or(0))
        } else {
            return;
        };
        self.pending.push_back((cmd.frame, cmd.player, p));
    }

    /// Plays every frame up to `frame`, included.
    pub fn run_to(&mut self, frame: u32) {
        while self.frame <= frame {
            self.step();
        }
    }

    /// Plays one frame.
    pub fn step(&mut self) {
        let f = self.frame;
        while self.pending.front().is_some_and(|c| c.0 <= f) {
            let (_, id, p) = self.pending.pop_front().unwrap();
            let Some(owner) = self.owner_of(id) else { continue };
            match p {
                Pending::Select(op, payload) => self.selections[owner].apply(op, &payload),
                Pending::Act(action, arg) => self.apply(owner, action, arg),
            }
        }
        self.world.slots.step(f);
        self.arrive_at_sites();
        self.produce();
        self.finish_research();
        self.complete();
        self.spawn_larvae();
        self.economy.step(&mut self.world, f);
        self.frame += 1;
    }

    /// The precision of the income model.
    pub fn income_precision(&self) -> Precision {
        self.economy.precision()
    }

    // --- Commands -------------------------------------------------------------------------------------------

    fn new_entry(&mut self, owner: usize, item: Item, source: Source, level: u8, precision: Precision) -> usize {
        let supply_x2 = self.world.players[owner].supply_used;
        let cap_x2 = self.world.supply_provided(owner);
        self.entries.push(Entry {
            owner,
            item,
            source,
            level,
            order_frame: self.frame,
            start: None,
            done: None,
            status: Status::Ok,
            end_frame: None,
            supply_x2,
            cap_x2,
            slot: 0,
            precision: precision.and(self.economy.precision()),
        });
        self.entries.len() - 1
    }

    fn reject(&mut self, e: usize, status: Status) {
        self.entries[e].status = status;
    }

    fn apply(&mut self, owner: usize, action: Action, arg: u8) {
        match action {
            Action::Train(kind) => self.train(owner, kind),
            Action::UnitMorph(kind) => self.unit_morph(owner, kind),
            Action::BuildingMorph(kind) => self.building_morph(owner, kind),
            Action::Build { unit, x, y } => self.build(owner, unit, (x, y)),
            Action::Tech(id) => self.research(owner, Item::Tech(id)),
            Action::Upgrade(id) => self.research(owner, Item::Upgrade(id)),
            Action::CancelTrain => self.cancel_train(owner, arg),
            Action::CancelBuild | Action::CancelAddon | Action::CancelMorph => self.cancel_making(owner),
            Action::CancelTech | Action::CancelUpgrade => self.cancel_research(owner),
            Action::LeaveGame(_) => {
                self.world.players[owner].active = false;
                self.left[owner].get_or_insert(self.frame);
            }
            _ => {}
        }
    }

    /// The selected units of a player that satisfy `want`.
    fn selected(&mut self, owner: usize, limit: usize, want: impl Fn(&Unit) -> bool) -> Vec<UnitId> {
        let tags = self.selections[owner].tags.clone();
        let (units, dead) = self.tags.resolve(&mut self.world, owner, &tags, limit, want);
        for u in dead {
            self.die(u);
        }
        units
    }

    /// A unit a replay tag proves dead (MDL-WLD-021a): it leaves play and frees its supply. Its place is
    /// already taken by the unit the tag names.
    fn die(&mut self, u: UnitId) {
        let unit = &self.world.units[u];
        let (owner, kind, state) = (unit.owner, unit.kind, unit.state);
        if state == UnitState::Removed {
            return;
        }
        let supply = match state {
            UnitState::Egg { into, count, .. } => data::unit(into).map_or(0, |d| d.supply_x2 * count as u16),
            UnitState::Building { .. } if !self.is_in_production(u) => 0,
            _ => data::unit(kind).map_or(0, |d| d.supply_x2),
        };
        let p = &mut self.world.players[owner];
        p.supply_used = p.supply_used.saturating_sub(supply);
        self.world.units[u].state = UnitState::Removed;
        self.queues.remove(&u);
        self.research.remove(&u);
        // A worker on its way to a site never builds.
        let (gone, kept): (Vec<Site>, Vec<Site>) = self.sites.drain(..).partition(|s| s.worker == Some(u));
        self.sites = kept;
        for s in gone {
            self.entries[s.entry].status = Status::Cancelled;
            self.entries[s.entry].end_frame = Some(self.frame);
        }
        self.deaths.push((u, self.frame));
    }

    /// Pays a cost, or says what is missing.
    fn pay(&mut self, owner: usize, minerals: u16, gas: u16) -> Result<(), Status> {
        let p = &mut self.world.players[owner];
        if p.minerals < minerals as i32 || p.gas < gas as i32 {
            return Err(Status::NoResources);
        }
        p.minerals -= minerals as i32;
        p.gas -= gas as i32;
        Ok(())
    }

    /// Gives back `share` (numerator, denominator) of a cost, rounded down.
    fn refund(&mut self, owner: usize, minerals: u16, gas: u16, share: (u32, u32)) {
        let p = &mut self.world.players[owner];
        p.minerals += (minerals as u32 * share.0 / share.1) as i32;
        p.gas += (gas as u32 * share.0 / share.1) as i32;
    }

    /// Whether the player has what an item requires (`units.dat` requirement, any type that counts as it).
    fn has_requirement(&self, owner: usize, kind: u16) -> bool {
        let need = data::unit(kind).map_or(0, |d| d.requires);
        !self.check_requirements
            || need == 0
            || self.world.units_of(owner).any(|(_, u)| u.complete() && replay::tech::counts_as(u.kind, need))
    }

    /// Train: the order enters the selected building's queue and is paid; supply is checked only when the
    /// queue is empty (PRD-QUE-001 to 003).
    fn train(&mut self, owner: usize, kind: u16) {
        let Some(d) = data::unit(kind).filter(|d| d.kind == Kind::Unit) else { return };
        let e = self.new_entry(owner, Item::Unit(kind), Source::Train, 0, Precision::Approximate(Approximation::Producer));
        let Some(producer) = producer_of(kind) else { return self.reject(e, Status::Impossible) };
        let found = self.selected(owner, 1, |u| u.kind == producer && u.complete());
        let Some(&at) = found.first() else { return self.reject(e, Status::Impossible) };
        self.entries[e].slot = self.producer_no.get(&at).copied().unwrap_or(0);
        if !self.has_requirement(owner, kind) {
            return self.reject(e, Status::Impossible);
        }
        let len = self.queues.get(&at).map_or(0, |q| q.orders.len());
        if len >= QUEUE_SLOTS || self.research.contains_key(&at) {
            return self.reject(e, Status::Rejected);
        }
        if len == 0 && !self.world.has_supply(owner, d.supply_x2) {
            return self.reject(e, Status::SupplyBlocked);
        }
        if let Err(s) = self.pay(owner, d.minerals, d.gas) {
            return self.reject(e, s);
        }
        self.queues.entry(at).or_default().orders.push_back(e);
    }

    /// Unit morph: each selected larva that can be paid becomes an egg, which reserves supply when it starts;
    /// a Zergling or Scourge egg makes two units (LRV-MOR-001 to 003). Also Lurker, Guardian and Devourer.
    fn unit_morph(&mut self, owner: usize, kind: u16) {
        let Some(d) = data::unit(kind).filter(|d| d.kind == Kind::Unit) else { return };
        let from = match kind {
            103 => 38,
            44 | 62 => 43,
            _ => LARVA,
        };
        let count: u8 = if data::two_per_order(kind) { 2 } else { 1 };
        let need = (d.supply_x2 * count as u16).saturating_sub(data::unit(from).map_or(0, |f| f.supply_x2));
        let mut units = self.selected(owner, 12, |u| u.kind == from && u.complete());
        if units.is_empty() && from == LARVA {
            // With hatcheries selected, each one gives a Larva.
            let halls = self.selected(owner, 12, |u| matches!(u.kind, 131..=133) && u.alive());
            for h in halls {
                let larva = self.world.units_of(owner).find(|(_, u)| u.kind == LARVA && u.complete() && u.parent == Some(h));
                units.extend(larva.map(|(id, _)| id));
            }
        }
        let first = self.new_entry(owner, Item::Unit(kind), Source::UnitMorph, 0, Precision::Exact);
        if units.is_empty() {
            return self.reject(first, Status::Rejected);
        }
        if !self.has_requirement(owner, kind) {
            return self.reject(first, Status::Impossible);
        }
        for (i, unit) in units.into_iter().enumerate() {
            let e = if i == 0 { first } else { self.new_entry(owner, Item::Unit(kind), Source::UnitMorph, 0, Precision::Exact) };
            if !self.world.has_supply(owner, need) {
                self.reject(e, Status::SupplyBlocked);
                break;
            }
            if let Err(s) = self.pay(owner, d.minerals, d.gas) {
                self.reject(e, s);
                break;
            }
            self.world.players[owner].supply_used += need;
            let done = self.frame + d.time as u32 + 1;
            let u = &mut self.world.units[unit];
            u.kind = EGG;
            u.parent = None;
            u.state = UnitState::Egg { into: kind, count, done };
            self.made_by.insert(unit, e);
            self.entries[e].start = Some(self.frame);
            self.entries[e].done = Some(done);
        }
    }

    /// Building morph (Lair, Hive, Greater Spire, colonies): pays the new type's listed cost (PRD-MOR-002).
    fn building_morph(&mut self, owner: usize, kind: u16) {
        let Some(d) = data::unit(kind) else { return };
        let Some(from) = morphs_from(kind) else { return };
        let e = self.new_entry(owner, Item::Building(kind), Source::BuildingMorph, 0, Precision::Approximate(Approximation::Timing));
        let found = self.selected(owner, 1, |u| u.kind == from && u.complete());
        let Some(&at) = found.first() else { return self.reject(e, Status::Rejected) };
        if !self.has_requirement(owner, kind) {
            return self.reject(e, Status::Impossible);
        }
        if let Err(s) = self.pay(owner, d.minerals, d.gas) {
            return self.reject(e, s);
        }
        let done = self.frame + d.time as u32;
        let u = &mut self.world.units[at];
        u.kind = kind;
        u.state = UnitState::Building { done };
        self.made_by.insert(at, e);
        self.entries[e].start = Some(self.frame);
        self.entries[e].done = Some(done);
    }

    /// Build: a selected worker walks to the site; the cost is paid when construction starts (CON-RCE-005).
    fn build(&mut self, owner: usize, kind: u16, tile: (u16, u16)) {
        if data::unit(kind).is_none_or(|d| d.kind != Kind::Building) {
            return;
        }
        let addon = is_addon(kind);
        let precision = Precision::Approximate(if addon { Approximation::Timing } else { Approximation::WorkerWalk });
        let e = self.new_entry(owner, Item::Building(kind), Source::Build, 0, precision);
        if !self.has_requirement(owner, kind) {
            return self.reject(e, Status::Impossible);
        }
        let worker = if addon {
            None
        } else {
            let w = self.selected(owner, 1, |u| matches!(u.kind, 7 | 41 | 64) && u.complete());
            let Some(&w) = w.first() else { return self.reject(e, Status::Rejected) };
            Some(w)
        };
        // A new order replaces a site the same worker had not reached yet; that one cost nothing.
        if let Some(k) = worker.and_then(|w| self.sites.iter().position(|s| s.worker == Some(w))) {
            let old = self.sites.remove(k);
            self.entries[old.entry].status = Status::Cancelled;
            self.entries[old.entry].end_frame = Some(self.frame);
        }
        if let Some(w) = worker {
            self.world.units[w].busy_until = u32::MAX;
        }
        let walk = if worker.is_some() { WORKER_WALK } else { 0 };
        self.sites.push(Site { entry: e, worker, arrive: self.frame + walk, tile });
    }

    /// Research or upgrade in the selected building, which is busy until it finishes.
    fn research(&mut self, owner: usize, item: Item) {
        let (level, cost, time) = match item {
            Item::Tech(id) => match data::tech(id) {
                Some(d) => (0, d.cost, d.time as u32),
                None => return,
            },
            Item::Upgrade(id) => {
                let Some(d) = data::upgrade(id) else { return };
                let before = self.entries.iter().filter(|x| x.owner == owner && x.item == item && x.status == Status::Ok).count();
                let level = before as u8 + 1;
                (level, d.cost_at(level), d.time_at(level) as u32)
            }
            _ => return,
        };
        let e = self.new_entry(owner, item, Source::Research, level, Precision::Approximate(Approximation::Timing));
        let rule = replay::tech::rule(item, level.max(1));
        let found = self.selected(owner, 1, |u| u.complete() && rule.requires.iter().any(|&r| replay::tech::counts_as(u.kind, r)));
        let Some(&at) = found.first() else { return self.reject(e, Status::Impossible) };
        if self.research.contains_key(&at) || self.queues.get(&at).is_some_and(|q| !q.orders.is_empty()) {
            return self.reject(e, Status::Rejected);
        }
        if let Err(s) = self.pay(owner, cost, cost) {
            return self.reject(e, s);
        }
        let done = self.frame + time;
        self.research.insert(at, (e, done));
        self.entries[e].start = Some(self.frame);
        self.entries[e].done = Some(done);
    }

    /// Cancel train: the slot names the order in the selected building's queue; 254 is the last. A trained
    /// unit's full cost comes back (PRD-CAN-001, PRD-CAN-002).
    fn cancel_train(&mut self, owner: usize, slot: u8) {
        let found = self.selected(owner, 1, |u| u.complete() && producer_kinds().contains(&u.kind));
        let Some(&at) = found.first() else { return };
        let Some(q) = self.queues.get_mut(&at) else { return };
        if q.orders.is_empty() {
            return;
        }
        let i = if slot == LAST_SLOT { q.orders.len() - 1 } else { slot as usize };
        let Some(e) = q.orders.remove(i) else { return };
        let current = if i == 0 { q.current.take() } else { None };
        if let Some((unit, _)) = current {
            self.world.remove(unit, self.frame, REMOVAL_DELAY);
            self.made_by.remove(&unit);
            let need = data::unit(self.world.units[unit].kind).map_or(0, |d| d.supply_x2);
            let p = &mut self.world.players[owner];
            p.supply_used = p.supply_used.saturating_sub(need);
        }
        if let Item::Unit(kind) = self.entries[e].item {
            let d = data::unit(kind).unwrap();
            self.refund(owner, d.minerals, d.gas, (1, 1));
        }
        self.entries[e].status = Status::Cancelled;
        self.entries[e].end_frame = Some(self.frame);
    }

    /// Cancel a building under construction (75 %), an egg (full cost, back to a larva), or a building morph
    /// (75 %, back to what it was) (PRD-CAN-003, LRV-MOR-004, CON-CAN-001).
    fn cancel_making(&mut self, owner: usize) {
        let found = self.selected(owner, 1, |u| matches!(u.state, UnitState::Building { .. } | UnitState::Egg { .. }));
        let Some(&at) = found.first() else { return };
        let Some(&e) = self.made_by.get(&at) else { return };
        let (Item::Unit(kind) | Item::Building(kind)) = self.entries[e].item else { return };
        let d = data::unit(kind).unwrap();
        match self.world.units[at].state {
            UnitState::Egg { count, .. } => {
                self.refund(owner, d.minerals, d.gas, (1, 1));
                let p = &mut self.world.players[owner];
                p.supply_used = p.supply_used.saturating_sub(d.supply_x2 * count as u16);
                let u = &mut self.world.units[at];
                u.kind = LARVA;
                u.state = UnitState::Complete;
            }
            UnitState::Building { .. } => {
                self.refund(owner, d.minerals, d.gas, (3, 4));
                let race = self.world.players[owner].race;
                let u = &mut self.world.units[at];
                if self.entries[e].source == Source::BuildingMorph {
                    u.kind = morphs_from(kind).unwrap_or(kind);
                    u.state = UnitState::Complete;
                } else if race == Race::Zerg {
                    u.kind = DRONE;
                    u.state = UnitState::Complete;
                    self.world.players[owner].supply_used += 2;
                } else {
                    self.world.remove(at, self.frame, REMOVAL_DELAY);
                }
            }
            _ => return,
        }
        self.made_by.remove(&at);
        self.entries[e].status = Status::Cancelled;
        self.entries[e].end_frame = Some(self.frame);
    }

    /// Cancel research or upgrade: the full cost comes back (PRD-CAN-002).
    fn cancel_research(&mut self, owner: usize) {
        let found = self.selected(owner, 1, |u| u.complete());
        let Some(&at) = found.first() else { return };
        let Some((e, _)) = self.research.remove(&at) else { return };
        let cost = match self.entries[e].item {
            Item::Tech(id) => data::tech(id).map_or(0, |d| d.cost),
            Item::Upgrade(id) => data::upgrade(id).map_or(0, |d| d.cost_at(self.entries[e].level)),
            _ => 0,
        };
        self.refund(owner, cost, cost, (1, 1));
        self.entries[e].status = Status::Cancelled;
        self.entries[e].end_frame = Some(self.frame);
    }

    // --- Systems --------------------------------------------------------------------------------------------

    /// Workers that reach their site start the building, if it can be paid.
    fn arrive_at_sites(&mut self) {
        let f = self.frame;
        let (now, later): (Vec<Site>, Vec<Site>) = self.sites.drain(..).partition(|s| s.arrive <= f);
        self.sites = later;
        for s in now {
            let e = s.entry;
            let owner = self.entries[e].owner;
            let Item::Building(kind) = self.entries[e].item else { continue };
            let d = data::unit(kind).expect("checked when ordered");
            if let Err(st) = self.pay(owner, d.minerals, d.gas) {
                self.reject(e, st);
                if let Some(w) = s.worker {
                    self.world.units[w].busy_until = f;
                }
                continue;
            }
            let race = self.world.players[owner].race;
            // Completion after build_time: Terran +2, Protoss +71, add-ons +0 (reference traces); Zerg unmeasured.
            let extra = match race {
                _ if is_addon(kind) => 0,
                Race::Terran => 2,
                Race::Protoss => 71,
                _ => 0,
            };
            let done = f + d.time as u32 + extra;
            let site = centre(kind, s.tile);
            let geyser = if is_refinery(kind) {
                self.geysers.iter().filter(|(p, _)| (p.0 - site.0).abs() <= 64 && (p.1 - site.1).abs() <= 64).map(|g| g.1).next()
            } else {
                None
            };
            let unit = match (race, s.worker, geyser) {
                // The Extractor is the geyser, morphed; its Drone is consumed (MDL-WLD-021b, CON-RCE-004).
                (Race::Zerg, Some(w), Some(place)) if self.world.units[w].kind == DRONE && self.world.units[w].complete() => {
                    self.world.remove(w, f, REMOVAL_DELAY);
                    let p = &mut self.world.players[owner];
                    p.supply_used = p.supply_used.saturating_sub(2);
                    self.world.add_unit_at(kind, owner, UnitState::Building { done }, f, place)
                }
                // The Drone becomes the building and frees its supply (CON-RCE-004).
                (Race::Zerg, Some(w), _) if self.world.units[w].kind == DRONE && self.world.units[w].complete() => {
                    let u = &mut self.world.units[w];
                    u.kind = kind;
                    u.state = UnitState::Building { done };
                    let p = &mut self.world.players[owner];
                    p.supply_used = p.supply_used.saturating_sub(2);
                    w
                }
                _ => {
                    // An SCV stays until the building is finished (CON-RCE-002); a Probe leaves at once.
                    if let Some(w) = s.worker {
                        self.world.units[w].busy_until = if race == Race::Terran { done } else { f };
                    }
                    match geyser {
                        Some(place) => self.world.add_unit_at(kind, owner, UnitState::Building { done }, f, place),
                        None => self.world.add_unit(kind, owner, UnitState::Building { done }, f),
                    }
                }
            };
            self.world.units[unit].pos = site;
            self.made_by.insert(unit, e);
            self.entries[e].start = Some(f);
            self.entries[e].done = Some(done);
        }
    }

    /// Queues start their head order when supply allows, and finish it at start + build_time + 1; the next
    /// order starts on the frame after (PRD-QUE-003; reference traces).
    fn produce(&mut self) {
        let f = self.frame;
        let mut ids: Vec<UnitId> = self.queues.keys().copied().collect();
        ids.sort_unstable();
        for at in ids {
            let owner = self.world.units[at].owner;
            let q = self.queues.get_mut(&at).unwrap();
            if let Some((unit, done)) = q.current {
                if done <= f {
                    q.current = None;
                    q.orders.pop_front();
                    self.world.units[unit].state = UnitState::Complete;
                    self.made_by.remove(&unit);
                }
                continue;
            }
            let Some(&e) = q.orders.front() else { continue };
            let Item::Unit(kind) = self.entries[e].item else { continue };
            let d = data::unit(kind).expect("checked when queued");
            if !self.world.has_supply(owner, d.supply_x2) {
                continue;
            }
            self.world.players[owner].supply_used += d.supply_x2;
            let done = f + d.time as u32 + 1;
            let unit = self.world.add_unit(kind, owner, UnitState::Building { done }, f);
            self.made_by.insert(unit, e);
            self.queues.get_mut(&at).unwrap().current = Some((unit, done));
            self.entries[e].start = Some(f);
            self.entries[e].done = Some(done);
        }
    }

    fn finish_research(&mut self) {
        let f = self.frame;
        self.research.retain(|_, (_, done)| *done > f);
    }

    /// Eggs hatch and buildings finish.
    fn complete(&mut self) {
        let f = self.frame;
        for i in 0..self.world.units.len() {
            let owner = self.world.units[i].owner;
            match self.world.units[i].state {
                UnitState::Egg { into, count, done } if done <= f => {
                    let u = &mut self.world.units[i];
                    u.kind = into;
                    u.state = UnitState::Complete;
                    for _ in 1..count {
                        self.world.add_unit(into, owner, UnitState::Complete, f);
                    }
                    self.made_by.remove(&i);
                }
                UnitState::Building { done } if done <= f && !self.is_in_production(i) => {
                    self.world.units[i].state = UnitState::Complete;
                    self.made_by.remove(&i);
                    if producer_kinds().contains(&self.world.units[i].kind) {
                        self.number_producer(i);
                    }
                }
                _ => {}
            }
        }
    }

    fn is_in_production(&self, unit: UnitId) -> bool {
        self.queues.values().any(|q| q.current.is_some_and(|(u, _)| u == unit))
    }

    /// Each hatchery checks its larvae once per order cycle: with fewer than 3, its timer counts down, and at 0
    /// a larva is born and the timer restarts at 37 (LRV-GEN-001).
    fn spawn_larvae(&mut self) {
        let f = self.frame;
        let halls: Vec<(UnitId, usize)> = self
            .world
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| match (u.kind, u.state) {
                (131, UnitState::Complete) => true,
                (132 | 133, s) => s != UnitState::Removed,
                _ => false,
            })
            .map(|(id, u)| (id, u.owner))
            .collect();
        for (h, owner) in halls {
            if !(f + h as u32).is_multiple_of(ORDER_CYCLE) {
                continue;
            }
            let larvae = self.world.units.iter().filter(|u| u.kind == LARVA && u.alive() && u.parent == Some(h)).count();
            if larvae >= MAX_LARVAE {
                continue;
            }
            let timer = self.larva_timers.entry(h).or_insert(LARVA_TIMER);
            if *timer > 0 {
                *timer -= 1;
                continue;
            }
            *timer = LARVA_TIMER;
            let l = self.world.add_unit(LARVA, owner, UnitState::Complete, f);
            self.world.units[l].parent = Some(h);
        }
    }
}

/// Centre of a building placed with its top-left corner on `tile`, in pixels.
fn centre(kind: u16, tile: (u16, u16)) -> (i32, i32) {
    let (w, h) = crate::world::placement(kind);
    (tile.0 as i32 * 32 + w * 16, tile.1 as i32 * 32 + h * 16)
}

/// What a Zerg building morph starts from.
fn morphs_from(kind: u16) -> Option<u16> {
    Some(match kind {
        132 => 131,
        133 => 132,
        137 => 141,
        144 | 146 => 143,
        _ => return None,
    })
}

/// Terran add-ons: built by their building, with no walk.
fn is_refinery(kind: u16) -> bool {
    matches!(kind, 110 | 149 | 157)
}

fn is_addon(kind: u16) -> bool {
    matches!(kind, 107 | 108 | 115 | 117 | 118 | 120)
}

/// Buildings that train units.
fn producer_kinds() -> [u16; 8] {
    [106, 111, 113, 114, 154, 160, 155, 167]
}

/// Building that trains each Terran or Protoss unit.
fn producer_of(unit: u16) -> Option<u16> {
    Some(match unit {
        7 => 106,
        0 | 1 | 32 | 34 => 111,
        2 | 3 | 5 => 113,
        8 | 9 | 11 | 12 | 58 => 114,
        64 => 154,
        61 | 65 | 66 | 67 => 160,
        69 | 83 | 84 => 155,
        60 | 70 | 71 | 72 => 167,
        _ => return None,
    })
}

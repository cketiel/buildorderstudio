//! The commands that make something.

use replay::build_order::{Item, Source, Status};
use replay::commands::Action;
use replay::data::{self, Kind, UnitData};
use replay::ids::UnitType;
use replay::position::TilePosition;

use crate::world::{PlayerId, Resources, Unit, UnitId, UnitState};
use crate::{Approximation, Precision, rules};

use super::{Death, Entry, EntryId, Game, Research, Site};

/// Orders a Terran or Protoss building holds (PRD-QUE-001).
const QUEUE_SLOTS: usize = 5;
/// Units a selection holds.
const MAX_SELECTION: usize = 12;
/// Frames from a Build command to the start of construction. Players usually send the worker ahead, so the
/// delay barely depends on the distance; the walk is not simulated until unit tags are exact (A2).
const WORKER_WALK_FRAMES: u32 = 19;

/// What an order of a unit or building costs.
pub(super) fn cost_of(data: &UnitData) -> Resources {
    Resources { minerals: data.minerals.into(), gas: data.gas.into() }
}

/// A research cost: techs and upgrades take as much gas as minerals.
pub(super) fn research_cost(cost: u16) -> Resources {
    Resources { minerals: cost.into(), gas: cost.into() }
}

impl Game {
    pub(super) fn apply(&mut self, owner: PlayerId, action: Action) {
        match action {
            Action::Train(kind) => self.train(owner, kind),
            Action::UnitMorph(kind) => self.unit_morph(owner, kind),
            Action::BuildingMorph(kind) => self.building_morph(owner, kind),
            Action::Build { unit, tile } => self.build(owner, unit, tile),
            Action::Tech(id) => {
                if let Some(tech) = data::tech(id) {
                    self.research(owner, Item::Tech(id), 0, tech.cost, tech.time);
                }
            }
            Action::Upgrade(id) => {
                if let Some(upgrade) = data::upgrade(id) {
                    let item = Item::Upgrade(id);
                    let before = self.entries.iter().filter(|e| e.owner == owner && e.item == item && e.status == Status::Ok).count();
                    let level = u8::try_from(before + 1).unwrap_or(u8::MAX);
                    self.research(owner, item, level, upgrade.cost_at(level), upgrade.time_at(level));
                }
            }
            Action::CancelBuild | Action::CancelAddon | Action::CancelMorph => self.cancel_making(owner),
            Action::CancelTech | Action::CancelUpgrade => self.cancel_research(owner),
            Action::LeaveGame(_) => {
                self.world[owner].left_frame.get_or_insert(self.frame);
            }
            _ => {}
        }
    }

    fn new_entry(&mut self, owner: PlayerId, item: Item, source: Source, level: u8, precision: Precision) -> EntryId {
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
            supply_x2: self.world[owner].supply_used_x2,
            supply_cap_x2: self.world.supply_provided_x2(owner),
            slot: 0,
            precision: precision.and(self.economy.precision()),
        });
        EntryId(self.entries.len() - 1)
    }

    /// Keeps why an order did not go through.
    fn settle(&mut self, entry: EntryId, result: Result<(), Status>) {
        if let Err(status) = result {
            self.entry(entry).status = status;
        }
    }

    /// The selected units of a player that satisfy `can_obey`.
    pub(super) fn selected(&mut self, owner: PlayerId, limit: usize, can_obey: impl Fn(&Unit) -> bool) -> Vec<UnitId> {
        let tags = self.selections[owner.index()].tags();
        let resolved = self.tags.resolve(&mut self.world, owner, tags, limit, can_obey);
        for unit in resolved.dead {
            self.die(unit);
        }
        resolved.units
    }

    /// The first selected unit of a player that satisfies `can_obey`.
    pub(super) fn selected_one(&mut self, owner: PlayerId, can_obey: impl Fn(&Unit) -> bool) -> Option<UnitId> {
        self.selected(owner, 1, can_obey).first().copied()
    }

    /// A unit a replay tag proves dead (MDL-WLD-021a): it leaves play and frees its supply. Its place is
    /// already taken by the unit the tag names.
    fn die(&mut self, id: UnitId) {
        let unit = &self.world[id];
        let owner = unit.owner;
        let supply = match unit.state {
            UnitState::Removed => return,
            UnitState::Egg { into, count, .. } => rules::supply_x2(into) * u16::from(count),
            UnitState::Building { .. } if !self.is_in_production(id) => 0,
            UnitState::Building { .. } | UnitState::Complete => rules::supply_x2(unit.kind),
        };
        self.world.free_supply(owner, supply);
        self.world[id].state = UnitState::Removed;
        self.queues.remove(&id);
        self.research.remove(&id);
        // A worker on its way to a site never builds.
        self.abandon_site(id);
        self.deaths.push(Death { unit: id, frame: self.frame });
    }

    /// Cancels the building a worker had not reached yet; it cost nothing.
    fn abandon_site(&mut self, worker: UnitId) {
        if let Some(i) = self.sites.iter().position(|s| s.worker == Some(worker)) {
            let site = self.sites.remove(i);
            self.cancel_entry(site.entry);
        }
    }

    pub(super) fn pay(&mut self, owner: PlayerId, cost: Resources) -> Result<(), Status> {
        let stock = &mut self.world[owner].stock;
        if stock.minerals < cost.minerals || stock.gas < cost.gas {
            return Err(Status::NoResources);
        }
        stock.minerals -= cost.minerals;
        stock.gas -= cost.gas;
        Ok(())
    }

    /// Whether the player has what an item requires (`units.dat` requirement, any type that counts as it).
    fn check_requirement(&self, owner: PlayerId, kind: UnitType) -> Result<(), Status> {
        let Some(need) = data::unit(kind).and_then(|d| d.requires) else { return Ok(()) };
        let has = |(_, unit): (UnitId, &Unit)| unit.is_complete() && replay::tech::counts_as(unit.kind, need);
        if !self.check_requirements || self.world.units_of(owner).any(has) { Ok(()) } else { Err(Status::Impossible) }
    }

    /// Train: the order enters the selected building's queue and is paid; supply is checked only when the
    /// queue is empty (PRD-QUE-001 to 003).
    fn train(&mut self, owner: PlayerId, kind: UnitType) {
        let Some(data) = data::unit(kind).filter(|d| d.kind == Kind::Unit) else { return };
        let precision = Precision::Approximate(Approximation::Producer);
        let entry = self.new_entry(owner, Item::Unit(kind), Source::Train, 0, precision);
        let result = self.enqueue(owner, entry, data);
        self.settle(entry, result);
    }

    fn enqueue(&mut self, owner: PlayerId, entry: EntryId, data: &UnitData) -> Result<(), Status> {
        let producer = rules::producer_of(data.id).ok_or(Status::Impossible)?;
        let building = self.selected_one(owner, |u| u.kind == producer && u.is_complete()).ok_or(Status::Impossible)?;
        self.entry(entry).slot = self.producer_numbers.get(&building).copied().unwrap_or(0);
        self.check_requirement(owner, data.id)?;
        let waiting = self.queues.get(&building).map_or(0, |q| q.orders.len());
        if waiting >= QUEUE_SLOTS || self.research.contains_key(&building) {
            return Err(Status::Rejected);
        }
        if waiting == 0 && !self.world.has_supply(owner, data.supply_x2) {
            return Err(Status::SupplyBlocked);
        }
        self.pay(owner, cost_of(data))?;
        self.queues.entry(building).or_default().orders.push_back(entry);
        Ok(())
    }

    /// Unit morph: each selected larva that can be paid becomes an egg, which reserves supply when it starts;
    /// a Zergling or Scourge egg makes two units (LRV-MOR-001 to 003). Also Lurker, Guardian and Devourer.
    fn unit_morph(&mut self, owner: PlayerId, kind: UnitType) {
        let Some(data) = data::unit(kind).filter(|d| d.kind == Kind::Unit) else { return };
        let units = self.units_to_morph(owner, rules::unit_before_morph(kind));
        let first = self.new_entry(owner, Item::Unit(kind), Source::UnitMorph, 0, Precision::Exact);
        if units.is_empty() {
            return self.settle(first, Err(Status::Rejected));
        }
        if let Err(status) = self.check_requirement(owner, kind) {
            return self.settle(first, Err(status));
        }
        for (i, unit) in units.into_iter().enumerate() {
            let entry = if i == 0 { first } else { self.new_entry(owner, Item::Unit(kind), Source::UnitMorph, 0, Precision::Exact) };
            let result = self.start_egg(owner, entry, unit, data);
            self.settle(entry, result);
            if result.is_err() {
                break;
            }
        }
    }

    /// The selected units that can morph. With hatcheries selected, each one gives a Larva.
    fn units_to_morph(&mut self, owner: PlayerId, from: UnitType) -> Vec<UnitId> {
        let units = self.selected(owner, MAX_SELECTION, |u| u.kind == from && u.is_complete());
        if !units.is_empty() || from != UnitType::LARVA {
            return units;
        }
        let hatcheries = self.selected(owner, MAX_SELECTION, |u| rules::is_hatchery(u.kind) && u.is_alive());
        let larva_of = |hatchery: UnitId| {
            let mut units = self.world.units_of(owner);
            units.find(|(_, u)| u.kind == UnitType::LARVA && u.is_complete() && u.parent == Some(hatchery)).map(|(id, _)| id)
        };
        hatcheries.into_iter().filter_map(larva_of).collect()
    }

    fn start_egg(&mut self, owner: PlayerId, entry: EntryId, unit: UnitId, data: &UnitData) -> Result<(), Status> {
        let count = if data::two_per_order(data.id) { 2 } else { 1 };
        let supply = (data.supply_x2 * u16::from(count)).saturating_sub(rules::supply_x2(self.world[unit].kind));
        if !self.world.has_supply(owner, supply) {
            return Err(Status::SupplyBlocked);
        }
        self.pay(owner, cost_of(data))?;
        self.world[owner].supply_used_x2 += supply;
        let done = self.frame + u32::from(data.time) + 1;
        let egg = &mut self.world[unit];
        egg.kind = UnitType::EGG;
        egg.parent = None;
        egg.state = UnitState::Egg { into: data.id, count, done };
        self.made_by.insert(unit, entry);
        self.start(entry, done);
        Ok(())
    }

    /// Building morph (Lair, Hive, Greater Spire, colonies): pays the new type's listed cost (PRD-MOR-002).
    fn building_morph(&mut self, owner: PlayerId, kind: UnitType) {
        let (Some(data), Some(from)) = (data::unit(kind), rules::building_before_morph(kind)) else { return };
        let precision = Precision::Approximate(Approximation::Timing);
        let entry = self.new_entry(owner, Item::Building(kind), Source::BuildingMorph, 0, precision);
        let result = self.start_building_morph(owner, entry, from, data);
        self.settle(entry, result);
    }

    fn start_building_morph(&mut self, owner: PlayerId, entry: EntryId, from: UnitType, data: &UnitData) -> Result<(), Status> {
        let building = self.selected_one(owner, |u| u.kind == from && u.is_complete()).ok_or(Status::Rejected)?;
        self.check_requirement(owner, data.id)?;
        self.pay(owner, cost_of(data))?;
        let done = self.frame + u32::from(data.time);
        self.world[building].kind = data.id;
        self.world[building].state = UnitState::Building { done };
        self.made_by.insert(building, entry);
        self.start(entry, done);
        Ok(())
    }

    /// Build: a selected worker walks to the site; the cost is paid when construction starts (CON-RCE-005).
    fn build(&mut self, owner: PlayerId, kind: UnitType, tile: TilePosition) {
        if data::unit(kind).is_none_or(|d| d.kind != Kind::Building) {
            return;
        }
        let approximation = if rules::is_addon(kind) { Approximation::Timing } else { Approximation::WorkerWalk };
        let entry = self.new_entry(owner, Item::Building(kind), Source::Build, 0, Precision::Approximate(approximation));
        let result = self.send_to_build(owner, entry, kind, tile);
        self.settle(entry, result);
    }

    fn send_to_build(&mut self, owner: PlayerId, entry: EntryId, kind: UnitType, tile: TilePosition) -> Result<(), Status> {
        self.check_requirement(owner, kind)?;
        if rules::is_addon(kind) {
            self.sites.push(Site { entry, worker: None, arrival: self.frame, tile });
            return Ok(());
        }
        let worker = self.selected_one(owner, |u| rules::is_worker(u.kind) && u.is_complete()).ok_or(Status::Rejected)?;
        // A new order replaces a site the same worker had not reached yet.
        self.abandon_site(worker);
        self.world[worker].busy_until = u32::MAX;
        self.sites.push(Site { entry, worker: Some(worker), arrival: self.frame + WORKER_WALK_FRAMES, tile });
        Ok(())
    }

    /// Research or upgrade in the selected building, which is busy until it finishes.
    fn research(&mut self, owner: PlayerId, item: Item, level: u8, cost: u16, time: u16) {
        let entry = self.new_entry(owner, item, Source::Research, level, Precision::Approximate(Approximation::Timing));
        let result = self.start_research(owner, item, level, cost).map(|building| {
            let done = self.frame + u32::from(time);
            self.research.insert(building, Research { entry, done });
            self.start(entry, done);
        });
        self.settle(entry, result);
    }

    /// Pays a research, and returns the building that does it.
    fn start_research(&mut self, owner: PlayerId, item: Item, level: u8, cost: u16) -> Result<UnitId, Status> {
        let rule = replay::tech::rule(item, level.max(1));
        let can_research = |u: &Unit| u.is_complete() && rule.requires.iter().any(|&r| replay::tech::counts_as(u.kind, r));
        let building = self.selected_one(owner, can_research).ok_or(Status::Impossible)?;
        if self.research.contains_key(&building) || self.queues.get(&building).is_some_and(|q| !q.orders.is_empty()) {
            return Err(Status::Rejected);
        }
        self.pay(owner, research_cost(cost))?;
        Ok(building)
    }
}

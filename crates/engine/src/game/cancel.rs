//! The commands that cancel something.

use replay::build_order::{Item, Source};
use replay::data;
use replay::header::Race;
use replay::ids::UnitType;

use crate::rules;
use crate::world::{PlayerId, Resources, Unit, UnitState};

use super::orders::{cost_of, research_cost};
use super::{DRONE_SUPPLY_X2, Game, REMOVAL_DELAY};

/// Cancel train slot meaning "the last order" (PRD-CAN-001).
const LAST_SLOT: u8 = 254;

/// How much of a cost comes back, rounded down.
#[derive(Debug, Clone, Copy)]
enum Refund {
    Full,
    ThreeQuarters,
}

impl Refund {
    fn of(self, amount: i32) -> i32 {
        match self {
            Refund::Full => amount,
            Refund::ThreeQuarters => amount * 3 / 4,
        }
    }
}

impl Game {
    fn refund(&mut self, owner: PlayerId, cost: Resources, share: Refund) {
        let stock = &mut self.world[owner].stock;
        stock.minerals += share.of(cost.minerals);
        stock.gas += share.of(cost.gas);
    }

    /// Cancel train: the slot names the order in the selected building's queue. A trained unit's full cost
    /// comes back (PRD-CAN-001, PRD-CAN-002).
    pub(super) fn cancel_train(&mut self, owner: PlayerId, slot: u8) {
        let Some(building) = self.selected_one(owner, |u| u.is_complete() && rules::is_producer(u.kind)) else { return };
        let Some(queue) = self.queues.get_mut(&building) else { return };
        let Some(last) = queue.orders.len().checked_sub(1) else { return };
        let i = if slot == LAST_SLOT { last } else { slot.into() };
        let Some(entry) = queue.orders.remove(i) else { return };
        let current = if i == 0 { queue.current.take() } else { None };
        if let Some(production) = current {
            self.world.remove(production.unit, self.frame, REMOVAL_DELAY);
            self.made_by.remove(&production.unit);
            self.world.free_supply(owner, rules::supply_x2(self.world[production.unit].kind));
        }
        if let Item::Unit(kind) = self.entry(entry).item
            && let Some(data) = data::unit(kind)
        {
            self.refund(owner, cost_of(data), Refund::Full);
        }
        self.cancel_entry(entry);
    }

    /// Cancel a building under construction (75 %), an egg (full cost, back to a larva), or a building morph
    /// (75 %, back to what it was) (PRD-CAN-003, LRV-MOR-004, CON-CAN-001).
    pub(super) fn cancel_making(&mut self, owner: PlayerId) {
        let is_being_made = |u: &Unit| matches!(u.state, UnitState::Building { .. } | UnitState::Egg { .. });
        let Some(unit) = self.selected_one(owner, is_being_made) else { return };
        let Some(&entry) = self.made_by.get(&unit) else { return };
        let (Item::Unit(kind) | Item::Building(kind)) = self.entry(entry).item else { return };
        let Some(data) = data::unit(kind) else { return };
        // What it goes back to; `None` if it disappears.
        let before = if let UnitState::Egg { count, .. } = self.world[unit].state {
            self.refund(owner, cost_of(data), Refund::Full);
            self.world.free_supply(owner, data.supply_x2 * u16::from(count));
            Some(UnitType::LARVA)
        } else {
            self.refund(owner, cost_of(data), Refund::ThreeQuarters);
            if self.entry(entry).source == Source::BuildingMorph {
                Some(rules::building_before_morph(kind).unwrap_or(kind))
            } else if self.is_race(owner, Race::Zerg) {
                self.world[owner].supply_used_x2 += DRONE_SUPPLY_X2;
                Some(UnitType::DRONE)
            } else {
                None
            }
        };
        if let Some(before) = before {
            self.world[unit].kind = before;
            self.world[unit].state = UnitState::Complete;
        } else {
            self.world.remove(unit, self.frame, REMOVAL_DELAY);
        }
        self.made_by.remove(&unit);
        self.cancel_entry(entry);
    }

    /// Cancel research or upgrade: the full cost comes back (PRD-CAN-002).
    pub(super) fn cancel_research(&mut self, owner: PlayerId) {
        let Some(building) = self.selected_one(owner, Unit::is_complete) else { return };
        let Some(research) = self.research.remove(&building) else { return };
        let level = self.entry(research.entry).level;
        let cost = match self.entry(research.entry).item {
            Item::Tech(id) => data::tech(id).map_or(0, |d| d.cost),
            Item::Upgrade(id) => data::upgrade(id).map_or(0, |d| d.cost_at(level)),
            _ => 0,
        };
        self.refund(owner, research_cost(cost), Refund::Full);
        self.cancel_entry(research.entry);
    }
}

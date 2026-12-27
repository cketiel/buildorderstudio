//! The state of a game: players and units.

use std::ops::{Index, IndexMut};

use replay::header::Race;
use replay::ids::UnitType;
use replay::position::Position;

use crate::rules;
use crate::slots::{Place, Slots};

/// Identifies a unit of a [`World`], in creation order. Not the game's unit tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnitId(usize);

impl UnitId {
    /// Its place in [`World::units`].
    pub fn index(self) -> usize {
        self.0
    }
}

/// Identifies a player of a [`World`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlayerId(usize);

impl PlayerId {
    /// Its place in [`World::players`].
    pub fn index(self) -> usize {
        self.0
    }
}

/// Minerals and gas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Resources {
    /// Minerals.
    pub minerals: i32,
    /// Vespene gas.
    pub gas: i32,
}

/// What a unit is doing, as far as the engine models it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitState {
    /// Finished and in play.
    Complete,
    /// Being made.
    Building {
        /// Frame it becomes complete.
        done: u32,
    },
    /// An egg.
    Egg {
        /// What hatches.
        into: UnitType,
        /// How many hatch.
        count: u8,
        /// Frame it hatches.
        done: u32,
    },
    /// Gone (used, morphed away, cancelled or dead).
    Removed,
}

/// A unit or building.
#[derive(Debug, Clone)]
pub struct Unit {
    /// Its type now.
    pub kind: UnitType,
    /// Player it belongs to.
    pub owner: PlayerId,
    /// What it is doing.
    pub state: UnitState,
    /// Frame the unit was created.
    pub born: u32,
    /// Hatchery a larva belongs to.
    pub parent: Option<UnitId>,
    /// Centre, where known (buildings, and the town halls of the start).
    pub position: Option<Position>,
    /// A worker taken from gathering (building, or walking to a site) until this frame.
    pub busy_until: u32,
    /// Place in the game's unit table, while the unit holds one.
    pub(crate) place: Option<Place>,
}

impl Unit {
    /// Whether it is in play or being made.
    pub fn is_alive(&self) -> bool {
        self.state != UnitState::Removed
    }

    /// Whether it is finished and in play.
    pub fn is_complete(&self) -> bool {
        self.state == UnitState::Complete
    }
}

/// A player and what they have.
#[derive(Debug, Clone)]
pub struct Player {
    /// Index of the player in the replay header.
    pub header_index: usize,
    /// Race played.
    pub race: Race,
    /// What the player can spend.
    pub stock: Resources,
    /// Gathered since the start.
    pub gathered: Resources,
    /// Supply used, in half units.
    pub supply_used_x2: u16,
    /// Frame the player left, if they did.
    pub left_frame: Option<u32>,
}

impl Player {
    /// Minerals a worker brings.
    pub(crate) fn add_minerals(&mut self, amount: i32) {
        self.stock.minerals += amount;
        self.gathered.minerals += amount;
    }

    /// Gas a worker brings.
    pub(crate) fn add_gas(&mut self, amount: i32) {
        self.stock.gas += amount;
        self.gathered.gas += amount;
    }
}

/// Every unit of the game, in creation order, and every player.
#[derive(Debug, Clone, Default)]
pub struct World {
    /// The players, by [`PlayerId::index`].
    pub players: Vec<Player>,
    /// The units, by [`UnitId::index`]; the ones that are gone stay.
    pub units: Vec<Unit>,
    pub(crate) slots: Slots,
}

/// The supply cap, in half units (SUP-CNT-004).
pub const MAX_SUPPLY_X2: u16 = 400;

impl World {
    /// A world with no units yet, whose unit table has `unit_limit` places.
    pub(crate) fn new(unit_limit: u32) -> Self {
        World { slots: Slots::new(unit_limit), ..World::default() }
    }

    pub(crate) fn add_player(&mut self, player: Player) -> PlayerId {
        self.players.push(player);
        PlayerId(self.players.len() - 1)
    }

    /// Every player's id.
    pub fn player_ids(&self) -> impl Iterator<Item = PlayerId> + use<> {
        (0..self.players.len()).map(PlayerId)
    }

    /// Every unit's id, the ones that are gone included.
    pub fn unit_ids(&self) -> impl Iterator<Item = UnitId> + use<> {
        (0..self.units.len()).map(UnitId)
    }

    /// A new unit, in the next free place of the unit table.
    pub(crate) fn add_unit(&mut self, kind: UnitType, owner: PlayerId, state: UnitState, born: u32) -> UnitId {
        let id = UnitId(self.units.len());
        let place = self.slots.take(Some(id));
        self.units.push(Unit { kind, owner, state, born, parent: None, position: None, busy_until: 0, place });
        id
    }

    /// A new unit in a given place of the unit table, that a map unit held: a refinery is the geyser it
    /// stands on, morphed, and keeps its place and generation (MDL-WLD-021b).
    pub(crate) fn add_unit_at(&mut self, place: Place, kind: UnitType, owner: PlayerId, state: UnitState, born: u32) -> UnitId {
        let id = UnitId(self.units.len());
        self.slots.set_holder(place, Some(id));
        self.units.push(Unit { kind, owner, state, born, parent: None, position: None, busy_until: 0, place: Some(place) });
        id
    }

    /// Adds a Larva to a Hatchery.
    pub(crate) fn add_larva(&mut self, hatchery: UnitId, born: u32) {
        let larva = self.add_unit(UnitType::LARVA, self[hatchery].owner, UnitState::Complete, born);
        self[larva].parent = Some(hatchery);
    }

    /// Takes a unit out of play. Its place comes back after `delay` frames: its death animation, or 1 frame
    /// for a unit removed without dying (MDL-WLD-021a).
    pub(crate) fn remove(&mut self, id: UnitId, frame: u32, delay: u32) {
        let unit = &mut self[id];
        unit.state = UnitState::Removed;
        if let Some(place) = unit.place.take() {
            self.slots.release(place, frame + delay);
        }
    }

    /// Units of a player that are in play or being made.
    pub fn units_of(&self, owner: PlayerId) -> impl Iterator<Item = (UnitId, &Unit)> {
        self.unit_ids().zip(&self.units).filter(move |(_, u)| u.owner == owner && u.is_alive())
    }

    /// Supply provided by a player's finished providers, in half units, up to the cap (SUP-CNT-003).
    pub fn supply_provided_x2(&self, owner: PlayerId) -> u16 {
        let provided = self.units_of(owner).filter(|(_, u)| u.is_complete()).map(|(_, u)| rules::provided_supply_x2(u.kind));
        provided.fold(0, u16::saturating_add).min(MAX_SUPPLY_X2)
    }

    /// Whether a player has supply for a unit that takes `need_x2` half units.
    pub fn has_supply(&self, owner: PlayerId, need_x2: u16) -> bool {
        need_x2 == 0 || self[owner].supply_used_x2 + need_x2 <= self.supply_provided_x2(owner)
    }

    pub(crate) fn free_supply(&mut self, owner: PlayerId, supply_x2: u16) {
        let used = &mut self[owner].supply_used_x2;
        *used = used.saturating_sub(supply_x2);
    }
}

impl Index<UnitId> for World {
    type Output = Unit;

    fn index(&self, id: UnitId) -> &Unit {
        &self.units[id.0]
    }
}

impl IndexMut<UnitId> for World {
    fn index_mut(&mut self, id: UnitId) -> &mut Unit {
        &mut self.units[id.0]
    }
}

impl Index<PlayerId> for World {
    type Output = Player;

    fn index(&self, id: PlayerId) -> &Player {
        &self.players[id.0]
    }
}

impl IndexMut<PlayerId> for World {
    fn index_mut(&mut self, id: PlayerId) -> &mut Player {
        &mut self.players[id.0]
    }
}

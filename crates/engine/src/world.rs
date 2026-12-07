//! The state of a game: players and units.

use crate::slots::Slots;
use replay::data;
use replay::header::Race;

/// Index of a unit in [`World::units`]. Not the game's unit tag.
pub type UnitId = usize;

/// What a unit is doing, as far as the engine models it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitState {
    /// Finished and in play.
    Complete,
    /// Being made; becomes complete on `done`.
    Building { done: u32 },
    /// An egg turning into `into` (`count` units) on `done`.
    Egg { into: u16, count: u8, done: u32 },
    /// Gone (used, morphed away, cancelled or dead).
    Removed,
}

#[derive(Debug, Clone)]
pub struct Unit {
    pub kind: u16,
    pub owner: usize,
    pub state: UnitState,
    /// Frame the unit was created.
    pub born: u32,
    /// Hatchery a larva belongs to.
    pub parent: Option<UnitId>,
    /// Centre, in pixels, where known (town halls and refineries).
    pub pos: (i32, i32),
    /// A worker taken from gathering (building, or walking to a site) until this frame.
    pub busy_until: u32,
    /// Place in the game's unit table, while the unit holds one.
    pub place: Option<u16>,
}

impl Unit {
    pub fn alive(&self) -> bool {
        self.state != UnitState::Removed
    }

    pub fn complete(&self) -> bool {
        self.state == UnitState::Complete
    }
}

#[derive(Debug, Clone)]
pub struct Player {
    /// Index of the player in the replay header.
    pub slot: usize,
    pub race: Race,
    pub minerals: i32,
    pub gas: i32,
    /// Supply used, in half units.
    pub supply_used: u16,
    /// Whether the player still plays.
    pub active: bool,
    /// Minerals and gas gathered since the start.
    pub gathered: (i32, i32),
}

/// Every unit of the game, in creation order, and every player.
#[derive(Debug, Clone, Default)]
pub struct World {
    pub players: Vec<Player>,
    pub units: Vec<Unit>,
    pub slots: Slots,
}

/// The supply cap, in half units (SUP-CNT-004).
pub const MAX_SUPPLY: u16 = 400;

impl World {
    /// A new unit, in the next free place of the unit table.
    pub fn add_unit(&mut self, kind: u16, owner: usize, state: UnitState, born: u32) -> UnitId {
        let id = self.units.len();
        let place = self.slots.take(Some(id));
        self.units.push(Unit { kind, owner, state, born, parent: None, pos: (0, 0), busy_until: 0, place });
        id
    }

    /// A new unit in a given place of the unit table, that a map unit held: a refinery is the geyser it
    /// stands on, morphed, and keeps its place and generation (MDL-WLD-021b).
    pub fn add_unit_at(&mut self, kind: u16, owner: usize, state: UnitState, born: u32, place: u16) -> UnitId {
        let id = self.units.len();
        self.slots.set_holder(place, Some(id));
        self.units.push(Unit { kind, owner, state, born, parent: None, pos: (0, 0), busy_until: 0, place: Some(place) });
        id
    }

    /// Takes a unit out of play. Its place comes back after `delay` frames: its death animation, or 1 frame
    /// for a unit removed without dying (MDL-WLD-021a).
    pub fn remove(&mut self, id: UnitId, frame: u32, delay: u32) {
        let u = &mut self.units[id];
        u.state = UnitState::Removed;
        if let Some(place) = u.place.take() {
            self.slots.release(place, frame, delay);
        }
    }

    /// Units of a player that are in play or being made.
    pub fn units_of(&self, owner: usize) -> impl Iterator<Item = (UnitId, &Unit)> {
        self.units.iter().enumerate().filter(move |(_, u)| u.owner == owner && u.alive())
    }

    /// Supply provided by a player's finished providers, in half units, up to the cap (SUP-CNT-003).
    pub fn supply_provided(&self, owner: usize) -> u16 {
        let sum: u32 = self.units_of(owner).filter(|(_, u)| u.complete()).map(|(_, u)| provides(u.kind) as u32).sum();
        sum.min(MAX_SUPPLY as u32) as u16
    }

    /// Whether a player has supply for a unit that takes `need` half units.
    pub fn has_supply(&self, owner: usize, need: u16) -> bool {
        need == 0 || self.players[owner].supply_used + need <= self.supply_provided(owner)
    }
}

/// Supply a finished unit provides, in half units. Lair and Hive keep the Hatchery's (`units.dat`).
pub fn provides(kind: u16) -> u16 {
    match kind {
        132 | 133 => 2,
        _ => data::unit(kind).map_or(0, |d| d.provides_x2),
    }
}

/// Size of a building, in tiles: `units.dat`, `staredit_placement_size` (in pixels) divided by 32.
pub fn placement(kind: u16) -> (i32, i32) {
    match kind {
        106 => (4, 3),
        107 => (2, 2),
        108 => (2, 2),
        109 => (3, 2),
        110 => (4, 2),
        111 => (4, 3),
        112 => (3, 2),
        113 => (4, 3),
        114 => (4, 3),
        115 => (2, 2),
        116 => (4, 3),
        117 => (2, 2),
        118 => (2, 2),
        119 => (3, 2),
        120 => (2, 2),
        121 => (3, 3),
        122 => (4, 3),
        123 => (3, 2),
        124 => (2, 2),
        125 => (3, 2),
        126 => (3, 2),
        127 => (3, 2),
        128 => (1, 1),
        129 => (1, 1),
        130 => (4, 3),
        131 => (4, 3),
        132 => (4, 3),
        133 => (4, 3),
        134 => (2, 2),
        135 => (3, 2),
        136 => (4, 2),
        137 => (2, 2),
        138 => (3, 2),
        139 => (3, 2),
        140 => (3, 2),
        141 => (2, 2),
        142 => (3, 2),
        143 => (2, 2),
        144 => (2, 2),
        145 => (3, 3),
        146 => (2, 2),
        147 => (5, 3),
        148 => (5, 3),
        149 => (4, 2),
        150 => (2, 2),
        151 => (3, 2),
        152 => (3, 2),
        153 => (1, 1),
        154 => (4, 3),
        155 => (3, 2),
        156 => (2, 2),
        157 => (4, 2),
        158 => (4, 3),
        159 => (3, 2),
        160 => (4, 3),
        161 => (3, 3),
        162 => (2, 2),
        163 => (3, 2),
        164 => (3, 2),
        165 => (3, 2),
        166 => (3, 2),
        167 => (4, 3),
        168 => (4, 3),
        169 => (3, 2),
        170 => (3, 2),
        171 => (3, 2),
        172 => (3, 2),
        173 => (4, 3),
        174 => (7, 3),
        175 => (5, 4),
        _ => (1, 1),
    }
}

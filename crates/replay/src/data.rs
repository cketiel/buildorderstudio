//! Game data the build order needs: units, buildings, techs and upgrades.
//!
//! IDs are the standard Brood War ones, shared with BWAPI and screp.
//!
//! Times are in game frames (42 ms per frame at Fastest speed). They are the
//! game's production times, so any completion time derived from them is an
//! estimate: it ignores worker travel, resource shortages and so on.

use crate::header::Race;
use Race::{Protoss as P, Terran as T, Zerg as Z};

/// Whether an entry is a unit or a building.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Unit,
    Building,
}

/// A unit or a building.
#[derive(Debug)]
pub struct UnitData {
    pub id: u16,
    pub name: &'static str,
    pub race: Race,
    pub kind: Kind,
    pub minerals: u16,
    pub gas: u16,
    /// Supply taken by one order, in half units (a pair of zerglings = 2).
    pub supply_x2: u16,
    /// Supply provided, in half units.
    pub provides_x2: u16,
    /// Build time, in frames.
    pub time: u16,
    /// Building that must exist first (0 = none).
    pub requires: u16,
}

/// A tech or an upgrade.
#[derive(Debug)]
pub struct ResearchData {
    pub id: u8,
    pub name: &'static str,
    pub race: Race,
    /// Mineral cost of the first level (the gas cost is the same).
    pub cost: u16,
    /// Cost increase for each further level (3-level upgrades only).
    pub cost_factor: u16,
    /// Research time of the first level, in frames.
    pub time: u16,
}

/// Research time increase per level for 3-level upgrades, in frames.
const UPGRADE_TIME_FACTOR: u16 = 480;

impl ResearchData {
    /// The game's own entry of this upgrade (`upgrades.dat`).
    fn game(&self) -> Option<&'static crate::game_types::UpgradeStats> {
        // Techs and upgrades share their IDs: only an entry of `UPGRADES`.
        UPGRADES.iter().any(|u| std::ptr::eq(u, self)).then(|| crate::game_tables::UPGRADES.get(self.id as usize)).flatten()
    }

    /// Levels the upgrade has (1 for a single-level one), from `upgrades.dat`.
    pub fn max_level(&self) -> u8 {
        self.game().map_or(1, |g| g.max_level.max(1))
    }

    /// Mineral cost of a level: 1–3, or 0 for no level (`upgrades.dat`:
    /// base + (level − 1) × factor).
    pub fn cost_at(&self, level: u8) -> u16 {
        let k = level.saturating_sub(1) as u32;
        self.game().map_or(self.cost, |g| (g.minerals.0 + k * g.minerals.1) as u16)
    }

    /// Gas cost of a level (`upgrades.dat`).
    pub fn gas_at(&self, level: u8) -> u16 {
        let k = level.saturating_sub(1) as u32;
        self.game().map_or(self.cost, |g| (g.gas.0 + k * g.gas.1) as u16)
    }

    /// Research time of a level, in frames (`upgrades.dat`).
    pub fn time_at(&self, level: u8) -> u16 {
        let k = level.saturating_sub(1) as u32;
        let fallback = self.time + k as u16 * if self.cost_factor > 0 { UPGRADE_TIME_FACTOR } else { 0 };
        self.game().map_or(fallback, |g| (g.time.0 + k * g.time.1) as u16)
    }
}

/// Whether one order of the unit makes two (Zergling, Scourge), from the
/// flags of `units.dat`.
pub fn two_per_order(id: u16) -> bool {
    stats(id).is_some_and(|s| s.has(crate::game_types::FLAG_TWO_PER_EGG))
}

/// The game's own entry of a unit or building (`units.dat`).
pub fn stats(id: u16) -> Option<&'static crate::game_types::UnitStats> {
    crate::game_tables::UNITS.get(id as usize)
}

/// Unit entry. `s` is the supply in whole units.
#[allow(clippy::too_many_arguments)] // one positional row per unit keeps the table readable
const fn u(id: u16, name: &'static str, race: Race, m: u16, g: u16, s: u16, time: u16, requires: u16) -> UnitData {
    UnitData { id, name, race, kind: Kind::Unit, minerals: m, gas: g, supply_x2: s * 2, provides_x2: 0, time, requires }
}

/// Building entry.
const fn b(id: u16, name: &'static str, race: Race, m: u16, g: u16, time: u16, requires: u16) -> UnitData {
    UnitData { id, name, race, kind: Kind::Building, minerals: m, gas: g, supply_x2: 0, provides_x2: 0, time, requires }
}

/// Adds the supply an entry provides, in whole units.
const fn with_supply(mut d: UnitData, provides: u16) -> UnitData {
    d.provides_x2 = provides * 2;
    d
}

pub const UNITS: &[UnitData] = &[
    // Terran
    u(0, "Marine", T, 50, 0, 1, 360, 111),
    u(1, "Ghost", T, 25, 75, 1, 750, 117),
    u(2, "Vulture", T, 75, 0, 2, 450, 113),
    u(3, "Goliath", T, 100, 50, 2, 600, 123),
    u(5, "Siege Tank", T, 150, 100, 2, 750, 120),
    u(7, "SCV", T, 50, 0, 1, 300, 0),
    u(8, "Wraith", T, 150, 100, 2, 900, 114),
    u(9, "Science Vessel", T, 100, 225, 2, 1200, 116),
    u(11, "Dropship", T, 100, 100, 2, 750, 115),
    u(12, "Battlecruiser", T, 400, 300, 6, 2000, 118),
    u(14, "Nuclear Missile", T, 200, 200, 8, 1500, 108),
    u(32, "Firebat", T, 50, 25, 1, 360, 112),
    u(34, "Medic", T, 50, 25, 1, 450, 112),
    u(58, "Valkyrie", T, 250, 125, 3, 750, 123),
    // Zerg (one order yields a pair of zerglings or scourges)
    u(37, "Zergling", Z, 50, 0, 1, 420, 142),
    u(38, "Hydralisk", Z, 75, 25, 1, 420, 135),
    u(39, "Ultralisk", Z, 200, 200, 4, 900, 140),
    u(41, "Drone", Z, 50, 0, 1, 300, 0),
    with_supply(u(42, "Overlord", Z, 100, 0, 0, 600, 0), 8),
    u(43, "Mutalisk", Z, 100, 100, 2, 600, 141),
    u(44, "Guardian", Z, 50, 100, 2, 600, 137),
    u(45, "Queen", Z, 100, 100, 2, 750, 138),
    u(46, "Defiler", Z, 50, 150, 2, 750, 136),
    u(47, "Scourge", Z, 25, 75, 1, 450, 141),
    u(50, "Infested Terran", Z, 100, 50, 1, 600, 130),
    u(62, "Devourer", Z, 150, 50, 2, 600, 137),
    u(103, "Lurker", Z, 50, 100, 2, 600, 135),
    // Protoss
    u(60, "Corsair", P, 150, 100, 2, 600, 167),
    u(61, "Dark Templar", P, 125, 100, 2, 750, 165),
    u(63, "Dark Archon", P, 0, 0, 4, 300, 0),
    u(64, "Probe", P, 50, 0, 1, 300, 0),
    u(65, "Zealot", P, 100, 0, 2, 600, 160),
    u(66, "Dragoon", P, 125, 50, 2, 750, 164),
    u(67, "High Templar", P, 50, 150, 2, 750, 165),
    u(68, "Archon", P, 0, 0, 4, 300, 0),
    u(69, "Shuttle", P, 200, 0, 2, 900, 155),
    u(70, "Scout", P, 275, 125, 3, 1200, 167),
    u(71, "Arbiter", P, 100, 350, 4, 2400, 170),
    u(72, "Carrier", P, 350, 250, 6, 2100, 169),
    u(83, "Reaver", P, 200, 100, 4, 1050, 171),
    u(84, "Observer", P, 25, 75, 1, 600, 159),
    // Terran buildings
    with_supply(b(106, "Command Center", T, 400, 0, 1800, 0), 10),
    b(107, "Comsat Station", T, 50, 50, 600, 112),
    b(108, "Nuclear Silo", T, 100, 100, 1200, 117),
    with_supply(b(109, "Supply Depot", T, 100, 0, 600, 0), 8),
    b(110, "Refinery", T, 100, 0, 600, 0),
    b(111, "Barracks", T, 150, 0, 1200, 0),
    b(112, "Academy", T, 150, 0, 1200, 111),
    b(113, "Factory", T, 200, 100, 1200, 111),
    b(114, "Starport", T, 150, 100, 1050, 113),
    b(115, "Control Tower", T, 50, 50, 600, 114),
    b(116, "Science Facility", T, 100, 150, 900, 114),
    b(117, "Covert Ops", T, 50, 50, 600, 116),
    b(118, "Physics Lab", T, 50, 50, 600, 116),
    b(120, "Machine Shop", T, 50, 50, 600, 113),
    b(122, "Engineering Bay", T, 125, 0, 900, 0),
    b(123, "Armory", T, 100, 50, 1200, 113),
    b(124, "Missile Turret", T, 75, 0, 450, 122),
    b(125, "Bunker", T, 100, 0, 450, 111),
    // Zerg buildings
    with_supply(b(131, "Hatchery", Z, 300, 0, 1800, 0), 1),
    b(132, "Lair", Z, 150, 100, 1500, 142),
    b(133, "Hive", Z, 200, 150, 1800, 138),
    b(134, "Nydus Canal", Z, 150, 0, 600, 133),
    b(135, "Hydralisk Den", Z, 100, 50, 600, 142),
    b(136, "Defiler Mound", Z, 100, 100, 900, 133),
    b(137, "Greater Spire", Z, 100, 150, 1800, 133),
    b(138, "Queen's Nest", Z, 150, 100, 900, 132),
    b(139, "Evolution Chamber", Z, 75, 0, 600, 0),
    b(140, "Ultralisk Cavern", Z, 150, 200, 1200, 133),
    b(141, "Spire", Z, 200, 150, 1800, 132),
    b(142, "Spawning Pool", Z, 200, 0, 1200, 0),
    b(143, "Creep Colony", Z, 75, 0, 300, 0),
    b(144, "Spore Colony", Z, 50, 0, 300, 139),
    b(146, "Sunken Colony", Z, 50, 0, 300, 142),
    b(149, "Extractor", Z, 50, 0, 600, 0),
    // Protoss buildings
    with_supply(b(154, "Nexus", P, 400, 0, 1800, 0), 9),
    b(155, "Robotics Facility", P, 200, 200, 1200, 164),
    with_supply(b(156, "Pylon", P, 100, 0, 450, 0), 8),
    b(157, "Assimilator", P, 100, 0, 600, 0),
    b(159, "Observatory", P, 50, 100, 450, 155),
    b(160, "Gateway", P, 150, 0, 900, 0),
    b(162, "Photon Cannon", P, 150, 0, 750, 166),
    b(163, "Citadel of Adun", P, 150, 100, 900, 164),
    b(164, "Cybernetics Core", P, 200, 0, 900, 160),
    b(165, "Templar Archives", P, 150, 200, 900, 163),
    b(166, "Forge", P, 150, 0, 600, 0),
    b(167, "Stargate", P, 150, 150, 1050, 164),
    b(169, "Fleet Beacon", P, 300, 200, 900, 167),
    b(170, "Arbiter Tribunal", P, 200, 150, 900, 165),
    b(171, "Robotics Support Bay", P, 150, 100, 450, 155),
    b(172, "Shield Battery", P, 100, 0, 450, 160),
];

/// Single-level tech or upgrade.
const fn r(id: u8, name: &'static str, race: Race, cost: u16, time: u16) -> ResearchData {
    ResearchData { id, name, race, cost, cost_factor: 0, time }
}

/// 3-level upgrade: the cost grows by `factor` per level and the time by
/// [`UPGRADE_TIME_FACTOR`] frames.
const fn lv(id: u8, name: &'static str, race: Race, cost: u16, factor: u16) -> ResearchData {
    ResearchData { id, name, race, cost, cost_factor: factor, time: 4000 }
}

// Costs and times from BWAPI: bwapi/BWAPILIB/Source/TechType.cpp.
pub const TECHS: &[ResearchData] = &[
    r(0x00, "Stim Packs", T, 100, 1200),
    r(0x01, "Lockdown", T, 200, 1500),
    r(0x02, "EMP Shockwave", T, 200, 1800),
    r(0x03, "Spider Mines", T, 100, 1200),
    r(0x05, "Tank Siege Mode", T, 150, 1200),
    r(0x07, "Irradiate", T, 200, 1200),
    r(0x08, "Yamato Gun", T, 100, 1800),
    r(0x09, "Cloaking Field", T, 150, 1500),
    r(0x0a, "Personnel Cloaking", T, 100, 1200),
    r(0x0b, "Burrowing", Z, 100, 1200),
    r(0x0d, "Spawn Broodlings", Z, 100, 1200),
    r(0x0f, "Plague", Z, 200, 1500),
    r(0x10, "Consume", Z, 100, 1500),
    r(0x11, "Ensnare", Z, 100, 1200),
    r(0x13, "Psionic Storm", P, 200, 1800),
    r(0x14, "Hallucination", P, 150, 1200),
    r(0x15, "Recall", P, 150, 1800),
    r(0x16, "Stasis Field", P, 150, 1500),
    r(0x18, "Restoration", T, 100, 1200),
    r(0x19, "Disruption Web", P, 200, 1200),
    r(0x1b, "Mind Control", P, 200, 1800),
    r(0x1e, "Optical Flare", T, 100, 1800),
    r(0x1f, "Maelstrom", P, 100, 1500),
    r(0x20, "Lurker Aspect", Z, 200, 1800),
];

// Costs and times from BWAPI: bwapi/BWAPILIB/Source/UpgradeType.cpp.
pub static UPGRADES: &[ResearchData] = &[
    lv(0x00, "Terran Infantry Armor", T, 100, 75),
    lv(0x01, "Terran Vehicle Plating", T, 100, 75),
    lv(0x02, "Terran Ship Plating", T, 150, 75),
    lv(0x03, "Zerg Carapace", Z, 150, 75),
    lv(0x04, "Zerg Flyer Carapace", Z, 150, 75),
    lv(0x05, "Protoss Ground Armor", P, 100, 75),
    lv(0x06, "Protoss Air Armor", P, 150, 75),
    lv(0x07, "Terran Infantry Weapons", T, 100, 75),
    lv(0x08, "Terran Vehicle Weapons", T, 100, 75),
    lv(0x09, "Terran Ship Weapons", T, 100, 50),
    lv(0x0a, "Zerg Melee Attacks", Z, 100, 50),
    lv(0x0b, "Zerg Missile Attacks", Z, 100, 50),
    lv(0x0c, "Zerg Flyer Attacks", Z, 100, 75),
    lv(0x0d, "Protoss Ground Weapons", P, 100, 50),
    lv(0x0e, "Protoss Air Weapons", P, 100, 75),
    lv(0x0f, "Protoss Plasma Shields", P, 200, 100),
    r(0x10, "U-238 Shells", T, 150, 1500),
    r(0x11, "Ion Thrusters", T, 100, 1500),
    r(0x13, "Titan Reactor", T, 150, 2500),
    r(0x14, "Ocular Implants", T, 100, 2500),
    r(0x15, "Moebius Reactor", T, 150, 2500),
    r(0x16, "Apollo Reactor", T, 200, 2500),
    r(0x17, "Colossus Reactor", T, 150, 2500),
    r(0x18, "Ventral Sacs", Z, 200, 2400),
    r(0x19, "Antennae", Z, 150, 2000),
    r(0x1a, "Pneumatized Carapace", Z, 150, 2000),
    r(0x1b, "Metabolic Boost", Z, 100, 1500),
    r(0x1c, "Adrenal Glands", Z, 200, 1500),
    r(0x1d, "Muscular Augments", Z, 150, 1500),
    r(0x1e, "Grooved Spines", Z, 150, 1500),
    r(0x1f, "Gamete Meiosis", Z, 150, 2500),
    r(0x20, "Metasynaptic Node", Z, 150, 2500),
    r(0x21, "Singularity Charge", P, 150, 2500),
    r(0x22, "Leg Enhancements", P, 150, 2000),
    r(0x23, "Scarab Damage", P, 200, 2500),
    r(0x24, "Reaver Capacity", P, 200, 2500),
    r(0x25, "Gravitic Drive", P, 200, 2500),
    r(0x26, "Sensor Array", P, 150, 2000),
    r(0x27, "Gravitic Boosters", P, 150, 2000),
    r(0x28, "Khaydarin Amulet", P, 150, 2500),
    r(0x29, "Apial Sensors", P, 100, 2500),
    r(0x2a, "Gravitic Thrusters", P, 200, 2500),
    r(0x2b, "Carrier Capacity", P, 100, 1500),
    r(0x2c, "Khaydarin Core", P, 150, 2500),
    r(0x2f, "Argus Jewel", P, 100, 2500),
    r(0x31, "Argus Talisman", P, 150, 2500),
    r(0x33, "Caduceus Reactor", T, 150, 2500),
    r(0x34, "Chitinous Plating", Z, 150, 2000),
    r(0x35, "Anabolic Synthesis", Z, 200, 2000),
    r(0x36, "Charon Boosters", T, 100, 2000),
];

/// Looks up a unit or building by ID.
pub fn unit(id: u16) -> Option<&'static UnitData> {
    UNITS.iter().find(|d| d.id == id)
}

/// Looks up a tech by ID.
pub fn tech(id: u8) -> Option<&'static ResearchData> {
    TECHS.iter().find(|d| d.id == id)
}

/// Looks up an upgrade by ID.
pub fn upgrade(id: u8) -> Option<&'static ResearchData> {
    UPGRADES.iter().find(|d| d.id == id)
}

/// Worker unit ID of a race.
pub fn worker(race: Race) -> u16 {
    match race {
        Race::Terran => 7,
        Race::Protoss => 64,
        _ => 41,
    }
}

/// Supply available at the start, in half units (main building plus overlord).
pub fn start_supply_cap_x2(race: Race) -> u16 {
    match race {
        Race::Terran => 20,
        Race::Protoss => 18,
        _ => 18,
    }
}

// --- Timing measured on the game (docs/engine/mechanics/production.md) --------------------------------------

/// A trained unit completes this many frames after its `time` (PRD-CST-006: every trained unit of 25 replays).
pub const UNIT_FINISH_FRAMES: u32 = 1;
/// The next order of a production queue starts this many frames after the previous one completes.
pub const NEXT_IN_QUEUE_FRAMES: u32 = 1;
/// A Protoss building's warp-in: it completes this many frames after its `time` (PRD-CST-007).
pub const PROTOSS_WARP_FRAMES: u32 = 71;
/// A Terran building completes this many frames after its `time`; an add-on, none (PRD-CST-007).
pub const TERRAN_FINISH_FRAMES: u32 = 2;
/// Terran add-ons.
const ADDONS: [u16; 6] = [107, 108, 115, 117, 118, 120];

/// The animation that follows an item's production time, and its length in frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finish {
    /// Nothing measured after the production time (Zerg morphs, research, add-ons).
    None,
    /// A trained unit leaves its building.
    Unit,
    /// A Protoss building warps in.
    WarpIn,
    /// A Terran building's construction ends.
    Construction,
}

impl Finish {
    pub fn frames(self) -> u32 {
        match self {
            Finish::None => 0,
            Finish::Unit => UNIT_FINISH_FRAMES,
            Finish::WarpIn => PROTOSS_WARP_FRAMES,
            Finish::Construction => TERRAN_FINISH_FRAMES,
        }
    }
}

/// What follows the production time of a unit or building. A Zerg unit morphed from a Larva is not a
/// trained unit: its egg is not measured yet.
pub fn finish(id: u16) -> Finish {
    let Some(d) = unit(id) else { return Finish::None };
    match (d.kind, d.race) {
        (Kind::Unit, Race::Zerg) => Finish::None,
        (Kind::Unit, _) => Finish::Unit,
        (Kind::Building, Race::Protoss) => Finish::WarpIn,
        (Kind::Building, Race::Terran) if !ADDONS.contains(&id) => Finish::Construction,
        _ => Finish::None,
    }
}

/// Frames from the start of a unit or building to its completion: its `time` and what follows it.
pub fn total_time(id: u16) -> u32 {
    unit(id).map_or(0, |d| d.time as u32 + finish(id).frames())
}

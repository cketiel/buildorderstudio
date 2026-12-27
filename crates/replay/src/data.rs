//! Game data the build order needs: units, buildings, techs and upgrades.
//!
//! IDs are the standard Brood War ones, shared with BWAPI and screp.
//!
//! Times are in game frames (42 ms per frame at Fastest speed). They are the
//! game's production times, so any completion time derived from them is an
//! estimate: it ignores worker travel, resource shortages and so on.

use crate::game_types::{UnitFlags, UnitStats, UpgradeStats};
use crate::header::Race;
use crate::ids::{TechType, UnitType, UpgradeType};
use Race::{Protoss as P, Terran as T, Zerg as Z};

/// Whether an entry is a unit or a building.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// It moves, or is trained.
    Unit,
    /// It is built, or morphs from a building.
    Building,
}

/// A unit or a building.
#[derive(Debug)]
pub struct UnitData {
    /// Its type.
    pub id: UnitType,
    /// English name.
    pub name: &'static str,
    /// Race that makes it.
    pub race: Race,
    /// Unit or building.
    pub kind: Kind,
    /// Minerals one order costs.
    pub minerals: u16,
    /// Gas one order costs.
    pub gas: u16,
    /// Supply taken by one order, in half units (a pair of zerglings = 2).
    pub supply_x2: u16,
    /// Supply provided, in half units.
    pub provides_x2: u16,
    /// Build time, in frames.
    pub time: u16,
    /// Building that must exist first.
    pub requires: Option<UnitType>,
}

/// A tech or an upgrade: `T` is [`TechType`] or [`UpgradeType`].
#[derive(Debug)]
pub struct ResearchData<T: 'static> {
    /// Its type.
    pub id: T,
    /// English name.
    pub name: &'static str,
    /// Race that researches it.
    pub race: Race,
    /// Mineral cost of the first level (the gas cost is the same).
    pub cost: u16,
    /// Research time of the first level, in frames.
    pub time: u16,
}

impl ResearchData<UpgradeType> {
    /// The game's own entry of this upgrade (`upgrades.dat`).
    fn game(&self) -> Option<&'static UpgradeStats> {
        crate::game_tables::UPGRADES.get(self.id.index())
    }

    /// Levels the upgrade has (1 for a single-level one), from `upgrades.dat`.
    pub fn max_level(&self) -> u8 {
        self.game().map_or(1, |g| g.max_level.max(1))
    }

    /// Mineral cost of a level: 1–3, or 0 for no level (`upgrades.dat`:
    /// base + (level − 1) × factor).
    pub fn cost_at(&self, level: u8) -> u16 {
        self.game().map_or(self.cost, |g| value_at(g.minerals, level))
    }

    /// Gas cost of a level (`upgrades.dat`).
    pub fn gas_at(&self, level: u8) -> u16 {
        self.game().map_or(self.cost, |g| value_at(g.gas, level))
    }

    /// Research time of a level, in frames (`upgrades.dat`).
    pub fn time_at(&self, level: u8) -> u16 {
        self.game().map_or(self.time, |g| value_at(g.time, level))
    }
}

/// Base plus factor for each level after the first, as `upgrades.dat` keeps costs and times.
fn value_at((base, factor): (u32, u32), level: u8) -> u16 {
    let value = base + u32::from(level.saturating_sub(1)) * factor;
    u16::try_from(value).unwrap_or(u16::MAX)
}

/// Whether one order of the unit makes two (Zergling, Scourge), from the
/// flags of `units.dat`.
pub fn two_per_order(id: UnitType) -> bool {
    stats(id).is_some_and(|s| s.flags.contains(UnitFlags::TWO_PER_EGG))
}

/// The game's own entry of a unit or building (`units.dat`).
pub fn stats(id: UnitType) -> Option<&'static UnitStats> {
    crate::game_tables::UNITS.get(id.index())
}

/// Unit entry. `s` is the supply in whole units.
#[expect(clippy::too_many_arguments, reason = "one positional row per unit keeps the table readable")]
const fn u(id: UnitType, name: &'static str, race: Race, m: u16, g: u16, s: u16, time: u16, requires: Option<UnitType>) -> UnitData {
    UnitData { id, name, race, kind: Kind::Unit, minerals: m, gas: g, supply_x2: s * 2, provides_x2: 0, time, requires }
}

/// Building entry.
const fn b(id: UnitType, name: &'static str, race: Race, m: u16, g: u16, time: u16, requires: Option<UnitType>) -> UnitData {
    UnitData { id, name, race, kind: Kind::Building, minerals: m, gas: g, supply_x2: 0, provides_x2: 0, time, requires }
}

/// Adds the supply an entry provides, in whole units.
const fn with_supply(mut d: UnitData, provides: u16) -> UnitData {
    d.provides_x2 = provides * 2;
    d
}

/// Every unit and building a build order can hold, by race.
pub const UNITS: &[UnitData] = &[
    // Terran
    u(UnitType::MARINE, "Marine", T, 50, 0, 1, 360, Some(UnitType::BARRACKS)),
    u(UnitType::GHOST, "Ghost", T, 25, 75, 1, 750, Some(UnitType::COVERT_OPS)),
    u(UnitType::VULTURE, "Vulture", T, 75, 0, 2, 450, Some(UnitType::FACTORY)),
    u(UnitType::GOLIATH, "Goliath", T, 100, 50, 2, 600, Some(UnitType::ARMORY)),
    u(UnitType::SIEGE_TANK, "Siege Tank", T, 150, 100, 2, 750, Some(UnitType::MACHINE_SHOP)),
    u(UnitType::SCV, "SCV", T, 50, 0, 1, 300, None),
    u(UnitType::WRAITH, "Wraith", T, 150, 100, 2, 900, Some(UnitType::STARPORT)),
    u(UnitType::SCIENCE_VESSEL, "Science Vessel", T, 100, 225, 2, 1200, Some(UnitType::SCIENCE_FACILITY)),
    u(UnitType::DROPSHIP, "Dropship", T, 100, 100, 2, 750, Some(UnitType::CONTROL_TOWER)),
    u(UnitType::BATTLECRUISER, "Battlecruiser", T, 400, 300, 6, 2000, Some(UnitType::PHYSICS_LAB)),
    u(UnitType::NUCLEAR_MISSILE, "Nuclear Missile", T, 200, 200, 8, 1500, Some(UnitType::NUCLEAR_SILO)),
    u(UnitType::FIREBAT, "Firebat", T, 50, 25, 1, 360, Some(UnitType::ACADEMY)),
    u(UnitType::MEDIC, "Medic", T, 50, 25, 1, 450, Some(UnitType::ACADEMY)),
    u(UnitType::VALKYRIE, "Valkyrie", T, 250, 125, 3, 750, Some(UnitType::ARMORY)),
    // Zerg (one order yields a pair of zerglings or scourges)
    u(UnitType::ZERGLING, "Zergling", Z, 50, 0, 1, 420, Some(UnitType::SPAWNING_POOL)),
    u(UnitType::HYDRALISK, "Hydralisk", Z, 75, 25, 1, 420, Some(UnitType::HYDRALISK_DEN)),
    u(UnitType::ULTRALISK, "Ultralisk", Z, 200, 200, 4, 900, Some(UnitType::ULTRALISK_CAVERN)),
    u(UnitType::DRONE, "Drone", Z, 50, 0, 1, 300, None),
    with_supply(u(UnitType::OVERLORD, "Overlord", Z, 100, 0, 0, 600, None), 8),
    u(UnitType::MUTALISK, "Mutalisk", Z, 100, 100, 2, 600, Some(UnitType::SPIRE)),
    u(UnitType::GUARDIAN, "Guardian", Z, 50, 100, 2, 600, Some(UnitType::GREATER_SPIRE)),
    u(UnitType::QUEEN, "Queen", Z, 100, 100, 2, 750, Some(UnitType::QUEENS_NEST)),
    u(UnitType::DEFILER, "Defiler", Z, 50, 150, 2, 750, Some(UnitType::DEFILER_MOUND)),
    u(UnitType::SCOURGE, "Scourge", Z, 25, 75, 1, 450, Some(UnitType::SPIRE)),
    u(UnitType::INFESTED_TERRAN, "Infested Terran", Z, 100, 50, 1, 600, Some(UnitType::INFESTED_COMMAND_CENTER)),
    u(UnitType::DEVOURER, "Devourer", Z, 150, 50, 2, 600, Some(UnitType::GREATER_SPIRE)),
    u(UnitType::LURKER, "Lurker", Z, 50, 100, 2, 600, Some(UnitType::HYDRALISK_DEN)),
    // Protoss
    u(UnitType::CORSAIR, "Corsair", P, 150, 100, 2, 600, Some(UnitType::STARGATE)),
    u(UnitType::DARK_TEMPLAR, "Dark Templar", P, 125, 100, 2, 750, Some(UnitType::TEMPLAR_ARCHIVES)),
    u(UnitType::DARK_ARCHON, "Dark Archon", P, 0, 0, 4, 300, None),
    u(UnitType::PROBE, "Probe", P, 50, 0, 1, 300, None),
    u(UnitType::ZEALOT, "Zealot", P, 100, 0, 2, 600, Some(UnitType::GATEWAY)),
    u(UnitType::DRAGOON, "Dragoon", P, 125, 50, 2, 750, Some(UnitType::CYBERNETICS_CORE)),
    u(UnitType::HIGH_TEMPLAR, "High Templar", P, 50, 150, 2, 750, Some(UnitType::TEMPLAR_ARCHIVES)),
    u(UnitType::ARCHON, "Archon", P, 0, 0, 4, 300, None),
    u(UnitType::SHUTTLE, "Shuttle", P, 200, 0, 2, 900, Some(UnitType::ROBOTICS_FACILITY)),
    u(UnitType::SCOUT, "Scout", P, 275, 125, 3, 1200, Some(UnitType::STARGATE)),
    u(UnitType::ARBITER, "Arbiter", P, 100, 350, 4, 2400, Some(UnitType::ARBITER_TRIBUNAL)),
    u(UnitType::CARRIER, "Carrier", P, 350, 250, 6, 2100, Some(UnitType::FLEET_BEACON)),
    u(UnitType::REAVER, "Reaver", P, 200, 100, 4, 1050, Some(UnitType::ROBOTICS_SUPPORT_BAY)),
    u(UnitType::OBSERVER, "Observer", P, 25, 75, 1, 600, Some(UnitType::OBSERVATORY)),
    // Terran buildings
    with_supply(b(UnitType::COMMAND_CENTER, "Command Center", T, 400, 0, 1800, None), 10),
    b(UnitType::COMSAT_STATION, "Comsat Station", T, 50, 50, 600, Some(UnitType::ACADEMY)),
    b(UnitType::NUCLEAR_SILO, "Nuclear Silo", T, 100, 100, 1200, Some(UnitType::COVERT_OPS)),
    with_supply(b(UnitType::SUPPLY_DEPOT, "Supply Depot", T, 100, 0, 600, None), 8),
    b(UnitType::REFINERY, "Refinery", T, 100, 0, 600, None),
    b(UnitType::BARRACKS, "Barracks", T, 150, 0, 1200, None),
    b(UnitType::ACADEMY, "Academy", T, 150, 0, 1200, Some(UnitType::BARRACKS)),
    b(UnitType::FACTORY, "Factory", T, 200, 100, 1200, Some(UnitType::BARRACKS)),
    b(UnitType::STARPORT, "Starport", T, 150, 100, 1050, Some(UnitType::FACTORY)),
    b(UnitType::CONTROL_TOWER, "Control Tower", T, 50, 50, 600, Some(UnitType::STARPORT)),
    b(UnitType::SCIENCE_FACILITY, "Science Facility", T, 100, 150, 900, Some(UnitType::STARPORT)),
    b(UnitType::COVERT_OPS, "Covert Ops", T, 50, 50, 600, Some(UnitType::SCIENCE_FACILITY)),
    b(UnitType::PHYSICS_LAB, "Physics Lab", T, 50, 50, 600, Some(UnitType::SCIENCE_FACILITY)),
    b(UnitType::MACHINE_SHOP, "Machine Shop", T, 50, 50, 600, Some(UnitType::FACTORY)),
    b(UnitType::ENGINEERING_BAY, "Engineering Bay", T, 125, 0, 900, None),
    b(UnitType::ARMORY, "Armory", T, 100, 50, 1200, Some(UnitType::FACTORY)),
    b(UnitType::MISSILE_TURRET, "Missile Turret", T, 75, 0, 450, Some(UnitType::ENGINEERING_BAY)),
    b(UnitType::BUNKER, "Bunker", T, 100, 0, 450, Some(UnitType::BARRACKS)),
    // Zerg buildings
    with_supply(b(UnitType::HATCHERY, "Hatchery", Z, 300, 0, 1800, None), 1),
    b(UnitType::LAIR, "Lair", Z, 150, 100, 1500, Some(UnitType::SPAWNING_POOL)),
    b(UnitType::HIVE, "Hive", Z, 200, 150, 1800, Some(UnitType::QUEENS_NEST)),
    b(UnitType::NYDUS_CANAL, "Nydus Canal", Z, 150, 0, 600, Some(UnitType::HIVE)),
    b(UnitType::HYDRALISK_DEN, "Hydralisk Den", Z, 100, 50, 600, Some(UnitType::SPAWNING_POOL)),
    b(UnitType::DEFILER_MOUND, "Defiler Mound", Z, 100, 100, 900, Some(UnitType::HIVE)),
    b(UnitType::GREATER_SPIRE, "Greater Spire", Z, 100, 150, 1800, Some(UnitType::HIVE)),
    b(UnitType::QUEENS_NEST, "Queen's Nest", Z, 150, 100, 900, Some(UnitType::LAIR)),
    b(UnitType::EVOLUTION_CHAMBER, "Evolution Chamber", Z, 75, 0, 600, None),
    b(UnitType::ULTRALISK_CAVERN, "Ultralisk Cavern", Z, 150, 200, 1200, Some(UnitType::HIVE)),
    b(UnitType::SPIRE, "Spire", Z, 200, 150, 1800, Some(UnitType::LAIR)),
    b(UnitType::SPAWNING_POOL, "Spawning Pool", Z, 200, 0, 1200, None),
    b(UnitType::CREEP_COLONY, "Creep Colony", Z, 75, 0, 300, None),
    b(UnitType::SPORE_COLONY, "Spore Colony", Z, 50, 0, 300, Some(UnitType::EVOLUTION_CHAMBER)),
    b(UnitType::SUNKEN_COLONY, "Sunken Colony", Z, 50, 0, 300, Some(UnitType::SPAWNING_POOL)),
    b(UnitType::EXTRACTOR, "Extractor", Z, 50, 0, 600, None),
    // Protoss buildings
    with_supply(b(UnitType::NEXUS, "Nexus", P, 400, 0, 1800, None), 9),
    b(UnitType::ROBOTICS_FACILITY, "Robotics Facility", P, 200, 200, 1200, Some(UnitType::CYBERNETICS_CORE)),
    with_supply(b(UnitType::PYLON, "Pylon", P, 100, 0, 450, None), 8),
    b(UnitType::ASSIMILATOR, "Assimilator", P, 100, 0, 600, None),
    b(UnitType::OBSERVATORY, "Observatory", P, 50, 100, 450, Some(UnitType::ROBOTICS_FACILITY)),
    b(UnitType::GATEWAY, "Gateway", P, 150, 0, 900, None),
    b(UnitType::PHOTON_CANNON, "Photon Cannon", P, 150, 0, 750, Some(UnitType::FORGE)),
    b(UnitType::CITADEL_OF_ADUN, "Citadel of Adun", P, 150, 100, 900, Some(UnitType::CYBERNETICS_CORE)),
    b(UnitType::CYBERNETICS_CORE, "Cybernetics Core", P, 200, 0, 900, Some(UnitType::GATEWAY)),
    b(UnitType::TEMPLAR_ARCHIVES, "Templar Archives", P, 150, 200, 900, Some(UnitType::CITADEL_OF_ADUN)),
    b(UnitType::FORGE, "Forge", P, 150, 0, 600, None),
    b(UnitType::STARGATE, "Stargate", P, 150, 150, 1050, Some(UnitType::CYBERNETICS_CORE)),
    b(UnitType::FLEET_BEACON, "Fleet Beacon", P, 300, 200, 900, Some(UnitType::STARGATE)),
    b(UnitType::ARBITER_TRIBUNAL, "Arbiter Tribunal", P, 200, 150, 900, Some(UnitType::TEMPLAR_ARCHIVES)),
    b(UnitType::ROBOTICS_SUPPORT_BAY, "Robotics Support Bay", P, 150, 100, 450, Some(UnitType::ROBOTICS_FACILITY)),
    b(UnitType::SHIELD_BATTERY, "Shield Battery", P, 100, 0, 450, Some(UnitType::GATEWAY)),
];

/// Single-level tech or upgrade.
const fn r<T: Copy>(id: T, name: &'static str, race: Race, cost: u16, time: u16) -> ResearchData<T> {
    ResearchData { id, name, race, cost, time }
}

/// 3-level upgrade: what each further level adds is in `upgrades.dat`.
const fn lv(id: UpgradeType, name: &'static str, race: Race, cost: u16) -> ResearchData<UpgradeType> {
    ResearchData { id, name, race, cost, time: 4000 }
}

/// Every tech a build order can hold. Costs and times from BWAPI: `bwapi/BWAPILIB/Source/TechType.cpp`.
pub const TECHS: &[ResearchData<TechType>] = &[
    r(TechType::STIM_PACKS, "Stim Packs", T, 100, 1200),
    r(TechType::LOCKDOWN, "Lockdown", T, 200, 1500),
    r(TechType::EMP_SHOCKWAVE, "EMP Shockwave", T, 200, 1800),
    r(TechType::SPIDER_MINES, "Spider Mines", T, 100, 1200),
    r(TechType::TANK_SIEGE_MODE, "Tank Siege Mode", T, 150, 1200),
    r(TechType::IRRADIATE, "Irradiate", T, 200, 1200),
    r(TechType::YAMATO_GUN, "Yamato Gun", T, 100, 1800),
    r(TechType::CLOAKING_FIELD, "Cloaking Field", T, 150, 1500),
    r(TechType::PERSONNEL_CLOAKING, "Personnel Cloaking", T, 100, 1200),
    r(TechType::BURROWING, "Burrowing", Z, 100, 1200),
    r(TechType::SPAWN_BROODLINGS, "Spawn Broodlings", Z, 100, 1200),
    r(TechType::PLAGUE, "Plague", Z, 200, 1500),
    r(TechType::CONSUME, "Consume", Z, 100, 1500),
    r(TechType::ENSNARE, "Ensnare", Z, 100, 1200),
    r(TechType::PSIONIC_STORM, "Psionic Storm", P, 200, 1800),
    r(TechType::HALLUCINATION, "Hallucination", P, 150, 1200),
    r(TechType::RECALL, "Recall", P, 150, 1800),
    r(TechType::STASIS_FIELD, "Stasis Field", P, 150, 1500),
    r(TechType::RESTORATION, "Restoration", T, 100, 1200),
    r(TechType::DISRUPTION_WEB, "Disruption Web", P, 200, 1200),
    r(TechType::MIND_CONTROL, "Mind Control", P, 200, 1800),
    r(TechType::OPTICAL_FLARE, "Optical Flare", T, 100, 1800),
    r(TechType::MAELSTROM, "Maelstrom", P, 100, 1500),
    r(TechType::LURKER_ASPECT, "Lurker Aspect", Z, 200, 1800),
];

/// Every upgrade a build order can hold. Costs and times from BWAPI: `bwapi/BWAPILIB/Source/UpgradeType.cpp`.
pub static UPGRADES: &[ResearchData<UpgradeType>] = &[
    lv(UpgradeType::TERRAN_INFANTRY_ARMOR, "Terran Infantry Armor", T, 100),
    lv(UpgradeType::TERRAN_VEHICLE_PLATING, "Terran Vehicle Plating", T, 100),
    lv(UpgradeType::TERRAN_SHIP_PLATING, "Terran Ship Plating", T, 150),
    lv(UpgradeType::ZERG_CARAPACE, "Zerg Carapace", Z, 150),
    lv(UpgradeType::ZERG_FLYER_CARAPACE, "Zerg Flyer Carapace", Z, 150),
    lv(UpgradeType::PROTOSS_GROUND_ARMOR, "Protoss Ground Armor", P, 100),
    lv(UpgradeType::PROTOSS_AIR_ARMOR, "Protoss Air Armor", P, 150),
    lv(UpgradeType::TERRAN_INFANTRY_WEAPONS, "Terran Infantry Weapons", T, 100),
    lv(UpgradeType::TERRAN_VEHICLE_WEAPONS, "Terran Vehicle Weapons", T, 100),
    lv(UpgradeType::TERRAN_SHIP_WEAPONS, "Terran Ship Weapons", T, 100),
    lv(UpgradeType::ZERG_MELEE_ATTACKS, "Zerg Melee Attacks", Z, 100),
    lv(UpgradeType::ZERG_MISSILE_ATTACKS, "Zerg Missile Attacks", Z, 100),
    lv(UpgradeType::ZERG_FLYER_ATTACKS, "Zerg Flyer Attacks", Z, 100),
    lv(UpgradeType::PROTOSS_GROUND_WEAPONS, "Protoss Ground Weapons", P, 100),
    lv(UpgradeType::PROTOSS_AIR_WEAPONS, "Protoss Air Weapons", P, 100),
    lv(UpgradeType::PROTOSS_PLASMA_SHIELDS, "Protoss Plasma Shields", P, 200),
    r(UpgradeType::U238_SHELLS, "U-238 Shells", T, 150, 1500),
    r(UpgradeType::ION_THRUSTERS, "Ion Thrusters", T, 100, 1500),
    r(UpgradeType::TITAN_REACTOR, "Titan Reactor", T, 150, 2500),
    r(UpgradeType::OCULAR_IMPLANTS, "Ocular Implants", T, 100, 2500),
    r(UpgradeType::MOEBIUS_REACTOR, "Moebius Reactor", T, 150, 2500),
    r(UpgradeType::APOLLO_REACTOR, "Apollo Reactor", T, 200, 2500),
    r(UpgradeType::COLOSSUS_REACTOR, "Colossus Reactor", T, 150, 2500),
    r(UpgradeType::VENTRAL_SACS, "Ventral Sacs", Z, 200, 2400),
    r(UpgradeType::ANTENNAE, "Antennae", Z, 150, 2000),
    r(UpgradeType::PNEUMATIZED_CARAPACE, "Pneumatized Carapace", Z, 150, 2000),
    r(UpgradeType::METABOLIC_BOOST, "Metabolic Boost", Z, 100, 1500),
    r(UpgradeType::ADRENAL_GLANDS, "Adrenal Glands", Z, 200, 1500),
    r(UpgradeType::MUSCULAR_AUGMENTS, "Muscular Augments", Z, 150, 1500),
    r(UpgradeType::GROOVED_SPINES, "Grooved Spines", Z, 150, 1500),
    r(UpgradeType::GAMETE_MEIOSIS, "Gamete Meiosis", Z, 150, 2500),
    r(UpgradeType::METASYNAPTIC_NODE, "Metasynaptic Node", Z, 150, 2500),
    r(UpgradeType::SINGULARITY_CHARGE, "Singularity Charge", P, 150, 2500),
    r(UpgradeType::LEG_ENHANCEMENTS, "Leg Enhancements", P, 150, 2000),
    r(UpgradeType::SCARAB_DAMAGE, "Scarab Damage", P, 200, 2500),
    r(UpgradeType::REAVER_CAPACITY, "Reaver Capacity", P, 200, 2500),
    r(UpgradeType::GRAVITIC_DRIVE, "Gravitic Drive", P, 200, 2500),
    r(UpgradeType::SENSOR_ARRAY, "Sensor Array", P, 150, 2000),
    r(UpgradeType::GRAVITIC_BOOSTERS, "Gravitic Boosters", P, 150, 2000),
    r(UpgradeType::KHAYDARIN_AMULET, "Khaydarin Amulet", P, 150, 2500),
    r(UpgradeType::APIAL_SENSORS, "Apial Sensors", P, 100, 2500),
    r(UpgradeType::GRAVITIC_THRUSTERS, "Gravitic Thrusters", P, 200, 2500),
    r(UpgradeType::CARRIER_CAPACITY, "Carrier Capacity", P, 100, 1500),
    r(UpgradeType::KHAYDARIN_CORE, "Khaydarin Core", P, 150, 2500),
    r(UpgradeType::ARGUS_JEWEL, "Argus Jewel", P, 100, 2500),
    r(UpgradeType::ARGUS_TALISMAN, "Argus Talisman", P, 150, 2500),
    r(UpgradeType::CADUCEUS_REACTOR, "Caduceus Reactor", T, 150, 2500),
    r(UpgradeType::CHITINOUS_PLATING, "Chitinous Plating", Z, 150, 2000),
    r(UpgradeType::ANABOLIC_SYNTHESIS, "Anabolic Synthesis", Z, 200, 2000),
    r(UpgradeType::CHARON_BOOSTERS, "Charon Boosters", T, 100, 2000),
];

/// Looks up a unit or building by ID.
pub fn unit(id: UnitType) -> Option<&'static UnitData> {
    UNITS.iter().find(|d| d.id == id)
}

/// Looks up a tech by ID.
pub fn tech(id: TechType) -> Option<&'static ResearchData<TechType>> {
    TECHS.iter().find(|d| d.id == id)
}

/// Looks up an upgrade by ID.
pub fn upgrade(id: UpgradeType) -> Option<&'static ResearchData<UpgradeType>> {
    UPGRADES.iter().find(|d| d.id == id)
}

/// Worker unit ID of a race.
pub fn worker(race: Race) -> UnitType {
    match race {
        Race::Terran => UnitType::SCV,
        Race::Protoss => UnitType::PROBE,
        Race::Zerg | Race::Other(_) => UnitType::DRONE,
    }
}

/// Supply available at the start, in half units (main building plus overlord).
pub fn start_supply_cap_x2(race: Race) -> u16 {
    match race {
        Race::Terran => 20,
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
pub const ADDONS: [UnitType; 6] = [
    UnitType::COMSAT_STATION,
    UnitType::NUCLEAR_SILO,
    UnitType::CONTROL_TOWER,
    UnitType::COVERT_OPS,
    UnitType::PHYSICS_LAB,
    UnitType::MACHINE_SHOP,
];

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
    /// Frames it lasts.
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
pub fn finish(id: UnitType) -> Finish {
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
pub fn total_time(id: UnitType) -> u32 {
    unit(id).map_or(0, |d| u32::from(d.time) + finish(id).frames())
}

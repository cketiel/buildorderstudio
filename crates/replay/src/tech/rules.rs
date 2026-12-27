//! What each unit, building, tech and upgrade needs.

use crate::build_order::Item;
use crate::header::Race;
use crate::ids::{TechType, UnitType, UpgradeType};

/// What an item needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rule {
    /// Buildings (or units) that must be finished: the producer first.
    pub requires: &'static [UnitType],
    /// A tech that must be researched (the Lurker needs Lurker Aspect).
    pub tech: Option<TechType>,
    /// What it morphs from or merges, and how many: used up by the order.
    pub from: Option<(UnitType, u8)>,
    /// A merge (Archon, Dark Archon): replays repeat merge orders, so the
    /// templars are required but not used up.
    pub merge: bool,
    /// The building an add-on attaches to: each one takes one free building.
    pub addon_of: Option<UnitType>,
}

const fn needs(requires: &'static [UnitType]) -> Rule {
    Rule { requires, tech: None, from: None, merge: false, addon_of: None }
}

const fn morph(from: UnitType, count: u8, requires: &'static [UnitType]) -> Rule {
    Rule { requires, tech: None, from: Some((from, count)), merge: false, addon_of: None }
}

const fn addon(parent: UnitType, requires: &'static [UnitType]) -> Rule {
    Rule { requires, tech: None, from: None, merge: false, addon_of: Some(parent) }
}

/// The rule of an item at an upgrade level (1–3; 0 for anything else).
pub fn rule(item: Item, level: u8) -> Rule {
    match item {
        Item::Unit(id) | Item::Building(id) => unit_rule(id),
        Item::Tech(id) => needs(tech_requires(id)),
        Item::Upgrade(id) => needs(upgrade_requires(id, level)),
        Item::Scout => needs(&[]),
    }
}

#[expect(clippy::match_same_arms, reason = "the rules are grouped by race, not by what they need")]
pub(super) fn unit_rule(id: UnitType) -> Rule {
    match id {
        // Terran units.
        UnitType::SCV => needs(&[UnitType::COMMAND_CENTER]),
        UnitType::MARINE => needs(&[UnitType::BARRACKS]),
        UnitType::FIREBAT | UnitType::MEDIC => needs(&[UnitType::BARRACKS, UnitType::ACADEMY]),
        UnitType::GHOST => needs(&[UnitType::BARRACKS, UnitType::ACADEMY, UnitType::COVERT_OPS]),
        UnitType::VULTURE => needs(&[UnitType::FACTORY]),
        UnitType::SIEGE_TANK => needs(&[UnitType::FACTORY, UnitType::MACHINE_SHOP]),
        UnitType::GOLIATH => needs(&[UnitType::FACTORY, UnitType::ARMORY]),
        UnitType::WRAITH => needs(&[UnitType::STARPORT]),
        UnitType::DROPSHIP => needs(&[UnitType::STARPORT, UnitType::CONTROL_TOWER]),
        UnitType::SCIENCE_VESSEL => needs(&[UnitType::STARPORT, UnitType::CONTROL_TOWER, UnitType::SCIENCE_FACILITY]),
        UnitType::BATTLECRUISER => needs(&[UnitType::STARPORT, UnitType::CONTROL_TOWER, UnitType::PHYSICS_LAB]),
        UnitType::VALKYRIE => needs(&[UnitType::STARPORT, UnitType::CONTROL_TOWER, UnitType::ARMORY]),
        UnitType::NUCLEAR_MISSILE => needs(&[UnitType::NUCLEAR_SILO]),
        // Terran buildings.
        UnitType::BARRACKS | UnitType::ENGINEERING_BAY => needs(&[UnitType::COMMAND_CENTER]),
        UnitType::ACADEMY | UnitType::BUNKER | UnitType::FACTORY => needs(&[UnitType::BARRACKS]),
        UnitType::MISSILE_TURRET => needs(&[UnitType::ENGINEERING_BAY]),
        UnitType::STARPORT | UnitType::ARMORY => needs(&[UnitType::FACTORY]),
        UnitType::SCIENCE_FACILITY => needs(&[UnitType::STARPORT]),
        UnitType::COMSAT_STATION => addon(UnitType::COMMAND_CENTER, &[UnitType::COMMAND_CENTER, UnitType::ACADEMY]),
        UnitType::NUCLEAR_SILO => addon(UnitType::COMMAND_CENTER, &[UnitType::COMMAND_CENTER, UnitType::COVERT_OPS]),
        UnitType::MACHINE_SHOP => addon(UnitType::FACTORY, &[UnitType::FACTORY]),
        UnitType::CONTROL_TOWER => addon(UnitType::STARPORT, &[UnitType::STARPORT]),
        UnitType::COVERT_OPS | UnitType::PHYSICS_LAB => addon(UnitType::SCIENCE_FACILITY, &[UnitType::SCIENCE_FACILITY]),
        // Zerg units: from larva, so a Hatchery (or what it became).
        UnitType::DRONE | UnitType::OVERLORD => needs(&[UnitType::HATCHERY]),
        UnitType::ZERGLING => needs(&[UnitType::HATCHERY, UnitType::SPAWNING_POOL]),
        UnitType::HYDRALISK => needs(&[UnitType::HATCHERY, UnitType::HYDRALISK_DEN]),
        UnitType::MUTALISK | UnitType::SCOURGE => needs(&[UnitType::HATCHERY, UnitType::SPIRE]),
        UnitType::QUEEN => needs(&[UnitType::HATCHERY, UnitType::QUEENS_NEST]),
        UnitType::ULTRALISK => needs(&[UnitType::HATCHERY, UnitType::ULTRALISK_CAVERN]),
        UnitType::DEFILER => needs(&[UnitType::HATCHERY, UnitType::DEFILER_MOUND]),
        UnitType::LURKER => Rule { tech: Some(TechType::LURKER_ASPECT), ..morph(UnitType::HYDRALISK, 1, &[]) },
        UnitType::GUARDIAN | UnitType::DEVOURER => morph(UnitType::MUTALISK, 1, &[UnitType::GREATER_SPIRE]),
        // Zerg buildings.
        UnitType::SPAWNING_POOL | UnitType::EVOLUTION_CHAMBER => needs(&[UnitType::HATCHERY]),
        UnitType::HYDRALISK_DEN => needs(&[UnitType::SPAWNING_POOL]),
        UnitType::SPIRE | UnitType::QUEENS_NEST => needs(&[UnitType::LAIR]),
        UnitType::ULTRALISK_CAVERN | UnitType::DEFILER_MOUND | UnitType::NYDUS_CANAL => needs(&[UnitType::HIVE]),
        UnitType::LAIR => morph(UnitType::HATCHERY, 1, &[UnitType::SPAWNING_POOL]),
        UnitType::HIVE => morph(UnitType::LAIR, 1, &[UnitType::QUEENS_NEST]),
        UnitType::SUNKEN_COLONY => morph(UnitType::CREEP_COLONY, 1, &[UnitType::SPAWNING_POOL]),
        UnitType::SPORE_COLONY => morph(UnitType::CREEP_COLONY, 1, &[UnitType::EVOLUTION_CHAMBER]),
        UnitType::GREATER_SPIRE => morph(UnitType::SPIRE, 1, &[UnitType::HIVE]),
        // Protoss units.
        UnitType::PROBE => needs(&[UnitType::NEXUS]),
        UnitType::ZEALOT => needs(&[UnitType::GATEWAY]),
        UnitType::DRAGOON => needs(&[UnitType::GATEWAY, UnitType::CYBERNETICS_CORE]),
        UnitType::HIGH_TEMPLAR | UnitType::DARK_TEMPLAR => needs(&[UnitType::GATEWAY, UnitType::TEMPLAR_ARCHIVES]),
        UnitType::ARCHON => Rule { merge: true, ..morph(UnitType::HIGH_TEMPLAR, 2, &[]) },
        UnitType::DARK_ARCHON => Rule { merge: true, ..morph(UnitType::DARK_TEMPLAR, 2, &[]) },
        UnitType::SHUTTLE => needs(&[UnitType::ROBOTICS_FACILITY]),
        UnitType::REAVER => needs(&[UnitType::ROBOTICS_FACILITY, UnitType::ROBOTICS_SUPPORT_BAY]),
        UnitType::OBSERVER => needs(&[UnitType::ROBOTICS_FACILITY, UnitType::OBSERVATORY]),
        UnitType::SCOUT | UnitType::CORSAIR => needs(&[UnitType::STARGATE]),
        UnitType::CARRIER => needs(&[UnitType::STARGATE, UnitType::FLEET_BEACON]),
        UnitType::ARBITER => needs(&[UnitType::STARGATE, UnitType::ARBITER_TRIBUNAL]),
        // Protoss buildings: all but the Nexus, Pylon and Assimilator need power.
        UnitType::GATEWAY | UnitType::FORGE => needs(&[UnitType::PYLON, UnitType::NEXUS]),
        UnitType::CYBERNETICS_CORE | UnitType::SHIELD_BATTERY => needs(&[UnitType::PYLON, UnitType::GATEWAY]),
        UnitType::PHOTON_CANNON => needs(&[UnitType::PYLON, UnitType::FORGE]),
        UnitType::ROBOTICS_FACILITY | UnitType::STARGATE | UnitType::CITADEL_OF_ADUN => {
            needs(&[UnitType::PYLON, UnitType::CYBERNETICS_CORE])
        }
        UnitType::TEMPLAR_ARCHIVES => needs(&[UnitType::PYLON, UnitType::CITADEL_OF_ADUN]),
        UnitType::OBSERVATORY | UnitType::ROBOTICS_SUPPORT_BAY => needs(&[UnitType::PYLON, UnitType::ROBOTICS_FACILITY]),
        UnitType::FLEET_BEACON => needs(&[UnitType::PYLON, UnitType::STARGATE]),
        UnitType::ARBITER_TRIBUNAL => needs(&[UnitType::PYLON, UnitType::TEMPLAR_ARCHIVES, UnitType::STARGATE]),
        // Town halls, supply, refineries, Creep Colony, Infested Terran: nothing.
        _ => needs(&[]),
    }
}

fn tech_requires(id: TechType) -> &'static [UnitType] {
    match id {
        TechType::STIM_PACKS | TechType::RESTORATION | TechType::OPTICAL_FLARE => &[UnitType::ACADEMY],
        TechType::LOCKDOWN | TechType::PERSONNEL_CLOAKING => &[UnitType::COVERT_OPS],
        TechType::EMP_SHOCKWAVE | TechType::IRRADIATE => &[UnitType::SCIENCE_FACILITY],
        TechType::SPIDER_MINES | TechType::TANK_SIEGE_MODE => &[UnitType::MACHINE_SHOP],
        TechType::YAMATO_GUN => &[UnitType::PHYSICS_LAB],
        TechType::CLOAKING_FIELD => &[UnitType::CONTROL_TOWER],
        TechType::BURROWING => &[UnitType::HATCHERY],
        TechType::SPAWN_BROODLINGS | TechType::ENSNARE => &[UnitType::QUEENS_NEST],
        TechType::PLAGUE | TechType::CONSUME => &[UnitType::DEFILER_MOUND],
        TechType::LURKER_ASPECT => &[UnitType::HYDRALISK_DEN, UnitType::LAIR],
        TechType::PSIONIC_STORM | TechType::HALLUCINATION | TechType::MIND_CONTROL | TechType::MAELSTROM => &[UnitType::TEMPLAR_ARCHIVES],
        TechType::RECALL | TechType::STASIS_FIELD => &[UnitType::ARBITER_TRIBUNAL],
        TechType::DISRUPTION_WEB => &[UnitType::FLEET_BEACON],
        _ => &[],
    }
}

#[expect(clippy::match_same_arms, reason = "the rules are grouped by race, not by what they need")]
fn upgrade_requires(id: UpgradeType, level: u8) -> &'static [UnitType] {
    let high = level >= 2;
    let top = level >= 3;
    match id {
        // Terran: levels 2 and 3 need a Science Facility.
        UpgradeType::TERRAN_INFANTRY_ARMOR | UpgradeType::TERRAN_INFANTRY_WEAPONS if high => {
            &[UnitType::ENGINEERING_BAY, UnitType::SCIENCE_FACILITY]
        }
        UpgradeType::TERRAN_INFANTRY_ARMOR | UpgradeType::TERRAN_INFANTRY_WEAPONS => &[UnitType::ENGINEERING_BAY],
        UpgradeType::TERRAN_VEHICLE_PLATING
        | UpgradeType::TERRAN_SHIP_PLATING
        | UpgradeType::TERRAN_VEHICLE_WEAPONS
        | UpgradeType::TERRAN_SHIP_WEAPONS
            if high =>
        {
            &[UnitType::ARMORY, UnitType::SCIENCE_FACILITY]
        }
        UpgradeType::TERRAN_VEHICLE_PLATING
        | UpgradeType::TERRAN_SHIP_PLATING
        | UpgradeType::TERRAN_VEHICLE_WEAPONS
        | UpgradeType::TERRAN_SHIP_WEAPONS => &[UnitType::ARMORY],
        UpgradeType::U238_SHELLS | UpgradeType::CADUCEUS_REACTOR => &[UnitType::ACADEMY],
        UpgradeType::ION_THRUSTERS => &[UnitType::MACHINE_SHOP],
        UpgradeType::CHARON_BOOSTERS => &[UnitType::MACHINE_SHOP, UnitType::ARMORY],
        UpgradeType::TITAN_REACTOR => &[UnitType::SCIENCE_FACILITY],
        UpgradeType::OCULAR_IMPLANTS | UpgradeType::MOEBIUS_REACTOR => &[UnitType::COVERT_OPS],
        UpgradeType::APOLLO_REACTOR => &[UnitType::CONTROL_TOWER],
        UpgradeType::COLOSSUS_REACTOR => &[UnitType::PHYSICS_LAB],
        // Zerg: level 2 needs a Lair, level 3 a Hive.
        UpgradeType::ZERG_CARAPACE | UpgradeType::ZERG_MELEE_ATTACKS | UpgradeType::ZERG_MISSILE_ATTACKS if top => {
            &[UnitType::EVOLUTION_CHAMBER, UnitType::HIVE]
        }
        UpgradeType::ZERG_CARAPACE | UpgradeType::ZERG_MELEE_ATTACKS | UpgradeType::ZERG_MISSILE_ATTACKS if high => {
            &[UnitType::EVOLUTION_CHAMBER, UnitType::LAIR]
        }
        UpgradeType::ZERG_CARAPACE | UpgradeType::ZERG_MELEE_ATTACKS | UpgradeType::ZERG_MISSILE_ATTACKS => &[UnitType::EVOLUTION_CHAMBER],
        UpgradeType::ZERG_FLYER_CARAPACE | UpgradeType::ZERG_FLYER_ATTACKS if top => &[UnitType::SPIRE, UnitType::HIVE],
        UpgradeType::ZERG_FLYER_CARAPACE | UpgradeType::ZERG_FLYER_ATTACKS => &[UnitType::SPIRE],
        UpgradeType::VENTRAL_SACS | UpgradeType::ANTENNAE | UpgradeType::PNEUMATIZED_CARAPACE => &[UnitType::LAIR],
        UpgradeType::METABOLIC_BOOST => &[UnitType::SPAWNING_POOL],
        UpgradeType::ADRENAL_GLANDS => &[UnitType::SPAWNING_POOL, UnitType::HIVE],
        UpgradeType::MUSCULAR_AUGMENTS | UpgradeType::GROOVED_SPINES => &[UnitType::HYDRALISK_DEN],
        UpgradeType::GAMETE_MEIOSIS => &[UnitType::QUEENS_NEST],
        UpgradeType::METASYNAPTIC_NODE => &[UnitType::DEFILER_MOUND],
        UpgradeType::CHITINOUS_PLATING | UpgradeType::ANABOLIC_SYNTHESIS => &[UnitType::ULTRALISK_CAVERN],
        // Protoss.
        UpgradeType::PROTOSS_GROUND_ARMOR | UpgradeType::PROTOSS_GROUND_WEAPONS if high => &[UnitType::FORGE, UnitType::TEMPLAR_ARCHIVES],
        UpgradeType::PROTOSS_GROUND_ARMOR | UpgradeType::PROTOSS_GROUND_WEAPONS => &[UnitType::FORGE],
        UpgradeType::PROTOSS_AIR_ARMOR | UpgradeType::PROTOSS_AIR_WEAPONS if high => &[UnitType::CYBERNETICS_CORE, UnitType::FLEET_BEACON],
        UpgradeType::PROTOSS_AIR_ARMOR | UpgradeType::PROTOSS_AIR_WEAPONS => &[UnitType::CYBERNETICS_CORE],
        UpgradeType::PROTOSS_PLASMA_SHIELDS if high => &[UnitType::FORGE, UnitType::CYBERNETICS_CORE],
        UpgradeType::PROTOSS_PLASMA_SHIELDS => &[UnitType::FORGE],
        UpgradeType::SINGULARITY_CHARGE => &[UnitType::CYBERNETICS_CORE],
        UpgradeType::LEG_ENHANCEMENTS => &[UnitType::CITADEL_OF_ADUN],
        UpgradeType::SCARAB_DAMAGE | UpgradeType::REAVER_CAPACITY | UpgradeType::GRAVITIC_DRIVE => &[UnitType::ROBOTICS_SUPPORT_BAY],
        UpgradeType::SENSOR_ARRAY | UpgradeType::GRAVITIC_BOOSTERS => &[UnitType::OBSERVATORY],
        UpgradeType::KHAYDARIN_AMULET | UpgradeType::ARGUS_TALISMAN => &[UnitType::TEMPLAR_ARCHIVES],
        UpgradeType::APIAL_SENSORS | UpgradeType::GRAVITIC_THRUSTERS | UpgradeType::CARRIER_CAPACITY | UpgradeType::ARGUS_JEWEL => {
            &[UnitType::FLEET_BEACON]
        }
        UpgradeType::KHAYDARIN_CORE => &[UnitType::ARBITER_TRIBUNAL],
        _ => &[],
    }
}

/// Tells whether a finished `have` meets a requirement for `need`: a Lair or a
/// Hive still counts as a Hatchery, a Greater Spire as a Spire.
pub fn counts_as(have: UnitType, need: UnitType) -> bool {
    have == need
        || match need {
            UnitType::HATCHERY => matches!(have, UnitType::LAIR | UnitType::HIVE),
            UnitType::LAIR => have == UnitType::HIVE,
            UnitType::SPIRE => have == UnitType::GREATER_SPIRE,
            _ => false,
        }
}

/// The building that trains a unit or researches a tech or upgrade (Zerg
/// units come from larvae: none).
pub fn producer(race: Race, item: Item, level: u8) -> Option<UnitType> {
    if race == Race::Zerg && matches!(item, Item::Unit(_)) {
        return None;
    }
    match item {
        Item::Unit(_) | Item::Tech(_) | Item::Upgrade(_) => rule(item, level).requires.first().copied(),
        _ => None,
    }
}

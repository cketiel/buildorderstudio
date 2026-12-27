//! What each item waits for when a build order is retimed.
//!
//! Only what decides times is here; the whole tech tree is in `replay::tech`.

use replay::build_order::Item;
use replay::ids::{TechType, UnitType, UpgradeType};

/// The items that must be finished before this one. One that the build order
/// never makes is not waited for.
pub(super) fn requirements(item: Item) -> &'static [Item] {
    match item {
        Item::Unit(UnitType::ZERGLING)
        | Item::Building(UnitType::LAIR | UnitType::HYDRALISK_DEN)
        | Item::Upgrade(UpgradeType::METABOLIC_BOOST) => &[Item::Building(UnitType::SPAWNING_POOL)],
        Item::Unit(UnitType::HYDRALISK) | Item::Upgrade(UpgradeType::MUSCULAR_AUGMENTS | UpgradeType::GROOVED_SPINES) => {
            &[Item::Building(UnitType::HYDRALISK_DEN)]
        }
        Item::Unit(UnitType::MUTALISK | UnitType::SCOURGE)
        | Item::Upgrade(UpgradeType::ZERG_FLYER_CARAPACE | UpgradeType::ZERG_FLYER_ATTACKS) => &[Item::Building(UnitType::SPIRE)],
        Item::Unit(UnitType::LURKER) => &[Item::Tech(TechType::LURKER_ASPECT)],
        Item::Building(UnitType::SUNKEN_COLONY) => &[Item::Building(UnitType::CREEP_COLONY), Item::Building(UnitType::SPAWNING_POOL)],
        Item::Building(UnitType::SPORE_COLONY) => &[Item::Building(UnitType::CREEP_COLONY), Item::Building(UnitType::EVOLUTION_CHAMBER)],
        Item::Building(UnitType::SPIRE | UnitType::QUEENS_NEST)
        | Item::Upgrade(UpgradeType::PNEUMATIZED_CARAPACE | UpgradeType::VENTRAL_SACS | UpgradeType::ANTENNAE) => {
            &[Item::Building(UnitType::LAIR)]
        }
        Item::Building(UnitType::HIVE) => &[Item::Building(UnitType::QUEENS_NEST)],
        Item::Tech(TechType::LURKER_ASPECT) => &[Item::Building(UnitType::LAIR), Item::Building(UnitType::HYDRALISK_DEN)],
        Item::Upgrade(UpgradeType::ZERG_CARAPACE | UpgradeType::ZERG_MISSILE_ATTACKS | UpgradeType::ZERG_MELEE_ATTACKS) => {
            &[Item::Building(UnitType::EVOLUTION_CHAMBER)]
        }
        Item::Building(UnitType::GATEWAY | UnitType::FORGE) => &[Item::Building(UnitType::PYLON)],
        Item::Building(UnitType::PHOTON_CANNON) | Item::Upgrade(UpgradeType::PROTOSS_GROUND_WEAPONS) => &[Item::Building(UnitType::FORGE)],
        Item::Building(UnitType::CYBERNETICS_CORE) | Item::Unit(UnitType::ZEALOT) => &[Item::Building(UnitType::GATEWAY)],
        Item::Unit(UnitType::DRAGOON)
        | Item::Building(UnitType::STARGATE | UnitType::CITADEL_OF_ADUN | UnitType::ROBOTICS_FACILITY)
        | Item::Upgrade(UpgradeType::SINGULARITY_CHARGE) => &[Item::Building(UnitType::CYBERNETICS_CORE)],
        Item::Unit(UnitType::CORSAIR) => &[Item::Building(UnitType::STARGATE)],
        Item::Upgrade(UpgradeType::LEG_ENHANCEMENTS) | Item::Building(UnitType::TEMPLAR_ARCHIVES) => {
            &[Item::Building(UnitType::CITADEL_OF_ADUN)]
        }
        Item::Unit(UnitType::HIGH_TEMPLAR | UnitType::DARK_TEMPLAR) | Item::Tech(TechType::PSIONIC_STORM) => {
            &[Item::Building(UnitType::TEMPLAR_ARCHIVES)]
        }
        Item::Unit(UnitType::SHUTTLE | UnitType::REAVER) => &[Item::Building(UnitType::ROBOTICS_FACILITY)],
        Item::Building(UnitType::BARRACKS) => &[Item::Building(UnitType::SUPPLY_DEPOT)],
        Item::Unit(UnitType::MARINE) | Item::Building(UnitType::FACTORY | UnitType::ACADEMY | UnitType::BUNKER) => {
            &[Item::Building(UnitType::BARRACKS)]
        }
        Item::Unit(UnitType::FIREBAT | UnitType::MEDIC)
        | Item::Building(UnitType::COMSAT_STATION)
        | Item::Tech(TechType::STIM_PACKS)
        | Item::Upgrade(UpgradeType::U238_SHELLS) => &[Item::Building(UnitType::ACADEMY)],
        Item::Building(UnitType::MISSILE_TURRET)
        | Item::Upgrade(UpgradeType::TERRAN_INFANTRY_WEAPONS | UpgradeType::TERRAN_INFANTRY_ARMOR) => {
            &[Item::Building(UnitType::ENGINEERING_BAY)]
        }
        Item::Building(UnitType::MACHINE_SHOP | UnitType::ARMORY | UnitType::STARPORT) | Item::Unit(UnitType::VULTURE) => {
            &[Item::Building(UnitType::FACTORY)]
        }
        Item::Unit(UnitType::SIEGE_TANK)
        | Item::Tech(TechType::SPIDER_MINES | TechType::TANK_SIEGE_MODE)
        | Item::Upgrade(UpgradeType::ION_THRUSTERS) => &[Item::Building(UnitType::MACHINE_SHOP)],
        Item::Unit(UnitType::GOLIATH) | Item::Upgrade(UpgradeType::TERRAN_VEHICLE_WEAPONS | UpgradeType::TERRAN_VEHICLE_PLATING) => {
            &[Item::Building(UnitType::ARMORY)]
        }
        Item::Building(UnitType::CONTROL_TOWER | UnitType::SCIENCE_FACILITY) | Item::Unit(UnitType::WRAITH) => {
            &[Item::Building(UnitType::STARPORT)]
        }
        Item::Unit(UnitType::SCIENCE_VESSEL) => &[Item::Building(UnitType::SCIENCE_FACILITY), Item::Building(UnitType::CONTROL_TOWER)],
        Item::Unit(UnitType::DROPSHIP) => &[Item::Building(UnitType::CONTROL_TOWER)],
        Item::Unit(UnitType::VALKYRIE) => &[Item::Building(UnitType::CONTROL_TOWER), Item::Building(UnitType::ARMORY)],
        Item::Tech(TechType::IRRADIATE) => &[Item::Building(UnitType::SCIENCE_FACILITY)],
        Item::Upgrade(UpgradeType::CHARON_BOOSTERS) => &[Item::Building(UnitType::MACHINE_SHOP), Item::Building(UnitType::ARMORY)],
        _ => &[],
    }
}

/// The building that trains this unit (not Zerg: larvae do), if one does.
pub(super) fn producer(item: Item) -> Option<Item> {
    let Item::Unit(unit) = item else { return None };
    let building = match unit {
        UnitType::ZEALOT | UnitType::DRAGOON | UnitType::HIGH_TEMPLAR | UnitType::DARK_TEMPLAR => UnitType::GATEWAY,
        UnitType::CORSAIR | UnitType::SCOUT | UnitType::CARRIER | UnitType::ARBITER => UnitType::STARGATE,
        UnitType::SHUTTLE | UnitType::REAVER | UnitType::OBSERVER => UnitType::ROBOTICS_FACILITY,
        UnitType::MARINE | UnitType::FIREBAT | UnitType::MEDIC | UnitType::GHOST => UnitType::BARRACKS,
        UnitType::VULTURE | UnitType::SIEGE_TANK | UnitType::GOLIATH => UnitType::FACTORY,
        UnitType::WRAITH | UnitType::DROPSHIP | UnitType::SCIENCE_VESSEL | UnitType::VALKYRIE => UnitType::STARPORT,
        _ => return None,
    };
    Some(Item::Building(building))
}

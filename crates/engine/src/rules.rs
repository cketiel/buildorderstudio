//! Rules of the game about types of units, that several systems share.

use replay::data;
use replay::ids::UnitType;
use replay::position::{Position, TILE_SIZE, TilePosition};

/// Whether it gathers and builds.
pub(crate) fn is_worker(kind: UnitType) -> bool {
    matches!(kind, UnitType::SCV | UnitType::DRONE | UnitType::PROBE)
}

/// Whether larvae come from it.
pub(crate) fn is_hatchery(kind: UnitType) -> bool {
    matches!(kind, UnitType::HATCHERY | UnitType::LAIR | UnitType::HIVE)
}

/// Whether workers take minerals and gas to it.
pub(crate) fn is_town_hall(kind: UnitType) -> bool {
    matches!(kind, UnitType::COMMAND_CENTER | UnitType::NEXUS) || is_hatchery(kind)
}

/// Whether it stands on a geyser.
pub(crate) fn is_refinery(kind: UnitType) -> bool {
    matches!(kind, UnitType::REFINERY | UnitType::EXTRACTOR | UnitType::ASSIMILATOR)
}

/// Whether it is a Terran add-on: built by its building, with no walk.
pub(crate) fn is_addon(kind: UnitType) -> bool {
    data::ADDONS.contains(&kind)
}

/// Whether it trains units.
pub(crate) fn is_producer(kind: UnitType) -> bool {
    matches!(
        kind,
        UnitType::COMMAND_CENTER
            | UnitType::BARRACKS
            | UnitType::FACTORY
            | UnitType::STARPORT
            | UnitType::NEXUS
            | UnitType::GATEWAY
            | UnitType::ROBOTICS_FACILITY
            | UnitType::STARGATE
    )
}

/// Building that trains each Terran or Protoss unit.
pub(crate) fn producer_of(unit: UnitType) -> Option<UnitType> {
    Some(match unit {
        UnitType::SCV => UnitType::COMMAND_CENTER,
        UnitType::MARINE | UnitType::GHOST | UnitType::FIREBAT | UnitType::MEDIC => UnitType::BARRACKS,
        UnitType::VULTURE | UnitType::GOLIATH | UnitType::SIEGE_TANK => UnitType::FACTORY,
        UnitType::WRAITH | UnitType::SCIENCE_VESSEL | UnitType::DROPSHIP | UnitType::BATTLECRUISER | UnitType::VALKYRIE => {
            UnitType::STARPORT
        }
        UnitType::PROBE => UnitType::NEXUS,
        UnitType::DARK_TEMPLAR | UnitType::ZEALOT | UnitType::DRAGOON | UnitType::HIGH_TEMPLAR => UnitType::GATEWAY,
        UnitType::SHUTTLE | UnitType::REAVER | UnitType::OBSERVER => UnitType::ROBOTICS_FACILITY,
        UnitType::CORSAIR | UnitType::SCOUT | UnitType::ARBITER | UnitType::CARRIER => UnitType::STARGATE,
        _ => return None,
    })
}

/// What a Zerg building morph starts from.
pub(crate) fn building_before_morph(kind: UnitType) -> Option<UnitType> {
    Some(match kind {
        UnitType::LAIR => UnitType::HATCHERY,
        UnitType::HIVE => UnitType::LAIR,
        UnitType::GREATER_SPIRE => UnitType::SPIRE,
        UnitType::SPORE_COLONY | UnitType::SUNKEN_COLONY => UnitType::CREEP_COLONY,
        _ => return None,
    })
}

/// What a Zerg unit morphs from.
pub(crate) fn unit_before_morph(kind: UnitType) -> UnitType {
    match kind {
        UnitType::LURKER => UnitType::HYDRALISK,
        UnitType::GUARDIAN | UnitType::DEVOURER => UnitType::MUTALISK,
        _ => UnitType::LARVA,
    }
}

/// Supply a unit takes, in half units.
pub(crate) fn supply_x2(kind: UnitType) -> u16 {
    data::unit(kind).map_or(0, |d| d.supply_x2)
}

/// Supply a finished unit provides, in half units. Lair and Hive keep the Hatchery's (`units.dat`).
pub(crate) fn provided_supply_x2(kind: UnitType) -> u16 {
    let kind = if is_hatchery(kind) { UnitType::HATCHERY } else { kind };
    data::unit(kind).map_or(0, |d| d.provides_x2)
}

/// Centre of a building placed with its top left corner on `tile`. Its size is the placement box of
/// `units.dat`.
pub(crate) fn building_center(kind: UnitType, tile: TilePosition) -> Position {
    let (width, height) = data::stats(kind).map_or((0, 0), |s| s.place);
    Position { x: u32::from(tile.x) * TILE_SIZE + u32::from(width) / 2, y: u32::from(tile.y) * TILE_SIZE + u32::from(height) / 2 }
}

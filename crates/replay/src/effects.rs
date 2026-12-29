//! What units are like and what each upgrade changes: speed, damage, range and the rest.
//!
//! Damage, armour, range and sizes come from the game's files ([`crate::game_tables`]). How much an upgrade adds
//! to a speed, a range or an energy is not in them: those numbers were measured on flat ground, unit by unit,
//! with each upgrade alone (`docs/engine/mechanics/movement.md`).

use crate::build_order::{Item, MS_PER_FRAME};
use crate::data::{self, Kind};
use crate::game_tables::{UNITS, WEAPONS};
use crate::game_types::{UnitStats, WeaponStats};
use crate::ids::{TechType, UnitType, UpgradeType};
use crate::position::TILE_SIZE;

/// Energy a caster can hold, and with its upgrade.
const ENERGY: u32 = 200;
const MORE_ENERGY: u32 = 250;

/// A speed in a straight line, in thousandths of a pixel each frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Speed(u16);

impl Speed {
    /// Pixels each frame, as the game counts them.
    pub fn pixels_per_frame(self) -> f64 {
        f64::from(self.0) / 1000.0
    }

    /// Tiles each second, at Fastest.
    pub fn tiles_per_second(self) -> f64 {
        self.pixels_per_frame() / f64::from(TILE_SIZE) * 1000.0 / f64::from(MS_PER_FRAME)
    }

    /// Frames it takes to go through a distance in pixels, without stopping.
    pub fn frames_for(self, pixels: f64) -> f64 {
        pixels / self.pixels_per_frame()
    }
}

/// How a unit moves.
#[derive(Debug)]
pub struct Motion {
    unit: UnitType,
    /// Without upgrades.
    pub normal: Speed,
    /// With the upgrade or tech that makes it faster.
    pub faster: Option<Faster>,
}

/// What makes a unit faster.
#[derive(Debug)]
pub struct Faster {
    /// The upgrade, or Stim Packs.
    pub by: Item,
    /// Its speed with it.
    pub speed: Speed,
}

const fn m(unit: UnitType, normal: u16) -> Motion {
    Motion { unit, normal: Speed(normal), faster: None }
}

const fn up(unit: UnitType, normal: u16, by: UpgradeType, faster: u16) -> Motion {
    Motion { unit, normal: Speed(normal), faster: Some(Faster { by: Item::Upgrade(by), speed: Speed(faster) }) }
}

const fn stim(unit: UnitType, normal: u16, faster: u16) -> Motion {
    Motion { unit, normal: Speed(normal), faster: Some(Faster { by: Item::Tech(TechType::STIM_PACKS), speed: Speed(faster) }) }
}

/// Speeds measured over up to 480 frames in a straight line.
static MOTIONS: &[Motion] = &[
    stim(UnitType::MARINE, 4000, 5818),
    m(UnitType::GHOST, 4000),
    up(UnitType::VULTURE, 6399, UpgradeType::ION_THRUSTERS, 9134),
    m(UnitType::GOLIATH, 4573),
    m(UnitType::SIEGE_TANK, 4000),
    m(UnitType::SCV, 4923),
    m(UnitType::WRAITH, 6668),
    m(UnitType::SCIENCE_VESSEL, 5000),
    m(UnitType::DROPSHIP, 5468),
    m(UnitType::BATTLECRUISER, 2500),
    stim(UnitType::FIREBAT, 4000, 5818),
    m(UnitType::MEDIC, 4000),
    m(UnitType::VALKYRIE, 6602),
    up(UnitType::ZERGLING, 5494, UpgradeType::METABOLIC_BOOST, 7836),
    up(UnitType::HYDRALISK, 3667, UpgradeType::MUSCULAR_AUGMENTS, 5497),
    up(UnitType::ULTRALISK, 5117, UpgradeType::ANABOLIC_SYNTHESIS, 7463),
    m(UnitType::DRONE, 4923),
    up(UnitType::OVERLORD, 832, UpgradeType::PNEUMATIZED_CARAPACE, 3332),
    m(UnitType::MUTALISK, 6668),
    m(UnitType::GUARDIAN, 2500),
    m(UnitType::QUEEN, 6668),
    m(UnitType::DEFILER, 4000),
    m(UnitType::SCOURGE, 6668),
    m(UnitType::INFESTED_TERRAN, 5818),
    m(UnitType::DEVOURER, 5000),
    m(UnitType::LURKER, 5818),
    m(UnitType::CORSAIR, 6668),
    m(UnitType::DARK_TEMPLAR, 4923),
    m(UnitType::DARK_ARCHON, 4925),
    m(UnitType::PROBE, 4923),
    up(UnitType::ZEALOT, 4000, UpgradeType::LEG_ENHANCEMENTS, 5818),
    m(UnitType::DRAGOON, 5000),
    m(UnitType::HIGH_TEMPLAR, 3200),
    m(UnitType::ARCHON, 4925),
    up(UnitType::SHUTTLE, 4426, UpgradeType::GRAVITIC_DRIVE, 6637),
    up(UnitType::SCOUT, 5000, UpgradeType::GRAVITIC_THRUSTERS, 6668),
    m(UnitType::ARBITER, 5000),
    m(UnitType::CARRIER, 3332),
    m(UnitType::REAVER, 1781),
    up(UnitType::OBSERVER, 3332, UpgradeType::GRAVITIC_BOOSTERS, 4996),
];

/// How a unit moves, if it does.
pub fn motion(unit: UnitType) -> Option<&'static Motion> {
    MOTIONS.iter().find(|m| m.unit == unit)
}

/// What a unit that flies loses at the start of a trip.
struct FlightDelay {
    unit: UnitType,
    /// Frames, without upgrades and with the one that makes it faster.
    normal: f64,
    faster: Option<f64>,
}

const fn delay(unit: UnitType, normal: f64) -> FlightDelay {
    FlightDelay { unit, normal, faster: None }
}

const fn delays(unit: UnitType, normal: f64, faster: f64) -> FlightDelay {
    FlightDelay { unit, normal, faster: Some(faster) }
}

/// The frames a trip in a straight line takes over what its length and the top speed say: the middle of the
/// trips between the bases of 120 maps, in every direction.
static FLIGHT_DELAYS: &[FlightDelay] = &[
    delay(UnitType::WRAITH, 13.9),
    delay(UnitType::DROPSHIP, 42.9),
    delay(UnitType::SCIENCE_VESSEL, 13.9),
    delay(UnitType::VALKYRIE, 14.2),
    delay(UnitType::BATTLECRUISER, 13.3),
    delays(UnitType::OVERLORD, 5.8, 9.0),
    delay(UnitType::MUTALISK, 13.9),
    delay(UnitType::SCOURGE, 9.2),
    delay(UnitType::QUEEN, 13.9),
    delay(UnitType::GUARDIAN, 13.3),
    delay(UnitType::DEVOURER, 14.6),
    delays(UnitType::SHUTTLE, 35.6, 27.4),
    delays(UnitType::OBSERVER, 17.0, 13.0),
    delay(UnitType::CORSAIR, 14.0),
    delays(UnitType::SCOUT, 14.6, 10.0),
    delay(UnitType::CARRIER, 17.0),
    delay(UnitType::ARBITER, 20.6),
];

/// The frames a unit that flies loses until it goes at its top speed, turning included. `None` for a ground
/// unit, and with an upgrade it does not have.
pub fn flight_delay(unit: UnitType, faster: bool) -> Option<f64> {
    let delay = FLIGHT_DELAYS.iter().find(|d| d.unit == unit)?;
    if faster { delay.faster } else { Some(delay.normal) }
}

/// The room a unit takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    /// Width and height, in pixels.
    pub width: u16,
    /// Height, in pixels.
    pub height: u16,
    /// What explosive and concussive damage look at.
    pub class: SizeClass,
}

/// The size damage depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeClass {
    /// Concussive damage in full, explosive damage halved.
    Small,
    /// Three quarters of explosive damage, half of concussive.
    Medium,
    /// Explosive damage in full, a quarter of concussive.
    Large,
}

/// The size of a unit or building.
pub fn size(unit: UnitType) -> Option<Size> {
    let stats = UNITS.get(unit.index())?;
    let class = match stats.size {
        1 => SizeClass::Small,
        2 => SizeClass::Medium,
        3 => SizeClass::Large,
        _ => return None,
    };
    let [left, above, right, below] = stats.extent;
    Some(Size { width: left + right + 1, height: above + below + 1, class })
}

/// What a value was and what it becomes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    /// Top speed.
    Speed {
        /// Before.
        from: Speed,
        /// After.
        to: Speed,
    },
    /// Damage of each hit.
    Damage {
        /// Without upgrades.
        from: u16,
        /// What each level adds.
        bonus: u16,
        /// Levels there are.
        levels: u8,
        /// Hits of an attack, at most.
        hits: u8,
        /// Whom it hits.
        against: Target,
    },
    /// Armour.
    Armor {
        /// Without upgrades.
        from: u8,
        /// Added by each level.
        bonus: u8,
        /// Levels there are.
        levels: u8,
    },
    /// Armour of the shields of every unit and building.
    Shields {
        /// Levels there are.
        levels: u8,
    },
    /// Range of the weapon, in tiles.
    Range {
        /// Before.
        from: u32,
        /// After.
        to: u32,
        /// Whom it hits.
        against: Target,
    },
    /// Sight range, in tiles.
    Sight {
        /// Before.
        from: u32,
        /// After.
        to: u32,
    },
    /// Most energy it holds.
    Energy {
        /// Before.
        from: u32,
        /// After.
        to: u32,
    },
    /// Frames between two attacks.
    Cooldown {
        /// Before.
        from: u32,
        /// After.
        to: u32,
    },
    /// Interceptors or Scarabs it holds.
    Capacity {
        /// Before.
        from: u32,
        /// After.
        to: u32,
    },
    /// It can carry units: how much room it has.
    Transport {
        /// Room for units.
        room: u32,
    },
}

/// Whom a weapon hits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Both ground and air, with the same numbers.
    Any,
    /// Ground units.
    Ground,
    /// Air units.
    Air,
}

/// What an upgrade or a tech changes in a unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Effect {
    /// The unit; for the shields, the first one that has them.
    pub unit: UnitType,
    /// Its change.
    pub change: Change,
}

/// A change measured, that the game's files do not tell.
struct Measured {
    by: Item,
    effect: Effect,
}

const fn measured(by: UpgradeType, unit: UnitType, change: Change) -> Measured {
    Measured { by: Item::Upgrade(by), effect: Effect { unit, change } }
}

const fn energy(by: UpgradeType, unit: UnitType) -> Measured {
    measured(by, unit, Change::Energy { from: ENERGY, to: MORE_ENERGY })
}

static MEASURED: &[Measured] = &[
    measured(UpgradeType::U238_SHELLS, UnitType::MARINE, Change::Range { from: 4, to: 5, against: Target::Any }),
    measured(UpgradeType::CHARON_BOOSTERS, UnitType::GOLIATH, Change::Range { from: 5, to: 8, against: Target::Air }),
    measured(UpgradeType::GROOVED_SPINES, UnitType::HYDRALISK, Change::Range { from: 4, to: 5, against: Target::Any }),
    measured(UpgradeType::SINGULARITY_CHARGE, UnitType::DRAGOON, Change::Range { from: 4, to: 6, against: Target::Any }),
    measured(UpgradeType::OCULAR_IMPLANTS, UnitType::GHOST, Change::Sight { from: 9, to: 11 }),
    measured(UpgradeType::ANTENNAE, UnitType::OVERLORD, Change::Sight { from: 9, to: 11 }),
    measured(UpgradeType::APIAL_SENSORS, UnitType::SCOUT, Change::Sight { from: 8, to: 11 }),
    measured(UpgradeType::SENSOR_ARRAY, UnitType::OBSERVER, Change::Sight { from: 9, to: 11 }),
    energy(UpgradeType::TITAN_REACTOR, UnitType::SCIENCE_VESSEL),
    energy(UpgradeType::MOEBIUS_REACTOR, UnitType::GHOST),
    energy(UpgradeType::APOLLO_REACTOR, UnitType::WRAITH),
    energy(UpgradeType::COLOSSUS_REACTOR, UnitType::BATTLECRUISER),
    energy(UpgradeType::CADUCEUS_REACTOR, UnitType::MEDIC),
    energy(UpgradeType::GAMETE_MEIOSIS, UnitType::QUEEN),
    energy(UpgradeType::METASYNAPTIC_NODE, UnitType::DEFILER),
    energy(UpgradeType::KHAYDARIN_AMULET, UnitType::HIGH_TEMPLAR),
    energy(UpgradeType::KHAYDARIN_CORE, UnitType::ARBITER),
    energy(UpgradeType::ARGUS_JEWEL, UnitType::CORSAIR),
    energy(UpgradeType::ARGUS_TALISMAN, UnitType::DARK_ARCHON),
    measured(UpgradeType::ADRENAL_GLANDS, UnitType::ZERGLING, Change::Cooldown { from: 8, to: 5 }),
    measured(UpgradeType::CHITINOUS_PLATING, UnitType::ULTRALISK, Change::Armor { from: 1, bonus: 2, levels: 1 }),
    measured(UpgradeType::REAVER_CAPACITY, UnitType::REAVER, Change::Capacity { from: 5, to: 10 }),
    measured(UpgradeType::CARRIER_CAPACITY, UnitType::CARRIER, Change::Capacity { from: 4, to: 8 }),
    measured(UpgradeType::VENTRAL_SACS, UnitType::OVERLORD, Change::Transport { room: 8 }),
    Measured {
        by: Item::Tech(TechType::STIM_PACKS),
        effect: Effect { unit: UnitType::MARINE, change: Change::Cooldown { from: 15, to: 7 } },
    },
    Measured {
        by: Item::Tech(TechType::STIM_PACKS),
        effect: Effect { unit: UnitType::FIREBAT, change: Change::Cooldown { from: 22, to: 11 } },
    },
];

/// What an upgrade or a tech changes, unit by unit. Empty for a spell and for anything that is not a research.
pub fn effects(item: Item) -> Vec<Effect> {
    let faster = MOTIONS.iter().filter_map(|m| {
        let faster = m.faster.as_ref().filter(|f| f.by == item)?;
        Some(Effect { unit: m.unit, change: Change::Speed { from: m.normal, to: faster.speed } })
    });
    let mut out: Vec<Effect> = faster.collect();
    out.extend(MEASURED.iter().filter(|m| m.by == item).map(|m| m.effect));
    let Item::Upgrade(upgrade) = item else { return out };
    let levels = data::upgrade(upgrade).map_or(1, data::ResearchData::max_level);
    if upgrade == UpgradeType::PROTOSS_PLASMA_SHIELDS {
        out.push(Effect { unit: UnitType::PROBE, change: Change::Shields { levels } });
        return out;
    }
    for unit in data::UNITS.iter().filter(|d| d.kind == Kind::Unit) {
        let stats = &UNITS[unit.id.index()];
        if usize::from(stats.armor_upgrade) == upgrade.index() {
            out.push(Effect { unit: unit.id, change: Change::Armor { from: stats.armor, bonus: 1, levels } });
        }
        out.extend(attacks(unit.id).into_iter().filter(|a| a.weapon.upgrade == upgrade).map(|a| {
            let Attack { weapon, hits, against, .. } = a;
            Effect { unit: a.unit, change: Change::Damage { from: weapon.damage, bonus: weapon.bonus, levels, hits, against } }
        }));
    }
    out
}

/// What the first attack of a unit does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reach {
    /// Damage of each hit.
    pub damage: u16,
    /// Range, in tiles; 0 is beside it.
    pub range: u32,
}

/// The first attack of a unit, without upgrades.
pub fn attack(unit: UnitType) -> Option<Reach> {
    let weapon = attacks(unit).first()?.weapon;
    Some(Reach { damage: weapon.damage, range: weapon.max_range / TILE_SIZE })
}

/// A way a unit attacks.
struct Attack {
    /// The unit itself, or the Siege Tank in siege mode.
    unit: UnitType,
    weapon: &'static WeaponStats,
    hits: u8,
    against: Target,
}

/// How a unit attacks. A Carrier does it with its Interceptors, and a Reaver with its Scarabs.
fn attacks(unit: UnitType) -> Vec<Attack> {
    let fighter = |shown: UnitType, with: UnitType| -> Vec<Attack> {
        let body = &UNITS[with.index()];
        let armed: &UnitStats = UNITS.get(body.turret.index()).filter(|t| t.ground_weapon != body.ground_weapon).unwrap_or(body);
        let weapon = |id: u8| WEAPONS.get(usize::from(id));
        let attack =
            |weapon: &'static WeaponStats, hits: u8, against| Attack { unit: shown, weapon, hits: hits.max(1) * weapon.factor, against };
        match (weapon(armed.ground_weapon), weapon(armed.air_weapon)) {
            (Some(ground), Some(_)) if armed.ground_weapon == armed.air_weapon => vec![attack(ground, armed.ground_hits, Target::Any)],
            (ground, air) => {
                let ground = ground.map(|w| attack(w, armed.ground_hits, Target::Ground));
                ground.into_iter().chain(air.map(|w| attack(w, armed.air_hits, Target::Air))).collect()
            }
        }
    };
    match unit {
        UnitType::CARRIER => fighter(unit, UnitType::INTERCEPTOR),
        UnitType::REAVER => fighter(unit, UnitType::SCARAB),
        UnitType::SIEGE_TANK => {
            let mut both = fighter(unit, unit);
            both.extend(fighter(UnitType::SIEGE_TANK_SIEGED, UnitType::SIEGE_TANK_SIEGED));
            both
        }
        _ => fighter(unit, unit),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(upgrade: UpgradeType, unit: UnitType) -> Vec<Change> {
        effects(Item::Upgrade(upgrade)).into_iter().filter(|e| e.unit == unit).map(|e| e.change).collect()
    }

    #[test]
    fn every_unit_moves_and_has_a_size() {
        for unit in data::UNITS.iter().filter(|d| d.kind == Kind::Unit && d.id != UnitType::NUCLEAR_MISSILE) {
            assert!(motion(unit.id).is_some(), "{}", unit.name);
            assert!(size(unit.id).is_some(), "{}", unit.name);
        }
        assert_eq!(size(UnitType::ZEALOT), Some(Size { width: 23, height: 19, class: SizeClass::Small }));
    }

    #[test]
    fn every_upgrade_changes_something() {
        for upgrade in data::UPGRADES {
            assert!(!effects(Item::Upgrade(upgrade.id)).is_empty(), "{}", upgrade.name);
        }
    }

    #[test]
    fn weapons_grow_by_their_own_bonus() {
        let zealot = Change::Damage { from: 8, bonus: 1, levels: 3, hits: 2, against: Target::Ground };
        assert_eq!(of(UpgradeType::PROTOSS_GROUND_WEAPONS, UnitType::ZEALOT), [zealot]);
        let sieged = Change::Damage { from: 70, bonus: 5, levels: 3, hits: 1, against: Target::Ground };
        assert_eq!(of(UpgradeType::TERRAN_VEHICLE_WEAPONS, UnitType::SIEGE_TANK_SIEGED), [sieged]);
        let scarab = Change::Damage { from: 100, bonus: 25, levels: 1, hits: 1, against: Target::Ground };
        assert_eq!(of(UpgradeType::SCARAB_DAMAGE, UnitType::REAVER), [scarab]);
        assert_eq!(of(UpgradeType::TERRAN_VEHICLE_WEAPONS, UnitType::GOLIATH).len(), 2);
    }

    #[test]
    fn a_faster_zealot() {
        let Some(faster) = &motion(UnitType::ZEALOT).unwrap().faster else { panic!("it has an upgrade") };
        assert!((faster.speed.pixels_per_frame() - 5.818).abs() < 1e-9);
        assert!((faster.speed.tiles_per_second() - 4.33).abs() < 0.01);
    }
}

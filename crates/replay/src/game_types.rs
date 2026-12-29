//! The shapes of the game's own tables ([`crate::game_tables`]), and what
//! their flags mean.

use crate::ids::{TechType, UnitType, UpgradeType};

/// One entry of `units.dat`.
#[derive(Debug)]
pub struct UnitStats {
    /// Its type.
    pub id: UnitType,
    /// The game's name (`stat_txt.tbl`).
    pub name: &'static str,
    /// Hit points, in whole points.
    pub hit_points: u32,
    /// Shield points, for the units that have them.
    pub shields: u16,
    /// Whether it has shields.
    pub has_shields: bool,
    /// Armour without upgrades.
    pub armor: u8,
    /// The upgrade that raises its armour.
    pub armor_upgrade: u8,
    /// Sight range, in tiles.
    pub sight: u8,
    /// 0 independent, 1 small, 2 medium, 3 large.
    pub size: u8,
    /// Special abilities.
    pub flags: UnitFlags,
    /// Placement box, in pixels (width, height).
    pub place: (u16, u16),
    /// Unit extent from its centre, in pixels: left, up, right, down.
    pub extent: [u16; 4],
    /// Minerals it costs.
    pub minerals: u32,
    /// Gas it costs.
    pub gas: u32,
    /// Build or train time, in frames.
    pub time: u32,
    /// Supply it takes, in half units.
    pub supply_required_x2: u8,
    /// Supply it provides, in half units.
    pub supply_provided_x2: u8,
    /// Weapon against ground units (130 = none).
    pub ground_weapon: u8,
    /// Weapon against air units (130 = none).
    pub air_weapon: u8,
    /// Hits of an attack on ground units, at most.
    pub ground_hits: u8,
    /// Hits of an attack on air units, at most.
    pub air_hits: u8,
    /// The unit on top of it that has its weapons (228 = none).
    pub turret: UnitType,
    /// Points for making it.
    pub build_score: u32,
    /// Points for destroying it.
    pub destroy_score: u32,
    /// Only in Brood War.
    pub brood_war: bool,
}

/// One entry of `weapons.dat`.
#[derive(Debug)]
pub struct WeaponStats {
    /// Damage of a hit, without upgrades.
    pub damage: u16,
    /// Damage each level of its upgrade adds to a hit.
    pub bonus: u16,
    /// The upgrade that raises its damage.
    pub upgrade: UpgradeType,
    /// Frames between two attacks.
    pub cooldown: u8,
    /// Projectiles or strikes of an attack, each with that damage.
    pub factor: u8,
    /// Nearest it reaches, in pixels.
    pub min_range: u32,
    /// Farthest it reaches, in pixels.
    pub max_range: u32,
}

/// One entry of `upgrades.dat`: each level costs `base + (level − 1) × factor`.
#[derive(Debug)]
pub struct UpgradeStats {
    /// Its type.
    pub id: UpgradeType,
    /// Minerals (base, factor).
    pub minerals: (u32, u32),
    /// Gas (base, factor).
    pub gas: (u32, u32),
    /// Frames (base, factor).
    pub time: (u32, u32),
    /// 0 Zerg, 1 Terran, 2 Protoss.
    pub race: u8,
    /// Levels it has.
    pub max_level: u8,
    /// Only in Brood War.
    pub brood_war: bool,
}

/// One entry of `techdata.dat`.
#[derive(Debug)]
pub struct TechStats {
    /// Its type.
    pub id: TechType,
    /// Minerals it costs.
    pub minerals: u32,
    /// Gas it costs.
    pub gas: u32,
    /// Frames.
    pub time: u32,
    /// Energy to use it.
    pub energy: u32,
    /// 0 Zerg, 1 Terran, 2 Protoss.
    pub race: u8,
    /// Only in Brood War.
    pub brood_war: bool,
}

/// Special ability flags of `units.dat`, as the game stores them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnitFlags(u32);

impl UnitFlags {
    /// It is a building.
    pub const BUILDING: UnitFlags = UnitFlags(0x1);
    /// It is a Terran add-on.
    pub const ADDON: UnitFlags = UnitFlags(0x2);
    /// It flies.
    pub const FLYER: UnitFlags = UnitFlags(0x4);
    /// It gathers and builds.
    pub const WORKER: UnitFlags = UnitFlags(0x8);
    /// One order makes two.
    pub const TWO_PER_EGG: UnitFlags = UnitFlags(0x400);
    /// Workers bring minerals and gas to it.
    pub const RESOURCE_DEPOT: UnitFlags = UnitFlags(0x1000);
    /// It holds minerals or gas.
    pub const RESOURCE_CONTAINER: UnitFlags = UnitFlags(0x2000);
    /// It sees cloaked units.
    pub const DETECTOR: UnitFlags = UnitFlags(0x8000);
    /// It is built on creep.
    pub const REQUIRES_CREEP: UnitFlags = UnitFlags(0x0002_0000);
    /// It is built in the field of a Pylon.
    pub const REQUIRES_PSI: UnitFlags = UnitFlags(0x0008_0000);
    /// It can burrow.
    pub const BURROWABLE: UnitFlags = UnitFlags(0x0010_0000);
    /// It has energy.
    pub const SPELLCASTER: UnitFlags = UnitFlags(0x0020_0000);
    /// It is always cloaked.
    pub const PERMANENT_CLOAK: UnitFlags = UnitFlags(0x0040_0000);
    /// It trains units.
    pub const PRODUCES_UNITS: UnitFlags = UnitFlags(0x8000_0000);

    /// The flags of an entry, from its bits.
    pub const fn from_bits(bits: u32) -> Self {
        UnitFlags(bits)
    }

    /// Whether every flag of `other` is set.
    pub const fn contains(self, other: UnitFlags) -> bool {
        self.0 & other.0 == other.0
    }
}

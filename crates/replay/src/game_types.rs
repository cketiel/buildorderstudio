//! The shapes of the game's own tables ([`crate::game_tables`]), and what
//! their flags mean.

/// One entry of `units.dat`.
#[derive(Debug)]
pub struct UnitStats {
    pub id: u16,
    /// The game's name (`stat_txt.tbl`).
    pub name: &'static str,
    pub hit_points: u32,
    pub shields: u16,
    pub has_shields: bool,
    pub armor: u8,
    /// The upgrade that raises its armour.
    pub armor_upgrade: u8,
    /// Sight range, in tiles.
    pub sight: u8,
    /// 0 independent, 1 small, 2 medium, 3 large.
    pub size: u8,
    /// Special ability flags (see the `FLAG_` constants).
    pub flags: u32,
    /// Placement box, in pixels (width, height).
    pub place: (u16, u16),
    /// Unit extent from its centre, in pixels: left, up, right, down.
    pub extent: [u16; 4],
    pub minerals: u32,
    pub gas: u32,
    /// Build or train time, in frames.
    pub time: u32,
    /// Supply, in half units.
    pub supply_required_x2: u8,
    pub supply_provided_x2: u8,
    /// Weapon IDs (130 = none).
    pub ground_weapon: u8,
    pub air_weapon: u8,
    pub build_score: u32,
    pub destroy_score: u32,
    /// Only in Brood War.
    pub brood_war: bool,
}

/// One entry of `upgrades.dat`: each level costs `base + (level − 1) × factor`.
#[derive(Debug)]
pub struct UpgradeStats {
    pub id: u8,
    /// (base, factor).
    pub minerals: (u32, u32),
    pub gas: (u32, u32),
    /// Frames (base, factor).
    pub time: (u32, u32),
    /// 0 Zerg, 1 Terran, 2 Protoss.
    pub race: u8,
    pub max_level: u8,
    pub brood_war: bool,
}

/// One entry of `techdata.dat`.
#[derive(Debug)]
pub struct TechStats {
    pub id: u8,
    pub minerals: u32,
    pub gas: u32,
    /// Frames.
    pub time: u32,
    /// Energy to use it.
    pub energy: u32,
    /// 0 Zerg, 1 Terran, 2 Protoss.
    pub race: u8,
    pub brood_war: bool,
}

/// Special ability flags of `units.dat`, as the game stores them.
pub const FLAG_BUILDING: u32 = 0x1;
pub const FLAG_ADDON: u32 = 0x2;
pub const FLAG_FLYER: u32 = 0x4;
pub const FLAG_WORKER: u32 = 0x8;
pub const FLAG_TWO_PER_EGG: u32 = 0x400;
pub const FLAG_RESOURCE_DEPOT: u32 = 0x1000;
pub const FLAG_RESOURCE_CONTAINER: u32 = 0x2000;
pub const FLAG_DETECTOR: u32 = 0x8000;
pub const FLAG_REQUIRES_CREEP: u32 = 0x20000;
pub const FLAG_REQUIRES_PSI: u32 = 0x80000;
pub const FLAG_BURROWABLE: u32 = 0x100000;
pub const FLAG_SPELLCASTER: u32 = 0x200000;
pub const FLAG_PERMANENT_CLOAK: u32 = 0x400000;
pub const FLAG_PRODUCES_UNITS: u32 = 0x80000000;

impl UnitStats {
    pub fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }
}

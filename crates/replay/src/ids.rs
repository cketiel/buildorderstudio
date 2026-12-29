//! The types of units, techs and upgrades, by the numbers the game gives them.
//!
//! Each kind of number is a type of its own: tech 5 and upgrade 5 have nothing in common, and the
//! compiler tells them apart.

use std::fmt;

/// A type of unit or building (`units.dat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnitType(u16);

impl UnitType {
    /// Marine.
    pub const MARINE: UnitType = UnitType(0);
    /// Ghost.
    pub const GHOST: UnitType = UnitType(1);
    /// Vulture.
    pub const VULTURE: UnitType = UnitType(2);
    /// Goliath.
    pub const GOLIATH: UnitType = UnitType(3);
    /// Siege Tank.
    pub const SIEGE_TANK: UnitType = UnitType(5);
    /// Siege Tank in siege mode.
    pub const SIEGE_TANK_SIEGED: UnitType = UnitType(30);
    /// Interceptor, which attacks for its Carrier.
    pub const INTERCEPTOR: UnitType = UnitType(73);
    /// Scarab, which attacks for its Reaver.
    pub const SCARAB: UnitType = UnitType(85);
    /// Spider Mine of a Vulture.
    pub const SPIDER_MINE: UnitType = UnitType(13);
    /// SCV.
    pub const SCV: UnitType = UnitType(7);
    /// Wraith.
    pub const WRAITH: UnitType = UnitType(8);
    /// Science Vessel.
    pub const SCIENCE_VESSEL: UnitType = UnitType(9);
    /// Dropship.
    pub const DROPSHIP: UnitType = UnitType(11);
    /// Battlecruiser.
    pub const BATTLECRUISER: UnitType = UnitType(12);
    /// Nuclear Missile.
    pub const NUCLEAR_MISSILE: UnitType = UnitType(14);
    /// Firebat.
    pub const FIREBAT: UnitType = UnitType(32);
    /// Medic.
    pub const MEDIC: UnitType = UnitType(34);
    /// Larva.
    pub const LARVA: UnitType = UnitType(35);
    /// Egg.
    pub const EGG: UnitType = UnitType(36);
    /// Zergling.
    pub const ZERGLING: UnitType = UnitType(37);
    /// Hydralisk.
    pub const HYDRALISK: UnitType = UnitType(38);
    /// Ultralisk.
    pub const ULTRALISK: UnitType = UnitType(39);
    /// Drone.
    pub const DRONE: UnitType = UnitType(41);
    /// Overlord.
    pub const OVERLORD: UnitType = UnitType(42);
    /// Mutalisk.
    pub const MUTALISK: UnitType = UnitType(43);
    /// Guardian.
    pub const GUARDIAN: UnitType = UnitType(44);
    /// Queen.
    pub const QUEEN: UnitType = UnitType(45);
    /// Defiler.
    pub const DEFILER: UnitType = UnitType(46);
    /// Scourge.
    pub const SCOURGE: UnitType = UnitType(47);
    /// Infested Terran.
    pub const INFESTED_TERRAN: UnitType = UnitType(50);
    /// Valkyrie.
    pub const VALKYRIE: UnitType = UnitType(58);
    /// Corsair.
    pub const CORSAIR: UnitType = UnitType(60);
    /// Dark Templar.
    pub const DARK_TEMPLAR: UnitType = UnitType(61);
    /// Devourer.
    pub const DEVOURER: UnitType = UnitType(62);
    /// Dark Archon.
    pub const DARK_ARCHON: UnitType = UnitType(63);
    /// Probe.
    pub const PROBE: UnitType = UnitType(64);
    /// Zealot.
    pub const ZEALOT: UnitType = UnitType(65);
    /// Dragoon.
    pub const DRAGOON: UnitType = UnitType(66);
    /// High Templar.
    pub const HIGH_TEMPLAR: UnitType = UnitType(67);
    /// Archon.
    pub const ARCHON: UnitType = UnitType(68);
    /// Shuttle.
    pub const SHUTTLE: UnitType = UnitType(69);
    /// Scout.
    pub const SCOUT: UnitType = UnitType(70);
    /// Arbiter.
    pub const ARBITER: UnitType = UnitType(71);
    /// Carrier.
    pub const CARRIER: UnitType = UnitType(72);
    /// Reaver.
    pub const REAVER: UnitType = UnitType(83);
    /// Observer.
    pub const OBSERVER: UnitType = UnitType(84);
    /// Lurker.
    pub const LURKER: UnitType = UnitType(103);
    /// Command Center.
    pub const COMMAND_CENTER: UnitType = UnitType(106);
    /// Comsat Station.
    pub const COMSAT_STATION: UnitType = UnitType(107);
    /// Nuclear Silo.
    pub const NUCLEAR_SILO: UnitType = UnitType(108);
    /// Supply Depot.
    pub const SUPPLY_DEPOT: UnitType = UnitType(109);
    /// Refinery.
    pub const REFINERY: UnitType = UnitType(110);
    /// Barracks.
    pub const BARRACKS: UnitType = UnitType(111);
    /// Academy.
    pub const ACADEMY: UnitType = UnitType(112);
    /// Factory.
    pub const FACTORY: UnitType = UnitType(113);
    /// Starport.
    pub const STARPORT: UnitType = UnitType(114);
    /// Control Tower.
    pub const CONTROL_TOWER: UnitType = UnitType(115);
    /// Science Facility.
    pub const SCIENCE_FACILITY: UnitType = UnitType(116);
    /// Covert Ops.
    pub const COVERT_OPS: UnitType = UnitType(117);
    /// Physics Lab.
    pub const PHYSICS_LAB: UnitType = UnitType(118);
    /// Machine Shop.
    pub const MACHINE_SHOP: UnitType = UnitType(120);
    /// Engineering Bay.
    pub const ENGINEERING_BAY: UnitType = UnitType(122);
    /// Armory.
    pub const ARMORY: UnitType = UnitType(123);
    /// Missile Turret.
    pub const MISSILE_TURRET: UnitType = UnitType(124);
    /// Bunker.
    pub const BUNKER: UnitType = UnitType(125);
    /// Infested Command Center.
    pub const INFESTED_COMMAND_CENTER: UnitType = UnitType(130);
    /// Hatchery.
    pub const HATCHERY: UnitType = UnitType(131);
    /// Lair.
    pub const LAIR: UnitType = UnitType(132);
    /// Hive.
    pub const HIVE: UnitType = UnitType(133);
    /// Nydus Canal.
    pub const NYDUS_CANAL: UnitType = UnitType(134);
    /// Hydralisk Den.
    pub const HYDRALISK_DEN: UnitType = UnitType(135);
    /// Defiler Mound.
    pub const DEFILER_MOUND: UnitType = UnitType(136);
    /// Greater Spire.
    pub const GREATER_SPIRE: UnitType = UnitType(137);
    /// Queen's Nest.
    pub const QUEENS_NEST: UnitType = UnitType(138);
    /// Evolution Chamber.
    pub const EVOLUTION_CHAMBER: UnitType = UnitType(139);
    /// Ultralisk Cavern.
    pub const ULTRALISK_CAVERN: UnitType = UnitType(140);
    /// Spire.
    pub const SPIRE: UnitType = UnitType(141);
    /// Spawning Pool.
    pub const SPAWNING_POOL: UnitType = UnitType(142);
    /// Creep Colony.
    pub const CREEP_COLONY: UnitType = UnitType(143);
    /// Spore Colony.
    pub const SPORE_COLONY: UnitType = UnitType(144);
    /// Sunken Colony.
    pub const SUNKEN_COLONY: UnitType = UnitType(146);
    /// Extractor.
    pub const EXTRACTOR: UnitType = UnitType(149);
    /// Nexus.
    pub const NEXUS: UnitType = UnitType(154);
    /// Robotics Facility.
    pub const ROBOTICS_FACILITY: UnitType = UnitType(155);
    /// Pylon.
    pub const PYLON: UnitType = UnitType(156);
    /// Assimilator.
    pub const ASSIMILATOR: UnitType = UnitType(157);
    /// Observatory.
    pub const OBSERVATORY: UnitType = UnitType(159);
    /// Gateway.
    pub const GATEWAY: UnitType = UnitType(160);
    /// Photon Cannon.
    pub const PHOTON_CANNON: UnitType = UnitType(162);
    /// Citadel of Adun.
    pub const CITADEL_OF_ADUN: UnitType = UnitType(163);
    /// Cybernetics Core.
    pub const CYBERNETICS_CORE: UnitType = UnitType(164);
    /// Templar Archives.
    pub const TEMPLAR_ARCHIVES: UnitType = UnitType(165);
    /// Forge.
    pub const FORGE: UnitType = UnitType(166);
    /// Stargate.
    pub const STARGATE: UnitType = UnitType(167);
    /// Fleet Beacon.
    pub const FLEET_BEACON: UnitType = UnitType(169);
    /// Arbiter Tribunal.
    pub const ARBITER_TRIBUNAL: UnitType = UnitType(170);
    /// Robotics Support Bay.
    pub const ROBOTICS_SUPPORT_BAY: UnitType = UnitType(171);
    /// Shield Battery.
    pub const SHIELD_BATTERY: UnitType = UnitType(172);

    /// The type with this number in `units.dat`, whether or not it exists.
    pub const fn new(raw: u16) -> Self {
        UnitType(raw)
    }

    /// Its number in `units.dat`.
    pub const fn raw(self) -> u16 {
        self.0
    }

    /// Its place in a table with one entry per type.
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl fmt::Display for UnitType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A type of tech (`techdata.dat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TechType(u8);

impl TechType {
    /// Stim Packs.
    pub const STIM_PACKS: TechType = TechType(0);
    /// Lockdown.
    pub const LOCKDOWN: TechType = TechType(1);
    /// EMP Shockwave.
    pub const EMP_SHOCKWAVE: TechType = TechType(2);
    /// Spider Mines.
    pub const SPIDER_MINES: TechType = TechType(3);
    /// Tank Siege Mode.
    pub const TANK_SIEGE_MODE: TechType = TechType(5);
    /// Irradiate.
    pub const IRRADIATE: TechType = TechType(7);
    /// Yamato Gun.
    pub const YAMATO_GUN: TechType = TechType(8);
    /// Cloaking Field.
    pub const CLOAKING_FIELD: TechType = TechType(9);
    /// Personnel Cloaking.
    pub const PERSONNEL_CLOAKING: TechType = TechType(10);
    /// Burrowing.
    pub const BURROWING: TechType = TechType(11);
    /// Spawn Broodlings.
    pub const SPAWN_BROODLINGS: TechType = TechType(13);
    /// Plague.
    pub const PLAGUE: TechType = TechType(15);
    /// Consume.
    pub const CONSUME: TechType = TechType(16);
    /// Ensnare.
    pub const ENSNARE: TechType = TechType(17);
    /// Psionic Storm.
    pub const PSIONIC_STORM: TechType = TechType(19);
    /// Hallucination.
    pub const HALLUCINATION: TechType = TechType(20);
    /// Recall.
    pub const RECALL: TechType = TechType(21);
    /// Stasis Field.
    pub const STASIS_FIELD: TechType = TechType(22);
    /// Restoration.
    pub const RESTORATION: TechType = TechType(24);
    /// Disruption Web.
    pub const DISRUPTION_WEB: TechType = TechType(25);
    /// Mind Control.
    pub const MIND_CONTROL: TechType = TechType(27);
    /// Optical Flare.
    pub const OPTICAL_FLARE: TechType = TechType(30);
    /// Maelstrom.
    pub const MAELSTROM: TechType = TechType(31);
    /// Lurker Aspect.
    pub const LURKER_ASPECT: TechType = TechType(32);

    /// The type with this number in `techdata.dat`, whether or not it exists.
    pub const fn new(raw: u8) -> Self {
        TechType(raw)
    }

    /// Its number in `techdata.dat`.
    pub const fn raw(self) -> u8 {
        self.0
    }

    /// Its place in a table with one entry per type.
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl fmt::Display for TechType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A type of upgrade (`upgrades.dat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UpgradeType(u8);

impl UpgradeType {
    /// Terran Infantry Armor.
    pub const TERRAN_INFANTRY_ARMOR: UpgradeType = UpgradeType(0);
    /// Terran Vehicle Plating.
    pub const TERRAN_VEHICLE_PLATING: UpgradeType = UpgradeType(1);
    /// Terran Ship Plating.
    pub const TERRAN_SHIP_PLATING: UpgradeType = UpgradeType(2);
    /// Zerg Carapace.
    pub const ZERG_CARAPACE: UpgradeType = UpgradeType(3);
    /// Zerg Flyer Carapace.
    pub const ZERG_FLYER_CARAPACE: UpgradeType = UpgradeType(4);
    /// Protoss Ground Armor.
    pub const PROTOSS_GROUND_ARMOR: UpgradeType = UpgradeType(5);
    /// Protoss Air Armor.
    pub const PROTOSS_AIR_ARMOR: UpgradeType = UpgradeType(6);
    /// Terran Infantry Weapons.
    pub const TERRAN_INFANTRY_WEAPONS: UpgradeType = UpgradeType(7);
    /// Terran Vehicle Weapons.
    pub const TERRAN_VEHICLE_WEAPONS: UpgradeType = UpgradeType(8);
    /// Terran Ship Weapons.
    pub const TERRAN_SHIP_WEAPONS: UpgradeType = UpgradeType(9);
    /// Zerg Melee Attacks.
    pub const ZERG_MELEE_ATTACKS: UpgradeType = UpgradeType(10);
    /// Zerg Missile Attacks.
    pub const ZERG_MISSILE_ATTACKS: UpgradeType = UpgradeType(11);
    /// Zerg Flyer Attacks.
    pub const ZERG_FLYER_ATTACKS: UpgradeType = UpgradeType(12);
    /// Protoss Ground Weapons.
    pub const PROTOSS_GROUND_WEAPONS: UpgradeType = UpgradeType(13);
    /// Protoss Air Weapons.
    pub const PROTOSS_AIR_WEAPONS: UpgradeType = UpgradeType(14);
    /// Protoss Plasma Shields.
    pub const PROTOSS_PLASMA_SHIELDS: UpgradeType = UpgradeType(15);
    /// U-238 Shells.
    pub const U238_SHELLS: UpgradeType = UpgradeType(16);
    /// Ion Thrusters.
    pub const ION_THRUSTERS: UpgradeType = UpgradeType(17);
    /// Titan Reactor.
    pub const TITAN_REACTOR: UpgradeType = UpgradeType(19);
    /// Ocular Implants.
    pub const OCULAR_IMPLANTS: UpgradeType = UpgradeType(20);
    /// Moebius Reactor.
    pub const MOEBIUS_REACTOR: UpgradeType = UpgradeType(21);
    /// Apollo Reactor.
    pub const APOLLO_REACTOR: UpgradeType = UpgradeType(22);
    /// Colossus Reactor.
    pub const COLOSSUS_REACTOR: UpgradeType = UpgradeType(23);
    /// Ventral Sacs.
    pub const VENTRAL_SACS: UpgradeType = UpgradeType(24);
    /// Antennae.
    pub const ANTENNAE: UpgradeType = UpgradeType(25);
    /// Pneumatized Carapace.
    pub const PNEUMATIZED_CARAPACE: UpgradeType = UpgradeType(26);
    /// Metabolic Boost.
    pub const METABOLIC_BOOST: UpgradeType = UpgradeType(27);
    /// Adrenal Glands.
    pub const ADRENAL_GLANDS: UpgradeType = UpgradeType(28);
    /// Muscular Augments.
    pub const MUSCULAR_AUGMENTS: UpgradeType = UpgradeType(29);
    /// Grooved Spines.
    pub const GROOVED_SPINES: UpgradeType = UpgradeType(30);
    /// Gamete Meiosis.
    pub const GAMETE_MEIOSIS: UpgradeType = UpgradeType(31);
    /// Metasynaptic Node.
    pub const METASYNAPTIC_NODE: UpgradeType = UpgradeType(32);
    /// Singularity Charge.
    pub const SINGULARITY_CHARGE: UpgradeType = UpgradeType(33);
    /// Leg Enhancements.
    pub const LEG_ENHANCEMENTS: UpgradeType = UpgradeType(34);
    /// Scarab Damage.
    pub const SCARAB_DAMAGE: UpgradeType = UpgradeType(35);
    /// Reaver Capacity.
    pub const REAVER_CAPACITY: UpgradeType = UpgradeType(36);
    /// Gravitic Drive.
    pub const GRAVITIC_DRIVE: UpgradeType = UpgradeType(37);
    /// Sensor Array.
    pub const SENSOR_ARRAY: UpgradeType = UpgradeType(38);
    /// Gravitic Boosters.
    pub const GRAVITIC_BOOSTERS: UpgradeType = UpgradeType(39);
    /// Khaydarin Amulet.
    pub const KHAYDARIN_AMULET: UpgradeType = UpgradeType(40);
    /// Apial Sensors.
    pub const APIAL_SENSORS: UpgradeType = UpgradeType(41);
    /// Gravitic Thrusters.
    pub const GRAVITIC_THRUSTERS: UpgradeType = UpgradeType(42);
    /// Carrier Capacity.
    pub const CARRIER_CAPACITY: UpgradeType = UpgradeType(43);
    /// Khaydarin Core.
    pub const KHAYDARIN_CORE: UpgradeType = UpgradeType(44);
    /// Argus Jewel.
    pub const ARGUS_JEWEL: UpgradeType = UpgradeType(47);
    /// Argus Talisman.
    pub const ARGUS_TALISMAN: UpgradeType = UpgradeType(49);
    /// Caduceus Reactor.
    pub const CADUCEUS_REACTOR: UpgradeType = UpgradeType(51);
    /// Chitinous Plating.
    pub const CHITINOUS_PLATING: UpgradeType = UpgradeType(52);
    /// Anabolic Synthesis.
    pub const ANABOLIC_SYNTHESIS: UpgradeType = UpgradeType(53);
    /// Charon Boosters.
    pub const CHARON_BOOSTERS: UpgradeType = UpgradeType(54);

    /// The type with this number in `upgrades.dat`, whether or not it exists.
    pub const fn new(raw: u8) -> Self {
        UpgradeType(raw)
    }

    /// Its number in `upgrades.dat`.
    pub const fn raw(self) -> u8 {
        self.0
    }

    /// Its place in a table with one entry per type.
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl fmt::Display for UpgradeType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

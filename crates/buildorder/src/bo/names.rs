//! The names files use for items, races and colours, and what each item is.

use replay::build_order::{Item, Source};
use replay::data::{self, Kind};
use replay::header::Race;
use replay::ids::UnitType;

use super::EXTENSION;

/// The game's 16 player colours, in its order (`game/tminimap.pcx`).
pub const COLORS: [&str; 16] = [
    "red",
    "blue",
    "teal",
    "purple",
    "orange",
    "brown",
    "white",
    "yellow",
    "green",
    "pale-yellow",
    "tan",
    "azure",
    "pale-green",
    "bluish-grey",
    "light-yellow",
    "cyan",
];

/// Name of a colour by its place in [`COLORS`], empty if there is none.
pub fn color_name(index: u32) -> &'static str {
    usize::try_from(index).ok().and_then(|i| COLORS.get(i)).copied().unwrap_or("")
}

/// The place in [`COLORS`] of the colour with this name.
pub fn color_from_name(name: &str) -> Option<u32> {
    COLORS.iter().position(|c| c.eq_ignore_ascii_case(name.trim())).and_then(|i| u32::try_from(i).ok())
}

/// Generic name suggested for a player of a race: "Protoss X".
pub fn generic_player(race: Race) -> String {
    format!("{} X", race_name(race))
}

/// Name suggested for a build order (and its file): "player - map".
pub fn default_name(player: &str, map: &str) -> String {
    let parts: Vec<&str> = [player.trim(), map.trim()].into_iter().filter(|s| !s.is_empty()).collect();
    parts.join(" - ")
}

/// A file name made from a title: characters Windows forbids are replaced.
pub fn file_name(title: &str) -> String {
    let clean: String = title.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    let clean = clean.trim().trim_end_matches('.').trim();
    format!("{}.{EXTENSION}", if clean.is_empty() { "build order" } else { clean })
}

/// Name of the scouting step in files ("Scout" is a Protoss unit).
pub const SCOUTING: &str = "Scouting";

/// Name of an item as written in the file: the game's English name, with the
/// level after an upgrade's ("Protoss Ground Weapons 2").
pub fn item_name(item: Item, level: u8) -> String {
    let name = match item {
        Item::Unit(id) | Item::Building(id) => data::unit(id).map_or("?", |d| d.name),
        Item::Tech(id) => data::tech(id).map_or("?", |d| d.name),
        Item::Upgrade(id) => data::upgrade(id).map_or("?", |d| d.name),
        Item::Scout => SCOUTING,
    };
    if matches!(item, Item::Upgrade(_)) && level > 0 { format!("{name} {level}") } else { name.to_owned() }
}

/// The item a name stands for (see [`item_name`]); letter case does not matter.
pub fn item_from_name(name: &str) -> Option<(Item, u8)> {
    let name = name.trim();
    if name.eq_ignore_ascii_case(SCOUTING) {
        return Some((Item::Scout, 0));
    }
    if let Some(d) = data::UNITS.iter().find(|d| d.name.eq_ignore_ascii_case(name)) {
        let item = if d.kind == Kind::Building { Item::Building(d.id) } else { Item::Unit(d.id) };
        return Some((item, 0));
    }
    if let Some(d) = data::TECHS.iter().find(|d| d.name.eq_ignore_ascii_case(name)) {
        return Some((Item::Tech(d.id), 0));
    }
    if let Some(d) = data::UPGRADES.iter().find(|d| d.name.eq_ignore_ascii_case(name)) {
        // Only 3-level upgrades have a level; without a number it is the first.
        return Some((Item::Upgrade(d.id), u8::from(d.max_level() > 1)));
    }
    let (base, level) = name.rsplit_once(' ')?;
    let level: u8 = level.parse().ok().filter(|l| (1..=3).contains(l))?;
    let d = data::UPGRADES.iter().find(|d| d.name.eq_ignore_ascii_case(base.trim()) && d.max_level() > 1)?;
    Some((Item::Upgrade(d.id), level))
}

/// Race an item belongs to.
pub(super) fn item_race(item: Item) -> Option<Race> {
    match item {
        Item::Unit(id) | Item::Building(id) => data::unit(id).map(|d| d.race),
        Item::Tech(id) => data::tech(id).map(|d| d.race),
        Item::Upgrade(id) => data::upgrade(id).map(|d| d.race),
        Item::Scout => None,
    }
}

/// Production time of an item, in frames.
pub fn build_time(item: Item, level: u8) -> u32 {
    u32::from(match item {
        Item::Unit(id) | Item::Building(id) => return data::total_time(id),
        Item::Tech(id) => data::tech(id).map_or(0, |d| d.time),
        Item::Upgrade(id) => data::upgrade(id).map_or(0, |d| d.time_at(level)),
        Item::Scout => 0,
    })
}

/// The command that orders an item, as a replay would record it.
pub(super) fn source_of(item: Item, race: Race) -> Source {
    const BUILDING_MORPHS: [UnitType; 5] =
        [UnitType::LAIR, UnitType::HIVE, UnitType::GREATER_SPIRE, UnitType::SPORE_COLONY, UnitType::SUNKEN_COLONY];
    match item {
        Item::Tech(_) | Item::Upgrade(_) => Source::Research,
        Item::Scout => Source::Scout,
        Item::Building(id) if BUILDING_MORPHS.contains(&id) => Source::BuildingMorph,
        Item::Building(_) => Source::Build,
        Item::Unit(UnitType::ARCHON | UnitType::DARK_ARCHON) => Source::Merge,
        Item::Unit(_) if race == Race::Zerg => Source::UnitMorph,
        Item::Unit(_) => Source::Train,
    }
}

/// English name of a race, as written in the file.
pub fn race_name(r: Race) -> &'static str {
    match r {
        Race::Zerg => "Zerg",
        Race::Terran => "Terran",
        Race::Protoss => "Protoss",
        Race::Other(_) => "",
    }
}

/// The race a name or a letter stands for.
pub fn race_from_name(s: &str) -> Option<Race> {
    match s.to_ascii_lowercase().as_str() {
        "zerg" | "z" => Some(Race::Zerg),
        "terran" | "t" => Some(Race::Terran),
        "protoss" | "p" => Some(Race::Protoss),
        _ => None,
    }
}

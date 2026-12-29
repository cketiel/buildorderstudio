//! What an item of the palette is like, in rows: the speed and size of a unit, what a research changes.

use replay::build_order::Item;
use replay::data::{self, Kind};
use replay::effects::{self, Change, Effect, SizeClass, Speed, Target};
use replay::ids::{TechType, UnitType};
use replay::position::TILE_SIZE;

use crate::i18n::fill;
use crate::strings as s;

/// One row: what it is about, and what it is.
pub(super) struct Fact {
    pub label: String,
    pub value: String,
}

fn fact(label: &str, value: String) -> Fact {
    Fact { label: label.to_owned(), value }
}

/// What there is to say of an item.
pub(super) fn of(item: Item) -> Vec<Fact> {
    let t = s::tr();
    match item {
        Item::Unit(unit) => {
            let mut rows = Vec::new();
            if let Some(motion) = effects::motion(unit) {
                rows.push(fact(t.fact_speed, speed(motion.normal)));
            }
            rows.extend(size(unit).map(|text| fact(t.fact_size, text)));
            rows
        }
        Item::Building(building) => size(building).map(|text| fact(t.fact_size, text)).into_iter().collect(),
        Item::Upgrade(_) | Item::Tech(_) => {
            let mut rows: Vec<Fact> = effects::effects(item).iter().map(|e| fact(&unit_name(e), change(e.change))).collect();
            if let Item::Tech(tech) = item {
                rows.extend(of_tech(tech));
            }
            rows
        }
        Item::Scout => Vec::new(),
    }
}

/// A speed as the game counts it and as it is seen.
pub(crate) fn speed(speed: Speed) -> String {
    let (pixels, tiles) = (s::decimal(speed.pixels_per_frame(), 2), s::decimal(speed.tiles_per_second(), 1));
    fill(s::tr().fact_speed_value, &[&pixels, &tiles])
}

fn size(unit: UnitType) -> Option<String> {
    let t = s::tr();
    let size = effects::size(unit)?;
    if data::unit(unit).is_some_and(|d| d.kind == Kind::Building) {
        let (width, height) = replay::game_tables::UNITS[unit.index()].place;
        let tiles = |pixels: u16| u32::from(pixels).div_ceil(TILE_SIZE);
        return Some(fill(t.fact_size_building, &[&tiles(width), &tiles(height)]));
    }
    let class = match size.class {
        SizeClass::Small => t.size_small,
        SizeClass::Medium => t.size_medium,
        SizeClass::Large => t.size_large,
    };
    Some(fill(t.fact_size_unit, &[&size.width, &size.height, &class]))
}

fn unit_name(effect: &Effect) -> String {
    let t = s::tr();
    if matches!(effect.change, Change::Shields { .. }) {
        return t.fact_all_shields.to_owned();
    }
    let name = |unit: UnitType| data::unit(unit).map_or("?", |d| d.name);
    let mut name = if effect.unit == UnitType::SIEGE_TANK_SIEGED {
        fill(t.fact_sieged, &[&name(UnitType::SIEGE_TANK)])
    } else {
        name(effect.unit).to_owned()
    };
    if let Change::Damage { against, .. } | Change::Range { against, .. } = effect.change {
        name.push_str(match against {
            Target::Ground if both_ways(effect) => t.fact_ground,
            Target::Air if both_ways(effect) => t.fact_air,
            Target::Any | Target::Ground | Target::Air => "",
        });
    }
    name
}

/// Whether the unit hits both ground and air, each with its own numbers.
fn both_ways(effect: &Effect) -> bool {
    matches!(effect.unit, UnitType::GOLIATH | UnitType::WRAITH | UnitType::SCOUT)
}

/// What a value was and what it becomes, with every level.
fn change(change: Change) -> String {
    let t = s::tr();
    let arrow = |text: &str, from: &dyn std::fmt::Display, to: &dyn std::fmt::Display| fill(text, &[from, to]);
    match change {
        Change::Speed { from, to } => {
            let gain = (to.pixels_per_frame() / from.pixels_per_frame() - 1.0) * 100.0;
            fill(t.fact_faster, &[&s::decimal(from.pixels_per_frame(), 2), &speed(to), &format!("{gain:.0}")])
        }
        Change::Damage { from, bonus, levels, hits, .. } => {
            let times = if hits > 1 { format!("×{hits}") } else { String::new() };
            let last = from + bonus * u16::from(levels);
            let text = if levels > 1 { t.fact_damage_levels } else { t.fact_damage };
            fill(text, &[&format!("{from}{times}"), &bonus, &format!("{last}{times}")])
        }
        Change::Armor { from, bonus, levels } => {
            let text = if levels > 1 { t.fact_armor_levels } else { t.fact_armor };
            fill(text, &[&from, &bonus, &(from + bonus * levels)])
        }
        Change::Shields { levels } => fill(t.fact_armor_levels, &[&0, &1, &levels]),
        Change::Range { from, to, .. } => arrow(t.fact_range, &from, &to),
        Change::Sight { from, to } => arrow(t.fact_sight, &from, &to),
        Change::Energy { from, to } => arrow(t.fact_energy, &from, &to),
        Change::Cooldown { from, to } => arrow(t.fact_cooldown, &from, &to),
        Change::Capacity { from, to } => arrow(t.fact_capacity, &from, &to),
        Change::Transport { room } => fill(t.fact_transport, &[&room]),
    }
}

/// What a tech gives: the numbers of what it unlocks, or the energy each use takes.
fn of_tech(tech: TechType) -> Vec<Fact> {
    let t = s::tr();
    let unlocked = |unit: UnitType| {
        let attack = effects::attack(unit)?;
        let text = fill(t.fact_attack, &[&attack.damage, &attack.range]);
        Some(fact(data::unit(unit).map_or(t.fact_attack_label, |d| d.name), text))
    };
    let mut rows: Vec<Fact> = match tech {
        TechType::TANK_SIEGE_MODE => unlocked(UnitType::SIEGE_TANK_SIEGED).into_iter().collect(),
        TechType::SPIDER_MINES => unlocked(UnitType::SPIDER_MINE).into_iter().collect(),
        TechType::LURKER_ASPECT => unlocked(UnitType::LURKER).into_iter().collect(),
        _ => Vec::new(),
    };
    let energy = replay::game_tables::TECHS.get(tech.index()).map_or(0, |stats| stats.energy);
    if energy > 0 {
        rows.push(fact(t.fact_use, fill(t.fact_use_energy, &[&energy])));
    }
    rows
}

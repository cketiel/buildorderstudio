//! Supply: what the steps give, what the user typed, and how it is written.

use replay::build_order::{Item, Source, Status};
use replay::data;
use replay::header::Race;
use replay::ids::UnitType;

use super::BoFile;
use super::names::source_of;

/// Supply used at the start, in half units: four workers.
const START_SUPPLY_X2: i32 = 8;
/// Supply cap (200), in half units.
const MAX_SUPPLY_X2: u16 = 400;

/// A supply difference found in a build order: the supply typed in a step is
/// not what the steps before it give.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SupplyWarning {
    /// Index of the step.
    pub step: usize,
    /// Supply used the steps give, in half units.
    pub supply_x2: u16,
    /// Supply available the steps give, in half units.
    pub cap_x2: u16,
}

/// Something that gives supply.
struct Provider {
    /// Frame it is finished.
    done: u32,
    /// Frame it is lost.
    gone: u32,
    supply_x2: u16,
}

impl BoFile {
    /// Supply used and available before each step, as the steps give it:
    /// four workers and the main building at the start, each order's supply,
    /// and each supply building or Overlord once it is done (until it is
    /// lost). A supply typed by the user is taken as it is, and the steps
    /// after it count from it.
    fn supply_by_steps(&self) -> Vec<(u16, u16)> {
        let race = self.race();
        let mut used = START_SUPPLY_X2;
        let mut providers: Vec<Provider> = Vec::new();
        self.steps
            .iter()
            .map(|st| {
                let alive = providers.iter().filter(|p| p.done <= st.frame && st.frame < p.gone).map(|p| p.supply_x2);
                let cap = (data::start_supply_cap_x2(race) + alive.sum::<u16>()).min(MAX_SUPPLY_X2);
                let here = (u16::try_from(used.max(0)).unwrap_or(u16::MAX), cap);
                if st.manual_supply {
                    used = i32::from(st.supply_x2);
                }
                if st.carried_out() {
                    used += supply_delta(st.item, race);
                    if let Item::Unit(id) | Item::Building(id) = st.item
                        && let Some(d) = data::unit(id)
                        && d.provides_x2 > 0
                    {
                        let gone = if st.status == Status::Lost { st.end_frame.unwrap_or(u32::MAX) } else { u32::MAX };
                        providers.push(Provider { done: st.frame + u32::from(d.time), gone, supply_x2: d.provides_x2 });
                    }
                }
                here
            })
            .collect()
    }

    /// Works out the supply of every step again from the steps;
    /// a supply typed by the user stays.
    pub fn recompute_supply(&mut self) {
        if let Some(o) = &mut self.opponent {
            o.recompute_supply();
        }
        let by_steps = self.supply_by_steps();
        for (st, (used, cap)) in self.steps.iter_mut().zip(by_steps) {
            if !st.manual_supply {
                st.supply_x2 = used;
                st.cap_x2 = cap;
            }
        }
    }

    /// The step's order takes more supply than is available at its moment.
    pub fn over_supply(&self, i: usize) -> bool {
        let Some(st) = self.steps.get(i) else { return false };
        let delta = supply_delta(st.item, self.race());
        st.carried_out() && delta > 0 && i32::from(st.supply_x2) + delta > i32::from(st.cap_x2)
    }

    /// Steps whose typed supply is not what the steps before them give.
    pub fn supply_warnings(&self) -> Vec<SupplyWarning> {
        self.supply_by_steps()
            .into_iter()
            .enumerate()
            .filter(|&(i, (used, cap))| {
                let st = &self.steps[i];
                st.manual_supply && (st.supply_x2, st.cap_x2) != (used, cap)
            })
            .map(|(step, (supply_x2, cap_x2))| SupplyWarning { step, supply_x2, cap_x2 })
            .collect()
    }
}

/// Change of supply used an order brings, in half units.
pub(crate) fn supply_delta(item: Item, race: Race) -> i32 {
    let supply = |id: UnitType| data::unit(id).map_or(0, |d| i32::from(d.supply_x2));
    match item {
        // Morphs replace the units they come from.
        Item::Unit(UnitType::LURKER) => supply(UnitType::LURKER) - supply(UnitType::HYDRALISK),
        Item::Unit(id @ (UnitType::GUARDIAN | UnitType::DEVOURER)) => supply(id) - supply(UnitType::MUTALISK),
        Item::Unit(UnitType::ARCHON) => supply(UnitType::ARCHON) - 2 * supply(UnitType::HIGH_TEMPLAR),
        Item::Unit(UnitType::DARK_ARCHON) => supply(UnitType::DARK_ARCHON) - 2 * supply(UnitType::DARK_TEMPLAR),
        Item::Unit(id) => supply(id),
        // A Drone becomes the building, except for the buildings that morph.
        Item::Building(_) if race == Race::Zerg && source_of(item, race) == Source::Build => -2,
        _ => 0,
    }
}

/// A supply in half units as the game shows it, with ".5" for an odd half
/// (a single zergling).
pub(super) fn half(x2: u16) -> String {
    if x2.is_multiple_of(2) { (x2 / 2).to_string() } else { format!("{}.5", x2 / 2) }
}

/// A supply as "used/available", as the editor shows it.
pub fn supply_text(used_x2: u16, cap_x2: u16) -> String {
    format!("{}/{}", half(used_x2), half(cap_x2))
}

/// Reads a supply typed as "used/available" or just "used" (then the
/// available supply is `cap_x2`), in half units.
pub fn parse_supply(text: &str, cap_x2: u16) -> Option<(u16, u16)> {
    let text = text.replace(' ', "");
    let (used, cap) = match text.split_once('/') {
        Some((u, c)) => (parse_half(u)?, parse_half(c)?),
        None => (parse_half(&text)?, cap_x2),
    };
    (used <= MAX_SUPPLY_X2 && cap <= MAX_SUPPLY_X2).then_some((used, cap))
}

/// Reads a supply written by [`half`].
pub(super) fn parse_half(s: &str) -> Option<u16> {
    match s.split_once('.') {
        Some((w, "5")) => Some(w.parse::<u16>().ok()? * 2 + 1),
        Some((w, "0" | "")) => Some(w.parse::<u16>().ok()? * 2),
        Some(_) => None,
        None => Some(s.parse::<u16>().ok()? * 2),
    }
}

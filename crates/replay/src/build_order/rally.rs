//! Where the units a building makes go: its rally point.
//!
//! A right click with a building selected, or the Set Rally Point order, sends there the units it makes from
//! then on. The command that trains a unit is given to one building, so the unit is joined to its rally point
//! through the building's tag. A larva is not its Hatchery: the building is the one selected right before the
//! larvae, which is how they are picked with the Select Larva button.

use std::collections::HashMap;

use crate::commands::{RawCommand, op};
use crate::position::Position;
use crate::selection::{Selection, add_new};

/// Orders that set a rally point, on a unit and on the ground (BWAPI, `RallyPointUnit` and `RallyPointTile`).
const ORDERS: [u8; 2] = [39, 40];
/// Times something is selected right before larvae to be taken for a Hatchery.
const HATCHERY_USES: usize = 2;

/// A right click or a rally order, given to a single unit or building.
#[derive(Debug, Clone, Copy)]
struct Click {
    frame: u32,
    /// `None` when it is on itself: the rally point is taken away.
    target: Option<Position>,
}

/// The maker of a unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Maker {
    /// The building that trained it.
    Building(u16),
    /// What was selected before its larva.
    BeforeLarva(u16),
}

/// Per-player tracker, fed with every command of that player.
#[derive(Debug, Default)]
pub(super) struct Rallies {
    selection: Selection,
    /// The last single unit selected before the present selection.
    before: Option<u16>,
    clicks: HashMap<u16, Vec<Click>>,
    /// Units that built or were sent to a unit: workers, and never Hatcheries.
    workers: Vec<u16>,
    /// Buildings that gave a command only a building has.
    buildings: Vec<u16>,
    /// Times each was selected right before the larvae of a morph.
    larva_uses: HashMap<u16, usize>,
}

impl Rallies {
    /// Takes the player's next command. Returns who makes the unit, if it is an order for one.
    pub(super) fn feed(&mut self, cmd: &RawCommand) -> Option<Maker> {
        let single = self.selection.single();
        if self.selection.feed(cmd) && single.is_some() {
            self.before = single;
        }
        match cmd.op {
            op::TRAIN => return single.map(Maker::Building),
            op::UNIT_MORPH => {
                let before = self.before?;
                *self.larva_uses.entry(before).or_default() += 1;
                return Some(Maker::BeforeLarva(before));
            }
            op::BUILDING_MORPH | op::TECH | op::UPGRADE => add_new(&mut self.buildings, self.selection.units()),
            op::BUILD => add_new(&mut self.workers, self.selection.units()),
            op::RIGHT_CLICK | op::RIGHT_CLICK_121 => self.click(cmd, single),
            op::TARGETED_ORDER if cmd.payload.get(8).is_some_and(|o| ORDERS.contains(o)) => self.click(cmd, single),
            op::TARGETED_ORDER_121 if cmd.payload.get(10).is_some_and(|o| ORDERS.contains(o)) => self.click(cmd, single),
            _ => {}
        }
        None
    }

    fn click(&mut self, cmd: &RawCommand, single: Option<u16>) {
        let (Some(tag), Some(x), Some(y)) = (single, cmd.u16_at(0), cmd.u16_at(2)) else { return };
        let itself = cmd.u16_at(4) == Some(tag);
        let target = (!itself).then_some(Position { x: x.into(), y: y.into() });
        self.clicks.entry(tag).or_default().push(Click { frame: cmd.frame, target });
    }

    /// The rally point of a maker at a frame, if it had one.
    pub(super) fn at(&self, maker: Maker, frame: u32) -> Option<Position> {
        let tag = match maker {
            Maker::Building(tag) => tag,
            Maker::BeforeLarva(tag) => {
                let hatchery = self.buildings.contains(&tag) || self.larva_uses.get(&tag).is_some_and(|&uses| uses >= HATCHERY_USES);
                if !hatchery || self.workers.contains(&tag) {
                    return None;
                }
                tag
            }
        };
        self.clicks.get(&tag)?.iter().rfind(|c| c.frame <= frame)?.target
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GATEWAY: u16 = 0x1234;

    fn feed(rallies: &mut Rallies, frame: u32, op: u8, payload: &[u8]) -> Option<Maker> {
        rallies.feed(&RawCommand { frame, player: 0, op, payload })
    }

    fn select(rallies: &mut Rallies, frame: u32, tag: u16) {
        let [low, high] = tag.to_le_bytes();
        feed(rallies, frame, op::SELECT, &[1, low, high]);
    }

    /// A right click at (300, 200), on the unit `on` (0: the ground).
    fn right_click(rallies: &mut Rallies, frame: u32, on: u16) {
        let [low, high] = on.to_le_bytes();
        feed(rallies, frame, op::RIGHT_CLICK, &[44, 1, 200, 0, low, high, 0, 0, 0]);
    }

    #[test]
    fn a_unit_goes_to_the_rally_point_of_its_building() {
        let mut rallies = Rallies::default();
        select(&mut rallies, 100, GATEWAY);
        let maker = feed(&mut rallies, 110, op::TRAIN, &[65, 0]).unwrap();
        assert_eq!(rallies.at(maker, 900), None);
        right_click(&mut rallies, 200, 0);
        assert_eq!(rallies.at(maker, 199), None);
        assert_eq!(rallies.at(maker, 900), Some(Position { x: 300, y: 200 }));
        right_click(&mut rallies, 500, GATEWAY);
        assert_eq!(rallies.at(maker, 900), None, "on itself, it is taken away");
    }

    #[test]
    fn a_larva_goes_to_the_rally_point_of_the_hatchery_selected_before() {
        let (hatchery, larva) = (7, 8);
        let mut rallies = Rallies::default();
        select(&mut rallies, 100, hatchery);
        right_click(&mut rallies, 101, 0);
        select(&mut rallies, 102, larva);
        let first = feed(&mut rallies, 103, op::UNIT_MORPH, &[37, 0]).unwrap();
        assert_eq!(rallies.at(first, 900), None, "once may be chance");
        feed(&mut rallies, 104, op::UNIT_MORPH, &[37, 0]);
        assert_eq!(rallies.at(first, 900), Some(Position { x: 300, y: 200 }));
        feed(&mut rallies, 105, op::BUILD, &[]);
        select(&mut rallies, 106, hatchery);
        feed(&mut rallies, 107, op::BUILD, &[]);
        assert_eq!(rallies.at(first, 900), None, "what builds is a Drone");
    }
}

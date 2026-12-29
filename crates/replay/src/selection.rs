//! What a player has selected, following the selections and the hotkey groups of the command stream.
//!
//! Units are known by their tag, the number commands name them by. Payload layouts follow screp v1.14.2
//! (`repcmd/types.go`).

use crate::commands::{RawCommand, op};

/// Bytes of a unit tag in a selection, before and since 1.21.
const SHORT_TAG: usize = 2;
const LONG_TAG: usize = 4;
/// Hotkey groups of a player.
const GROUPS: usize = 10;

/// What a hotkey command does with its group.
mod hotkey {
    pub(super) const ASSIGN: u8 = 0;
    pub(super) const RECALL: u8 = 1;
    pub(super) const ADD: u8 = 2;
}

/// The units a player has selected, and its groups.
#[derive(Debug, Default, Clone)]
pub(crate) struct Selection {
    units: Vec<u16>,
    groups: [Vec<u16>; GROUPS],
}

impl Selection {
    /// The tags of the units selected.
    pub(crate) fn units(&self) -> &[u16] {
        &self.units
    }

    /// The unit selected, when there is only one.
    pub(crate) fn single(&self) -> Option<u16> {
        match self.units[..] {
            [unit] => Some(unit),
            _ => None,
        }
    }

    /// Follows a command. Returns whether it replaced what was selected.
    pub(crate) fn feed(&mut self, cmd: &RawCommand) -> bool {
        match cmd.op {
            op::SELECT => self.units = tags(cmd, SHORT_TAG),
            op::SELECT_121 => self.units = tags(cmd, LONG_TAG),
            op::SELECT_ADD => add_new(&mut self.units, &tags(cmd, SHORT_TAG)),
            op::SELECT_ADD_121 => add_new(&mut self.units, &tags(cmd, LONG_TAG)),
            op::SELECT_REMOVE => remove(&mut self.units, &tags(cmd, SHORT_TAG)),
            op::SELECT_REMOVE_121 => remove(&mut self.units, &tags(cmd, LONG_TAG)),
            op::HOTKEY => return self.hotkey(cmd.payload),
            _ => {}
        }
        matches!(cmd.op, op::SELECT | op::SELECT_121)
    }

    fn hotkey(&mut self, payload: &[u8]) -> bool {
        let &[action, group, ..] = payload else { return false };
        let group = usize::from(group) % GROUPS;
        match action {
            hotkey::ASSIGN => self.groups[group].clone_from(&self.units),
            hotkey::RECALL => self.units.clone_from(&self.groups[group]),
            hotkey::ADD => add_new(&mut self.groups[group], &self.units),
            _ => {}
        }
        action == hotkey::RECALL
    }
}

/// Tags of a select command, each of `size` bytes; the first two tell the unit.
fn tags(cmd: &RawCommand, size: usize) -> Vec<u16> {
    let count = cmd.payload.first().copied().map_or(0, usize::from);
    (0..count).filter_map(|i| cmd.u16_at(1 + i * size)).collect()
}

/// Adds the units a list does not have yet.
pub(crate) fn add_new(list: &mut Vec<u16>, units: &[u16]) {
    for unit in units {
        if !list.contains(unit) {
            list.push(*unit);
        }
    }
}

fn remove(list: &mut Vec<u16>, units: &[u16]) {
    list.retain(|unit| !units.contains(unit));
}

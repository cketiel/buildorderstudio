//! Selections and hotkey groups, and the link between the game's unit tags and the engine's units.
//!
//! A replay names units by tag: a place in the game's unit table and its generation. A unit keeps its tag
//! while it morphs.

use std::collections::HashSet;

use replay::commands::{RawCommand, op};

use crate::slots::{TaggedPlace, UnitTag};
use crate::world::{PlayerId, Unit, UnitId, World};

/// Hotkey groups of a player.
const GROUPS: usize = 10;

/// What a player has selected, and their hotkey groups.
#[derive(Debug, Clone, Default)]
pub(crate) struct Selection {
    tags: Vec<UnitTag>,
    groups: [Vec<UnitTag>; GROUPS],
}

/// A command that changes a selection or a hotkey group.
#[derive(Debug)]
pub(crate) enum SelectionCommand {
    Replace(Vec<UnitTag>),
    Add(Vec<UnitTag>),
    Remove(Vec<UnitTag>),
    /// The selection becomes the group.
    AssignGroup(usize),
    /// The group becomes the selection.
    RecallGroup(usize),
    /// The selection joins the group.
    AddToGroup(usize),
}

impl SelectionCommand {
    /// `None` if the command does not change a selection or a group.
    pub(crate) fn read(command: &RawCommand) -> Option<Self> {
        Some(match command.op {
            op::SELECT | op::SELECT_121 => SelectionCommand::Replace(tags(command)),
            op::SELECT_ADD | op::SELECT_ADD_121 => SelectionCommand::Add(tags(command)),
            op::SELECT_REMOVE | op::SELECT_REMOVE_121 => SelectionCommand::Remove(tags(command)),
            op::HOTKEY => {
                let &[action, group, ..] = command.payload else { return None };
                let group = usize::from(group) % GROUPS;
                match action {
                    0 => SelectionCommand::AssignGroup(group),
                    1 => SelectionCommand::RecallGroup(group),
                    2 => SelectionCommand::AddToGroup(group),
                    _ => return None,
                }
            }
            _ => return None,
        })
    }
}

/// The tags of a selection command: two bytes each before 1.21, four since.
fn tags(command: &RawCommand) -> Vec<UnitTag> {
    let count = command.payload.first().copied().map_or(0, usize::from);
    let tags = command.payload.get(1..).unwrap_or_default();
    if matches!(command.op, op::SELECT | op::SELECT_ADD | op::SELECT_REMOVE) {
        tags.as_chunks().0.iter().take(count).map(|b| UnitTag(u16::from_le_bytes(*b).into())).collect()
    } else {
        tags.as_chunks().0.iter().take(count).map(|b| UnitTag(u32::from_le_bytes(*b))).collect()
    }
}

/// Adds the tags a list does not have yet.
fn add_new(list: &mut Vec<UnitTag>, tags: &[UnitTag]) {
    for tag in tags {
        if !list.contains(tag) {
            list.push(*tag);
        }
    }
}

impl Selection {
    /// The units selected.
    pub(crate) fn tags(&self) -> &[UnitTag] {
        &self.tags
    }

    pub(crate) fn apply(&mut self, command: SelectionCommand) {
        match command {
            SelectionCommand::Replace(tags) => self.tags = tags,
            SelectionCommand::Add(tags) => add_new(&mut self.tags, &tags),
            SelectionCommand::Remove(gone) => self.tags.retain(|t| !gone.contains(t)),
            SelectionCommand::AssignGroup(group) => self.groups[group].clone_from(&self.tags),
            SelectionCommand::RecallGroup(group) => self.tags.clone_from(&self.groups[group]),
            SelectionCommand::AddToGroup(group) => add_new(&mut self.groups[group], &self.tags),
        }
    }
}

/// The link between tags and units. A tag names a place of the unit table and its generation (CMD-REF-001);
/// the engine's own table (MDL-WLD-021) usually gives each unit the same place as the game. Where they differ,
/// because a unit the engine did not see died or was made in another order, the command's tag wins: the unit
/// the command needs moves to the named place, swapping with the unit the engine had put there.
///
/// A unit is **confirmed** once a command names its exact tag. When a later command names its place with a
/// newer generation, the unit has died (MDL-WLD-021a).
#[derive(Debug, Default)]
pub(crate) struct TagResolver {
    confirmed: HashSet<UnitId>,
}

/// What the tags of a command tell.
#[derive(Debug, Default)]
pub(crate) struct Resolved {
    /// The units that can obey.
    pub(crate) units: Vec<UnitId>,
    /// Confirmed units the tags prove dead.
    pub(crate) dead: Vec<UnitId>,
}

impl TagResolver {
    /// The units of `owner` named by `tags` that satisfy `can_obey`, at most `limit`.
    pub(crate) fn resolve(
        &mut self,
        world: &mut World,
        owner: PlayerId,
        tags: &[UnitTag],
        limit: usize,
        can_obey: impl Fn(&Unit) -> bool,
    ) -> Resolved {
        let mut resolved = Resolved::default();
        for &tag in tags {
            if resolved.units.len() >= limit {
                break;
            }
            let Some(tagged) = world.slots.decode(tag) else { continue };
            let holder = world.slots.holder(tagged.place).filter(|&u| world[u].is_alive());
            let is_current = world.slots.is_current(tagged);
            if is_current {
                if let Some(unit) = holder.filter(|&u| can_obey(&world[u])) {
                    self.confirmed.insert(unit);
                    if !resolved.units.contains(&unit) {
                        resolved.units.push(unit);
                    }
                    continue;
                }
                // A confirmed unit of another type, or a building (a Hatchery whose Larvae obey): the player
                // selected it with units that can obey.
                if holder.is_some_and(|u| self.confirmed.contains(&u)) {
                    continue;
                }
            }
            // The game's table differs from the engine's here.
            if let Some(unit) = holder.filter(|u| !is_current && self.confirmed.contains(u)) {
                resolved.dead.push(unit);
                world[unit].place = None;
                world.slots.set_holder(tagged.place, None);
            }
            let candidate = world
                .units_of(owner)
                .find(|(id, unit)| can_obey(unit) && !self.confirmed.contains(id) && !resolved.units.contains(id))
                .map(|(id, _)| id);
            if let Some(unit) = candidate {
                // Placed by its type, not by its tag: not confirmed, since it may be another unit of that type.
                move_to(world, unit, tagged);
                resolved.units.push(unit);
            }
        }
        resolved
    }
}

/// Puts a unit in the place a tag names. An unconfirmed unit the engine had put there takes the unit's old
/// place; with none, the old place goes back to the free list.
fn move_to(world: &mut World, unit: UnitId, tagged: TaggedPlace) {
    let place = tagged.place;
    let generation = world.slots.next_generation(tagged);
    let old_place = world[unit].place;
    let other = world.slots.holder(place).filter(|&u| u != unit && world[u].is_alive());
    if let (Some(other), Some(old_place)) = (other, old_place) {
        world.slots.set_holder(old_place, Some(other));
        world[other].place = Some(old_place);
        world.slots.set_generation(place, generation);
        world.slots.set_holder(place, Some(unit));
    } else {
        if let Some(old_place) = old_place {
            world.slots.give_back(old_place);
        }
        if let Some(other) = other {
            world[other].place = None;
        }
        world.slots.take_place(TaggedPlace { place, generation }, unit);
    }
    world[unit].place = Some(place);
}

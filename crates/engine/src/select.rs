//! Selections and hotkey groups, and the link between the game's unit tags and the engine's units.
//!
//! A replay names units by tag: a place in the game's unit table and its generation. A unit keeps its tag
//! while it morphs.

use std::collections::HashSet;

use crate::world::{UnitId, World};

/// What a player has selected, and their hotkey groups.
#[derive(Debug, Clone, Default)]
pub struct Selection {
    pub tags: Vec<u32>,
    groups: [Vec<u32>; 10],
}

impl Selection {
    /// Applies a selection or hotkey command. `op` and `payload` are the command's.
    pub fn apply(&mut self, op: u8, payload: &[u8]) {
        match op {
            0x09 => self.tags = tags(payload, 2),
            0x63 => self.tags = tags(payload, 4),
            0x0a | 0x64 => {
                for t in tags(payload, if op == 0x0a { 2 } else { 4 }) {
                    if !self.tags.contains(&t) {
                        self.tags.push(t);
                    }
                }
            }
            0x0b | 0x65 => {
                let gone = tags(payload, if op == 0x0b { 2 } else { 4 });
                self.tags.retain(|t| !gone.contains(t));
            }
            0x13 if payload.len() >= 2 => {
                let g = payload[1] as usize % 10;
                match payload[0] {
                    0 => self.groups[g] = self.tags.clone(),
                    1 => self.tags = self.groups[g].clone(),
                    2 => {
                        for t in self.tags.clone() {
                            if !self.groups[g].contains(&t) {
                                self.groups[g].push(t);
                            }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

/// Whether the command changes a selection or a hotkey group.
pub fn is_selection(op: u8) -> bool {
    matches!(op, 0x09..=0x0b | 0x63..=0x65 | 0x13)
}

fn tags(payload: &[u8], width: usize) -> Vec<u32> {
    let n = payload.first().copied().unwrap_or(0) as usize;
    (0..n)
        .filter_map(|i| {
            let b = payload.get(1 + i * width..1 + (i + 1) * width)?;
            Some(if width == 2 { u16::from_le_bytes([b[0], b[1]]) as u32 } else { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) })
        })
        .collect()
}

/// The link between tags and units. A tag names a place of the unit table and its generation (CMD-REF-001);
/// the engine's own table (MDL-WLD-021) usually gives each unit the same place as the game. Where they differ,
/// because a unit the engine did not see died or was made in another order, the command's tag wins: the unit
/// the command needs moves to the named place, swapping with the unit the engine had put there.
///
/// A unit is **confirmed** once a command names its exact tag. When a later command names its place with a
/// newer generation, the unit has died (MDL-WLD-021a).
#[derive(Debug, Default)]
pub struct Tags {
    confirmed: HashSet<UnitId>,
}

impl Tags {
    /// The units named by `tags` that satisfy `want`, at most `limit`, and the confirmed units their tags prove
    /// dead.
    pub fn resolve(
        &mut self,
        world: &mut World,
        owner: usize,
        tags: &[u32],
        limit: usize,
        want: impl Fn(&crate::world::Unit) -> bool,
    ) -> (Vec<UnitId>, Vec<UnitId>) {
        let (mut out, mut dead) = (Vec::new(), Vec::new());
        for &t in tags {
            if out.len() >= limit {
                break;
            }
            let Some((place, generation)) = world.slots.decode(t) else { continue };
            let holder = world.slots.holder(place).filter(|&u| world.units[u].alive());
            if world.slots.same_generation(place, generation) {
                if let Some(u) = holder.filter(|&u| want(&world.units[u])) {
                    self.confirmed.insert(u);
                    if !out.contains(&u) {
                        out.push(u);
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
            if let Some(u) = holder.filter(|u| self.confirmed.contains(u))
                && !world.slots.same_generation(place, generation)
            {
                dead.push(u);
                world.units[u].place = None;
                world.slots.set_holder(place, None);
            }
            let candidate =
                world.units_of(owner).find(|(id, u)| want(u) && !self.confirmed.contains(id) && !out.contains(id)).map(|(id, _)| id);
            let Some(v) = candidate else { continue };
            // Placed by its type, not by its tag: not confirmed, since it may be another unit of that type.
            move_to(world, v, place, generation);
            out.push(v);
        }
        (out, dead)
    }
}

/// Puts unit `v` in `place`, with the generation a tag gave (modulo 32 in a 1,700-unit table). An unconfirmed
/// unit the engine had put there takes `v`'s old place; with none, `v`'s old place goes back to the free list.
fn move_to(world: &mut World, v: UnitId, place: u16, generation: u32) {
    let old = world.units[v].place;
    let other = world.slots.holder(place).filter(|&w| w != v && world.units[w].alive());
    let g = world.slots.next_generation(place, generation);
    match (other, old) {
        (Some(w), Some(o)) => {
            world.slots.set_holder(o, Some(w));
            world.units[w].place = Some(o);
            world.slots.set_generation(place, g);
            world.slots.set_holder(place, Some(v));
        }
        _ => {
            if let Some(o) = old {
                world.slots.give_back(o);
            }
            if let Some(w) = other {
                world.units[w].place = None;
            }
            world.slots.take_place(place, g, v);
        }
    }
    world.units[v].place = Some(place);
}

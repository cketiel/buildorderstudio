//! The game's unit table: which place each unit takes, and the tags commands name units by
//! (MDL-WLD-020 to MDL-WLD-022, CMD-REF-001).
//!
//! Free places form a list. A new unit takes the first one; places are added to the end 17 at a time, first
//! place 0 and then from the top of the table down. A dead unit's place comes back once its death animation
//! ends, in second position.

use std::collections::VecDeque;

use crate::world::UnitId;

/// Places added to the free list at a time.
const GROWTH: u16 = 17;
/// Size of the table without an `LMTS` extension.
pub const DEFAULT_LIMIT: u16 = 1700;

#[derive(Debug, Clone)]
pub struct Slots {
    limit: u16,
    /// Places created so far.
    size: u16,
    free: VecDeque<u16>,
    /// Units each place has held.
    generation: Vec<u32>,
    /// The engine unit in each place, if the engine knows it.
    holder: Vec<Option<UnitId>>,
    /// Places that come back to the free list: frame, place.
    returning: Vec<(u32, u16)>,
}

impl Default for Slots {
    fn default() -> Self {
        Slots::new(DEFAULT_LIMIT as u32)
    }
}

impl Slots {
    pub fn new(limit: u32) -> Slots {
        let limit = limit.clamp(1, 8191) as u16;
        Slots {
            limit,
            size: 0,
            free: VecDeque::new(),
            generation: vec![0; limit as usize],
            holder: vec![None; limit as usize],
            returning: Vec::new(),
        }
    }

    fn grow(&mut self) {
        for _ in 0..GROWTH.min(self.limit - self.size) {
            self.free.push_back(if self.size == 0 { 0 } else { self.limit - self.size });
            self.size += 1;
        }
    }

    /// Gives the next free place to `unit` (`None` for a unit the engine does not simulate, like a mineral
    /// field). `None` when the table is full.
    pub fn take(&mut self, unit: Option<UnitId>) -> Option<u16> {
        if self.size < self.limit && self.free.len() <= 1 {
            self.grow();
        }
        let place = self.free.pop_front()?;
        self.generation[place as usize] += 1;
        self.holder[place as usize] = unit;
        Some(place)
    }

    /// Takes a given place, out of turn: a replay showed that a new unit is there.
    pub fn take_place(&mut self, place: u16, generation: u32, unit: UnitId) {
        while self.size < self.limit && !self.free.contains(&place) && self.created(place) {
            self.grow();
        }
        self.free.retain(|&p| p != place);
        self.returning.retain(|&(_, p)| p != place);
        self.generation[place as usize] = generation;
        self.holder[place as usize] = Some(unit);
    }

    /// Whether a place does not exist yet.
    fn created(&self, place: u16) -> bool {
        let order = if place == 0 { 0 } else { self.limit - place };
        order >= self.size
    }

    /// The unit in a place leaves it now; the place comes back to the free list `delay` frames later.
    pub fn release(&mut self, place: u16, frame: u32, delay: u32) {
        self.holder[place as usize] = None;
        self.returning.push((frame + delay, place));
    }

    /// Places whose time has come go back to the free list, second position.
    pub fn step(&mut self, frame: u32) {
        let mut i = 0;
        while i < self.returning.len() {
            if self.returning[i].0 <= frame {
                let (_, place) = self.returning.remove(i);
                let at = self.free.len().min(1);
                self.free.insert(at, place);
            } else {
                i += 1;
            }
        }
    }

    /// The unit in a place.
    pub fn holder(&self, place: u16) -> Option<UnitId> {
        self.holder[place as usize]
    }

    pub fn generation(&self, place: u16) -> u32 {
        self.generation[place as usize]
    }

    pub fn set_holder(&mut self, place: u16, unit: Option<UnitId>) {
        self.holder[place as usize] = unit;
    }

    /// The tag commands name the unit in a place by.
    pub fn tag(&self, place: u16) -> u32 {
        let generation = self.generation[place as usize];
        if self.limit <= DEFAULT_LIMIT { (place as u32 + 1) | (generation % 32) << 11 } else { (place as u32 + 1) | generation << 13 }
    }

    /// Place and generation a tag names; the generation is modulo 32 in a 1,700-unit table. `None` for no
    /// unit or a place outside the table.
    pub fn decode(&self, tag: u32) -> Option<(u16, u32)> {
        let (index, generation) = if self.limit <= DEFAULT_LIMIT { (tag & 0x7ff, (tag >> 11) & 0x1f) } else { (tag & 0x1fff, tag >> 13) };
        if index == 0 || index > self.limit as u32 {
            return None;
        }
        Some((index as u16 - 1, generation))
    }

    /// Whether a place's generation matches the generation of a tag.
    pub fn same_generation(&self, place: u16, generation: u32) -> bool {
        self.same_generation_value(self.generation[place as usize], generation)
    }

    /// Whether a generation matches the generation of a tag.
    pub fn same_generation_value(&self, g: u32, generation: u32) -> bool {
        if self.limit <= DEFAULT_LIMIT { g % 32 == generation % 32 } else { g == generation }
    }

    /// The generation a tag gives a place: the tag's own in a large table; in a 1,700-unit table, where the
    /// tag keeps it modulo 32, the smallest one not below the place's current generation.
    pub fn next_generation(&self, place: u16, generation: u32) -> u32 {
        if self.limit > DEFAULT_LIMIT {
            return generation;
        }
        let g = self.generation[place as usize];
        g + (generation % 32 + 32 - g % 32) % 32
    }

    pub fn set_generation(&mut self, place: u16, generation: u32) {
        self.generation[place as usize] = generation;
    }

    /// A place the engine gave by mistake goes back to the front of the free list, undoing the take.
    pub fn give_back(&mut self, place: u16) {
        self.holder[place as usize] = None;
        self.generation[place as usize] = self.generation[place as usize].saturating_sub(1);
        self.free.push_front(place);
    }

    /// Whether a place is held by a unit or waits to come back.
    pub fn in_use(&self, place: u16) -> bool {
        !self.created(place) && !self.free.contains(&place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_of_places() {
        let mut s = Slots::new(1700);
        let first: Vec<u16> = (0..20).map(|_| s.take(None).unwrap()).collect();
        assert_eq!(&first[..4], &[0, 1699, 1698, 1697]);
        assert_eq!(first[19], 1681);
        // A freed place comes back second.
        s.release(1699, 0, 3);
        s.step(3);
        let next = s.take(None).unwrap();
        let after = s.take(None).unwrap();
        assert_eq!((next, after), (1680, 1699));
        assert_eq!(s.tag(1699), 1700 | 2 << 11);
        assert_eq!(s.decode(s.tag(1699)), Some((1699, 2)));
    }
}

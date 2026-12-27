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
const DEFAULT_LIMIT: u16 = 1700;
/// Largest table a tag can name.
const MAX_LIMIT: u16 = 8191;
/// Generations a tag tells apart in a table of [`DEFAULT_LIMIT`] places.
const SHORT_GENERATIONS: u32 = 32;

/// A place of the unit table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Place(u16);

impl Place {
    fn index(self) -> usize {
        self.0.into()
    }
}

/// What a replay names a unit by: its place and the generation of the place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct UnitTag(pub(crate) u32);

/// A place, and how many units it has held when the named one was there. In a table of [`DEFAULT_LIMIT`]
/// places the generation is modulo [`SHORT_GENERATIONS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TaggedPlace {
    pub(crate) place: Place,
    pub(crate) generation: u32,
}

/// A place that will be free again.
#[derive(Debug, Clone, Copy)]
struct Returning {
    frame: u32,
    place: Place,
}

/// The unit table.
#[derive(Debug, Clone)]
pub(crate) struct Slots {
    limit: u16,
    /// Places created so far.
    size: u16,
    free: VecDeque<Place>,
    /// Units each place has held.
    generations: Vec<u32>,
    /// The engine unit in each place, if the engine knows it.
    holders: Vec<Option<UnitId>>,
    returning: Vec<Returning>,
}

impl Default for Slots {
    fn default() -> Self {
        Slots::new(DEFAULT_LIMIT.into())
    }
}

impl Slots {
    /// A table of `limit` places, or as near as tags allow.
    pub(crate) fn new(limit: u32) -> Self {
        let limit = u16::try_from(limit).unwrap_or(MAX_LIMIT).clamp(1, MAX_LIMIT);
        Slots {
            limit,
            size: 0,
            free: VecDeque::new(),
            generations: vec![0; limit.into()],
            holders: vec![None; limit.into()],
            returning: Vec::new(),
        }
    }

    fn grow(&mut self) {
        for _ in 0..GROWTH.min(self.limit - self.size) {
            self.free.push_back(Place(if self.size == 0 { 0 } else { self.limit - self.size }));
            self.size += 1;
        }
    }

    /// Gives the next free place to `unit` (`None` for a unit the engine does not simulate, like a mineral
    /// field). `None` when the table is full.
    pub(crate) fn take(&mut self, unit: Option<UnitId>) -> Option<Place> {
        if self.size < self.limit && self.free.len() <= 1 {
            self.grow();
        }
        let place = self.free.pop_front()?;
        self.generations[place.index()] += 1;
        self.holders[place.index()] = unit;
        Some(place)
    }

    /// Takes a given place, out of turn: a replay showed that a new unit is there.
    pub(crate) fn take_place(&mut self, TaggedPlace { place, generation }: TaggedPlace, unit: UnitId) {
        while self.size < self.limit && !self.free.contains(&place) && !self.exists(place) {
            self.grow();
        }
        self.free.retain(|&p| p != place);
        self.returning.retain(|r| r.place != place);
        self.generations[place.index()] = generation;
        self.holders[place.index()] = Some(unit);
    }

    /// Whether a place has been created.
    fn exists(&self, place: Place) -> bool {
        let order = if place.0 == 0 { 0 } else { self.limit - place.0 };
        order < self.size
    }

    /// The unit in a place leaves it now; the place comes back to the free list on `frame`.
    pub(crate) fn release(&mut self, place: Place, frame: u32) {
        self.holders[place.index()] = None;
        self.returning.push(Returning { frame, place });
    }

    /// Places whose time has come go back to the free list, second position.
    pub(crate) fn step(&mut self, frame: u32) {
        for back in self.returning.extract_if(.., |r| r.frame <= frame) {
            let second = self.free.len().min(1);
            self.free.insert(second, back.place);
        }
    }

    /// The unit in a place.
    pub(crate) fn holder(&self, place: Place) -> Option<UnitId> {
        self.holders[place.index()]
    }

    pub(crate) fn set_holder(&mut self, place: Place, unit: Option<UnitId>) {
        self.holders[place.index()] = unit;
    }

    /// Whether tags keep the generation modulo [`SHORT_GENERATIONS`].
    fn has_short_tags(&self) -> bool {
        self.limit <= DEFAULT_LIMIT
    }

    /// The place a tag names. `None` for no unit or a place outside the table.
    pub(crate) fn decode(&self, UnitTag(tag): UnitTag) -> Option<TaggedPlace> {
        let index_bits = if self.has_short_tags() { 11 } else { 13 };
        let number = u16::try_from(tag & ((1 << index_bits) - 1)).ok()?;
        if number > self.limit {
            return None;
        }
        let generation = tag >> index_bits;
        let generation = if self.has_short_tags() { generation % SHORT_GENERATIONS } else { generation };
        Some(TaggedPlace { place: Place(number.checked_sub(1)?), generation })
    }

    /// Whether a tag names the unit that is in its place now, and not an earlier or later one.
    pub(crate) fn is_current(&self, tagged: TaggedPlace) -> bool {
        self.next_generation(tagged) == self.generations[tagged.place.index()]
    }

    /// The generation a tag gives a place: the tag's own in a large table; in a small one, where the tag
    /// keeps only its remainder, the smallest one not below the place's current generation.
    pub(crate) fn next_generation(&self, TaggedPlace { place, generation }: TaggedPlace) -> u32 {
        if !self.has_short_tags() {
            return generation;
        }
        let current = self.generations[place.index()];
        current + (generation % SHORT_GENERATIONS + SHORT_GENERATIONS - current % SHORT_GENERATIONS) % SHORT_GENERATIONS
    }

    pub(crate) fn set_generation(&mut self, place: Place, generation: u32) {
        self.generations[place.index()] = generation;
    }

    /// A place the engine gave by mistake goes back to the front of the free list, undoing the take.
    pub(crate) fn give_back(&mut self, place: Place) {
        self.holders[place.index()] = None;
        self.generations[place.index()] = self.generations[place.index()].saturating_sub(1);
        self.free.push_front(place);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_go_from_the_top_down_and_come_back_second() {
        let mut slots = Slots::new(1700);
        let first: Vec<u16> = (0..20).map(|_| slots.take(None).unwrap().0).collect();
        assert_eq!(&first[..4], &[0, 1699, 1698, 1697]);
        assert_eq!(first[19], 1681);
        slots.release(Place(1699), 3);
        slots.step(3);
        assert_eq!([slots.take(None), slots.take(None)], [Some(Place(1680)), Some(Place(1699))]);
        // The place holds its second unit.
        let tagged = slots.decode(UnitTag(1700 + (2 << 11))).unwrap();
        assert_eq!(tagged, TaggedPlace { place: Place(1699), generation: 2 });
        assert!(slots.is_current(tagged));
    }

    #[test]
    fn a_tag_outside_the_table_names_nothing() {
        let slots = Slots::new(1700);
        assert_eq!(slots.decode(UnitTag(0)), None);
        assert_eq!(slots.decode(UnitTag(1701)), None);
    }
}

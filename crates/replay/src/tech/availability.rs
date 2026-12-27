//! Whether something can be ordered at a moment of a build order.

use crate::build_order::{Event, Item, Source};
use crate::header::Race;

use super::{Missing, check};

/// Whether an item can be ordered at a moment, given the orders before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    /// It can be ordered then.
    Ready,
    /// What it needs is already ordered but not finished: it can be ordered
    /// from frame `at` on.
    Wait {
        /// What is not finished yet.
        missing: Missing,
        /// First frame it can be ordered at.
        at: u32,
    },
    /// What it needs is not ordered at all.
    Locked(Missing),
}

/// Tells whether `item` (taking `time` frames) can be ordered at frame `at`,
/// after the orders of `events` given up to then (later ones do not count).
pub fn availability(race: Race, events: &[Event], item: Item, level: u8, time: u32, at: u32) -> Availability {
    let before: Vec<Event> = events.iter().filter(|e| e.frame <= at).cloned().collect();
    let missing_at = |frame: u32| {
        let mut v = before.clone();
        let source = if matches!(item, Item::Tech(_) | Item::Upgrade(_)) { Source::Research } else { Source::Build };
        v.push(Event { done_frame: frame + time, level, ..Event::new(frame, item, source) });
        let last = v.len() - 1;
        check(race, &v).into_iter().find(|p| p.event == last).map(|p| p.missing)
    };
    let Some(missing) = missing_at(at) else { return Availability::Ready };
    let mut later: Vec<u32> = before.iter().map(|e| e.done_frame).filter(|&d| d > at).collect();
    later.sort_unstable();
    later.dedup();
    match later.into_iter().find(|&f| missing_at(f).is_none()) {
        Some(f) => Availability::Wait { missing, at: f },
        None => Availability::Locked(missing),
    }
}

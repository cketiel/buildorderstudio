//! Build Order Studio's game simulator.
//!
//! [`Game`] plays a replay frame by frame from its commands. Each system (production, larvae, construction,
//! economy) runs in a fixed phase of the frame. A system that does not yet follow the game exactly says so:
//! every event it reports carries a [`Precision`].

#![forbid(unsafe_code)]

pub mod build_order;
mod economy;
pub mod game;
mod gather;
pub mod map;
pub mod rng;
mod rules;
mod select;
mod slots;
pub mod world;

pub use game::{Entry, Game};

/// Frames between two checks of a unit's order: many durations are multiples of it (LRV-GEN-001).
const ORDER_CYCLE: u32 = 9;

/// How far a result can be trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precision {
    /// Computed with the game's rules and data.
    Exact,
    /// Computed with an approximation; the reason names it.
    Approximate(Approximation),
}

/// The approximations the engine still makes (docs/engine/current-model.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Approximation {
    /// Income is a rate per worker, not the gathering cycle (A1).
    Income,
    /// The walk of a worker to a building site is a constant (A2).
    WorkerWalk,
    /// Units never die (A3).
    NoDeaths,
    /// The building that takes an order is guessed, since selections are not resolved to units.
    Producer,
    /// The cycle in which a hatchery checks its larvae is not aligned with the game's.
    LarvaPhase,
    /// A duration not yet measured (Zerg buildings, morphs, research).
    Timing,
}

impl Precision {
    /// The less precise of two results.
    #[must_use]
    pub fn and(self, other: Precision) -> Precision {
        if self == Precision::Exact { other } else { self }
    }
}

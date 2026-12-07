//! Build Order Studio's game simulator.
//!
//! [`Game`] plays a replay frame by frame from its commands. Each system (production, larvae, construction,
//! economy) runs in a fixed phase of the frame. A system that does not yet follow the game exactly says so:
//! every event it reports carries a [`Precision`].

pub mod build_order;
pub mod economy;
pub mod game;
pub mod gather;
pub mod map;
pub mod rng;
pub mod select;
pub mod slots;
pub mod world;

pub use game::{Entry, Game};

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
    pub fn and(self, other: Precision) -> Precision {
        match self {
            Precision::Exact => other,
            a => a,
        }
    }
}

//! Income. The trait lets an exact gathering model replace the rate model without touching the rest.

use crate::rules;
use crate::world::{PlayerId, World};
use crate::{Approximation, Precision};

/// A model of how players gather.
pub(crate) trait Economy {
    /// Adds each player's income for one frame.
    fn step(&mut self, world: &mut World, frame: u32);

    /// How far the income can be trusted.
    fn precision(&self) -> Precision;
}

/// Minerals (or gas) a worker gathers per frame, on average. Calibrated on professional replays; replaced
/// once gathering is simulated (A1).
const GATHER_PER_FRAME: f64 = 0.042;
/// Frames before a new worker's first trip pays.
const FIRST_TRIP_FRAMES: u32 = 50;
/// Workers per mineral field that gather at full rate.
const FULL_RATE_PER_FIELD: u32 = 2;
/// Mineral fields per base.
const FIELDS_PER_BASE: u32 = 8;
/// Workers a refinery takes.
const GAS_WORKERS: u32 = 3;

/// A rate per worker, capped by bases and refineries: for maps whose resources are not known.
#[derive(Debug, Default)]
pub(crate) struct RateEconomy {
    /// What is not yet paid, per player.
    fractions: Vec<Fraction>,
}

/// Parts of a mineral and of a unit of gas.
#[derive(Debug, Clone, Copy, Default)]
struct Fraction {
    minerals: f64,
    gas: f64,
}

/// Adds to a fraction and takes the whole part out of it.
fn take_whole(fraction: &mut f64, gathered: f64) -> i32 {
    *fraction += gathered;
    let whole = fraction.floor();
    *fraction -= whole;
    #[expect(clippy::cast_possible_truncation, reason = "a frame's income: whole, and a few units at most")]
    let whole = whole as i32;
    whole
}

impl RateEconomy {
    fn pay(&mut self, world: &mut World, owner: PlayerId, frame: u32) {
        let (mut workers, mut bases, mut refineries) = (0, 0, 0);
        for (_, unit) in world.units_of(owner).filter(|(_, u)| u.is_complete()) {
            if rules::is_worker(unit.kind) {
                workers += u32::from(unit.born == 0 || unit.born + FIRST_TRIP_FRAMES <= frame);
            } else if rules::is_town_hall(unit.kind) {
                bases += 1;
            } else if rules::is_refinery(unit.kind) {
                refineries += 1;
            }
        }
        let gas_workers = (refineries * GAS_WORKERS).min(workers);
        let miners = workers - gas_workers;
        let full = bases * FIELDS_PER_BASE * FULL_RATE_PER_FIELD;
        let extra = miners.saturating_sub(full).min(bases * FIELDS_PER_BASE);
        let mining = f64::from(miners.min(full)) + f64::from(extra) * 0.5;
        let fraction = &mut self.fractions[owner.index()];
        world[owner].add_minerals(take_whole(&mut fraction.minerals, mining * GATHER_PER_FRAME));
        world[owner].add_gas(take_whole(&mut fraction.gas, f64::from(gas_workers) * GATHER_PER_FRAME));
    }
}

impl Economy for RateEconomy {
    fn step(&mut self, world: &mut World, frame: u32) {
        self.fractions.resize(world.players.len(), Fraction::default());
        if frame >= FIRST_TRIP_FRAMES {
            for owner in world.player_ids() {
                self.pay(world, owner, frame);
            }
        }
    }

    fn precision(&self) -> Precision {
        Precision::Approximate(Approximation::Income)
    }
}

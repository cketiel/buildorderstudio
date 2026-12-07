//! Income. The trait lets an exact gathering model replace the rate model without touching the rest.

use crate::world::{UnitState, World};
use crate::{Approximation, Precision};

/// Adds each player's income for one frame.
pub trait Economy {
    fn step(&mut self, world: &mut World, frame: u32);
    fn precision(&self) -> Precision;
    /// Where a worker is, if the model knows it.
    fn position(&self, _world: &World, _worker: crate::world::UnitId, _frame: u32) -> Option<(i32, i32)> {
        None
    }
}

/// Minerals (or gas) a worker gathers per frame, on average, and the frames before a new worker's first trip
/// pays. Calibrated on professional replays; replaced once gathering is simulated (A1).
const GATHER_PER_FRAME: f64 = 0.042;
const FIRST_TRIP_FRAMES: u32 = 50;
/// Workers per mineral field that gather at full rate, and fields per base.
const FULL_RATE_PER_FIELD: u32 = 2;
const FIELDS_PER_BASE: u32 = 8;
/// Workers a refinery takes.
const GAS_WORKERS: u32 = 3;

/// The current model's income: a rate per worker, capped by bases and refineries.
#[derive(Debug, Default)]
pub struct RateEconomy {
    /// Fractions of a mineral and gas not yet paid, per player.
    carry: Vec<(f64, f64)>,
}

impl Economy for RateEconomy {
    fn step(&mut self, world: &mut World, frame: u32) {
        self.carry.resize(world.players.len(), (0.0, 0.0));
        for owner in 0..world.players.len() {
            let (mut workers, mut bases, mut refineries) = (0u32, 0u32, 0u32);
            for (_, u) in world.units_of(owner) {
                if u.state != UnitState::Complete {
                    continue;
                }
                match u.kind {
                    7 | 41 | 64 if u.born + FIRST_TRIP_FRAMES <= frame || u.born == 0 => workers += 1,
                    106 | 131 | 132 | 133 | 154 => bases += 1,
                    110 | 149 | 157 => refineries += 1,
                    _ => {}
                }
            }
            if frame < FIRST_TRIP_FRAMES {
                continue;
            }
            let gas_workers = (refineries * GAS_WORKERS).min(workers);
            let miners = workers - gas_workers;
            let full = bases * FIELDS_PER_BASE * FULL_RATE_PER_FIELD;
            let extra = miners.saturating_sub(full).min(bases * FIELDS_PER_BASE);
            let mining = miners.min(full) as f64 + extra as f64 * 0.5;
            let c = &mut self.carry[owner];
            c.0 += mining * GATHER_PER_FRAME;
            c.1 += gas_workers as f64 * GATHER_PER_FRAME;
            let p = &mut world.players[owner];
            let (m, g) = (c.0.floor(), c.1.floor());
            p.minerals += m as i32;
            p.gas += g as i32;
            p.gathered.0 += m as i32;
            p.gathered.1 += g as i32;
            c.0 -= m;
            c.1 -= g;
        }
    }

    fn precision(&self) -> Precision {
        Precision::Approximate(Approximation::Income)
    }
}

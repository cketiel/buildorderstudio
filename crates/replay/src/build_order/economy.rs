//! An estimate of what each player can pay.

use crate::data;
use crate::header::Race;
use crate::ids::UnitType;

use super::{Item, Source};

/// Minerals (or gas) a worker gathers per frame, on average, and the frames
/// before a worker's first trip pays (it walks to the minerals and back).
/// Estimates calibrated on pro replays (the sixth Probe ordered at 0:14.8,
/// the seventh queued at 0:24.8 in Krasnov - `El_Probe` - 3.rep); to be
/// replaced by our own game engine simulator.
const GATHER_PER_FRAME: f64 = 0.042;
const FIRST_TRIP_FRAMES: u32 = 50;
/// Workers per mineral patch that mine at full rate, and patches per base.
const FULL_RATE_PER_PATCH: u32 = 2;
const PATCHES_PER_BASE: u32 = 8;
/// Workers a refinery takes.
const GAS_WORKERS: u32 = 3;
/// Less than this is a rounding error, not a lack of resources.
const ROUNDING: f64 = 1e-6;

/// Minerals and gas of a player, estimated from the workers mining.
///
/// Every worker gathers [`GATHER_PER_FRAME`] on average; past two workers a
/// patch (eight patches a base) the extra ones gather half as much, and
/// each finished refinery takes three workers to gas. Deaths, scouting and
/// distance mining are not known: an estimate, until our own game engine
/// simulator replaces it.
#[derive(Debug, Clone)]
pub(super) struct Economy {
    stock: Amounts,
    /// Frame the amounts are counted up to.
    at: u32,
    changes: Vec<Change>,
}

/// Minerals and gas an order costs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Cost {
    pub(super) minerals: u16,
    pub(super) gas: u16,
}

/// Minerals and gas, with fractions: what the estimate works with.
#[derive(Debug, Clone, Copy)]
struct Amounts {
    minerals: f64,
    gas: f64,
}

/// More or fewer of something that gathers, from a frame on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Change {
    frame: u32,
    kind: ChangeKind,
    count: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChangeKind {
    Worker,
    Base,
    Refinery,
}

impl Economy {
    /// The start of a game: four workers, a base and 50 minerals.
    pub(super) fn new() -> Self {
        let changes = vec![
            Change { frame: FIRST_TRIP_FRAMES, kind: ChangeKind::Worker, count: 4 },
            Change { frame: 0, kind: ChangeKind::Base, count: 1 },
        ];
        Economy { stock: Amounts { minerals: 50.0, gas: 0.0 }, at: 0, changes }
    }

    /// Minerals and gas gathered per frame at `frame`.
    fn rates(&self, frame: u32) -> Amounts {
        let count = |kind: ChangeKind| {
            let total: i32 = self.changes.iter().filter(|c| c.kind == kind && c.frame <= frame).map(|c| c.count).sum();
            u32::try_from(total).unwrap_or(0)
        };
        let (workers, bases, refineries) = (count(ChangeKind::Worker), count(ChangeKind::Base), count(ChangeKind::Refinery));
        let gas_workers = (refineries * GAS_WORKERS).min(workers);
        let miners = workers - gas_workers;
        let full = bases * PATCHES_PER_BASE * FULL_RATE_PER_PATCH;
        let extra = miners.saturating_sub(full).min(bases * PATCHES_PER_BASE);
        let mining = f64::from(miners.min(full)) + f64::from(extra) * 0.5;
        Amounts { minerals: mining * GATHER_PER_FRAME, gas: f64::from(gas_workers) * GATHER_PER_FRAME }
    }

    /// Minerals and gas at `frame` (later than or equal to `at`).
    fn amounts_at(&self, frame: u32) -> Amounts {
        let mut stops: Vec<u32> = self.changes.iter().map(|c| c.frame).filter(|&f| f > self.at && f < frame).collect();
        stops.sort_unstable();
        stops.push(frame);
        let (mut stock, mut from) = (self.stock, self.at);
        for to in stops {
            if to <= from {
                continue;
            }
            let rates = self.rates(from);
            stock.minerals += rates.minerals * f64::from(to - from);
            stock.gas += rates.gas * f64::from(to - from);
            from = to;
        }
        stock
    }

    /// Whether the player has enough at `frame`.
    pub(super) fn can_pay(&self, frame: u32, cost: Cost) -> bool {
        let have = self.amounts_at(frame.max(self.at));
        have.minerals + ROUNDING >= f64::from(cost.minerals) && have.gas + ROUNDING >= f64::from(cost.gas)
    }

    pub(super) fn pay(&mut self, frame: u32, cost: Cost) {
        let frame = frame.max(self.at);
        self.stock = self.amounts_at(frame);
        self.at = frame;
        self.stock.minerals -= f64::from(cost.minerals);
        self.stock.gas -= f64::from(cost.gas);
    }

    /// Gives back a share of a cost.
    pub(super) fn refund(&mut self, cost: Cost, share: f64) {
        self.stock.minerals += f64::from(cost.minerals) * share;
        self.stock.gas += f64::from(cost.gas) * share;
    }

    /// What an accepted order changes: a worker once trained, a Drone
    /// taken by its building, a base or a refinery once finished.
    pub(super) fn on_accepted(&mut self, item: Item, source: Source, start: u32, done: u32) {
        self.changes.extend(changes_of(item, source, start, done));
    }

    /// Undoes [`Self::on_accepted`].
    pub(super) fn on_reverted(&mut self, item: Item, source: Source, start: u32, done: u32) {
        for c in changes_of(item, source, start, done) {
            if let Some(k) = self.changes.iter().position(|x| *x == c) {
                self.changes.swap_remove(k);
            }
        }
    }
}

/// Economy changes an order brings.
fn changes_of(item: Item, source: Source, start: u32, done: u32) -> Vec<Change> {
    let mut out = Vec::new();
    match item {
        Item::Unit(UnitType::SCV | UnitType::DRONE | UnitType::PROBE) => {
            out.push(Change { frame: done + FIRST_TRIP_FRAMES, kind: ChangeKind::Worker, count: 1 });
        }
        Item::Building(id) => {
            if source == Source::Build && data::unit(id).is_some_and(|d| d.race == Race::Zerg) {
                out.push(Change { frame: start, kind: ChangeKind::Worker, count: -1 });
            }
            match id {
                UnitType::COMMAND_CENTER | UnitType::HATCHERY | UnitType::NEXUS if source == Source::Build => {
                    out.push(Change { frame: done, kind: ChangeKind::Base, count: 1 });
                }
                UnitType::REFINERY | UnitType::EXTRACTOR | UnitType::ASSIMILATOR => {
                    out.push(Change { frame: done, kind: ChangeKind::Refinery, count: 1 });
                }
                _ => {}
            }
        }
        _ => {}
    }
    out
}

/// Minerals and gas an order costs. A Zerg building's Drone is not counted
/// (it was paid as a unit).
pub(super) fn cost_of(item: Item, level: u8) -> Cost {
    let (minerals, gas) = match item {
        Item::Unit(id) | Item::Building(id) => data::unit(id).map_or((0, 0), |d| (d.minerals, d.gas)),
        Item::Tech(id) => data::tech(id).map_or((0, 0), |d| (d.cost, d.cost)),
        Item::Upgrade(id) => data::upgrade(id).map_or((0, 0), |d| (d.cost_at(level.max(1)), d.gas_at(level.max(1)))),
        Item::Scout => (0, 0),
    };
    Cost { minerals, gas }
}

//! What happens on each frame without a command.

use replay::build_order::Item;
use replay::data::{self, UnitData};
use replay::header::Race;
use replay::ids::UnitType;
use replay::position::Position;

use crate::slots::Place;
use crate::world::{PlayerId, UnitId, UnitState};
use crate::{ORDER_CYCLE, rules};

use super::orders::cost_of;
use super::{DRONE_SUPPLY_X2, Game, MAX_LARVAE, Production, REMOVAL_DELAY, Site};

/// Larva timer after a spawn (LRV-GEN-001).
const LARVA_TIMER: u8 = 37;
/// Distance on each axis from the centre of a refinery to the geyser it stands on, at most, in pixels.
const GEYSER_REACH: u32 = 64;

impl Game {
    /// Workers that reach their site start the building, if it can be paid.
    pub(super) fn arrive_at_sites(&mut self) {
        let arrived: Vec<Site> = self.sites.extract_if(.., |s| s.arrival <= self.frame).collect();
        for site in arrived {
            let owner = self.entry(site.entry).owner;
            let Item::Building(kind) = self.entry(site.entry).item else { continue };
            let Some(data) = data::unit(kind) else { continue };
            if let Err(status) = self.pay(owner, cost_of(data)) {
                self.entry(site.entry).status = status;
                if let Some(worker) = site.worker {
                    self.world[worker].busy_until = self.frame;
                }
                continue;
            }
            self.start_construction(&site, owner, data);
        }
    }

    fn start_construction(&mut self, site: &Site, owner: PlayerId, data: &UnitData) {
        let kind = data.id;
        // Completion after build_time: Terran +2, Protoss +71, add-ons +0 (reference traces); Zerg unmeasured.
        let extra = match self.world[owner].race {
            _ if rules::is_addon(kind) => 0,
            Race::Terran => 2,
            Race::Protoss => 71,
            Race::Zerg | Race::Other(_) => 0,
        };
        let done = self.frame + u32::from(data.time) + extra;
        let position = rules::building_center(kind, site.tile);
        let geyser = if rules::is_refinery(kind) { self.geyser_at(position) } else { None };
        let drone = site
            .worker
            .filter(|&w| self.is_race(owner, Race::Zerg) && self.world[w].kind == UnitType::DRONE && self.world[w].is_complete());
        let state = UnitState::Building { done };
        let building = if let Some(drone) = drone {
            // The Drone is used up and frees its supply (CON-RCE-004).
            self.world.free_supply(owner, DRONE_SUPPLY_X2);
            if let Some(place) = geyser {
                // The Extractor is the geyser, morphed (MDL-WLD-021b).
                self.world.remove(drone, self.frame, REMOVAL_DELAY);
                self.world.add_unit_at(place, kind, owner, state, self.frame)
            } else {
                // The Drone becomes the building.
                self.world[drone].kind = kind;
                self.world[drone].state = state;
                drone
            }
        } else {
            // An SCV stays until the building is finished (CON-RCE-002); a Probe leaves at once.
            if let Some(worker) = site.worker {
                self.world[worker].busy_until = if self.is_race(owner, Race::Terran) { done } else { self.frame };
            }
            match geyser {
                Some(place) => self.world.add_unit_at(place, kind, owner, state, self.frame),
                None => self.world.add_unit(kind, owner, state, self.frame),
            }
        };
        self.world[building].position = Some(position);
        self.made_by.insert(building, site.entry);
        self.start(site.entry, done);
    }

    /// Place in the unit table of the geyser a refinery stands on.
    fn geyser_at(&self, refinery: Position) -> Option<Place> {
        let is_under = |geyser: Position| geyser.x.abs_diff(refinery.x) <= GEYSER_REACH && geyser.y.abs_diff(refinery.y) <= GEYSER_REACH;
        self.geysers.iter().find(|g| is_under(g.position)).map(|g| g.place)
    }

    /// Queues start their head order when supply allows, and finish it at start + `build_time` + 1; the next
    /// order starts on the frame after (PRD-QUE-003; reference traces).
    pub(super) fn produce(&mut self) {
        let frame = self.frame;
        for (building, queue) in &mut self.queues {
            let owner = self.world[*building].owner;
            if let Some(production) = queue.current {
                if production.done <= frame {
                    queue.current = None;
                    queue.orders.pop_front();
                    self.world[production.unit].state = UnitState::Complete;
                    self.made_by.remove(&production.unit);
                }
                continue;
            }
            let Some(&order) = queue.orders.front() else { continue };
            let entry = &mut self.entries[order.0];
            let Item::Unit(kind) = entry.item else { continue };
            let Some(data) = data::unit(kind).filter(|d| self.world.has_supply(owner, d.supply_x2)) else { continue };
            self.world[owner].supply_used_x2 += data.supply_x2;
            let done = frame + u32::from(data.time) + 1;
            let unit = self.world.add_unit(kind, owner, UnitState::Building { done }, frame);
            self.made_by.insert(unit, order);
            queue.current = Some(Production { unit, done });
            entry.start = Some(frame);
            entry.done = Some(done);
        }
    }

    pub(super) fn finish_research(&mut self) {
        self.research.retain(|_, r| r.done > self.frame);
    }

    /// Eggs hatch and buildings finish.
    pub(super) fn complete(&mut self) {
        for id in self.world.unit_ids() {
            let owner = self.world[id].owner;
            match self.world[id].state {
                UnitState::Egg { into, count, done } if done <= self.frame => {
                    self.world[id].kind = into;
                    self.world[id].state = UnitState::Complete;
                    for _ in 1..count {
                        self.world.add_unit(into, owner, UnitState::Complete, self.frame);
                    }
                    self.made_by.remove(&id);
                }
                UnitState::Building { done } if done <= self.frame && !self.is_in_production(id) => {
                    self.world[id].state = UnitState::Complete;
                    self.made_by.remove(&id);
                    if rules::is_producer(self.world[id].kind) {
                        self.number_producer(id);
                    }
                }
                _ => {}
            }
        }
    }

    /// Whether a unit is being trained, and not built.
    pub(super) fn is_in_production(&self, unit: UnitId) -> bool {
        self.queues.values().any(|q| q.current.is_some_and(|p| p.unit == unit))
    }

    /// Each hatchery checks its larvae once per order cycle: with fewer than 3, its timer counts down, and at 0
    /// a larva is born and the timer restarts at 37 (LRV-GEN-001).
    pub(super) fn spawn_larvae(&mut self) {
        for hatchery in self.world.unit_ids() {
            let unit = &self.world[hatchery];
            // A Lair or a Hive keeps its larvae while it morphs.
            let has_larvae = unit.is_complete() || (unit.is_alive() && unit.kind != UnitType::HATCHERY);
            if !rules::is_hatchery(unit.kind) || !has_larvae {
                continue;
            }
            // Which frame of the cycle each one checks on is not the game's yet.
            if !(self.frame as usize + hatchery.index()).is_multiple_of(ORDER_CYCLE as usize) {
                continue;
            }
            let is_its_larva = |(_, u): &(UnitId, &crate::world::Unit)| u.kind == UnitType::LARVA && u.parent == Some(hatchery);
            if self.world.units_of(unit.owner).filter(is_its_larva).count() >= MAX_LARVAE {
                continue;
            }
            let timer = self.larva_timers.entry(hatchery).or_insert(LARVA_TIMER);
            if *timer > 0 {
                *timer -= 1;
                continue;
            }
            *timer = LARVA_TIMER;
            self.world.add_larva(hatchery, self.frame);
        }
    }
}

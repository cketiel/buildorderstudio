//! The model of one player's production: which orders the game would have taken, and when they start.

use std::collections::HashMap;

use crate::commands::Action;
use crate::data::{self, Kind};
use crate::header::{Player, Race};
use crate::ids::{UnitType, UpgradeType};
use crate::position::TilePosition;

use super::economy::{Cost, Economy, cost_of};
use super::rally::{Maker, Rallies};
use super::{Event, Flight, FlightAction, Item, LARVA_FRAMES, MAX_LARVA, PlayerBuild, START_SUPPLY_X2, Source, Status};

/// Window within which a building placement counts as repeated (about 10 s).
const BUILD_REPEAT_FRAMES: u32 = 240;
/// Extra time to cancel a building: the worker has to reach the site first.
const BUILD_TRAVEL_FRAMES: u32 = 600;
/// Supply cap (200), in half units.
const MAX_SUPPLY_X2: u16 = 400;
/// Orders a building's production queue holds: the one in production and
/// four waiting.
const QUEUE_SLOTS: usize = 5;
/// Share of a building's cost given back when it is cancelled.
const BUILDING_REFUND: f64 = 0.75;

/// A unit producer and the frame its queue becomes free.
#[derive(Debug, Clone)]
struct Producer {
    building: UnitType,
    /// Frame the building finishes.
    ready_at: u32,
    /// Frame its queue becomes free.
    free_at: u32,
    /// Completion frames of the orders in its queue.
    queue: Vec<u32>,
}

impl Producer {
    fn new(building: UnitType, ready_at: u32) -> Self {
        Producer { building, ready_at, free_at: ready_at, queue: Vec::new() }
    }
}

/// A Zerg hatchery and its larvae.
#[derive(Debug, Clone, Copy)]
struct Hatchery {
    ready_at: u32,
    larva: u32,
    /// Frame the next larva starts counting from.
    since: u32,
}

/// A place in the queue of a producer.
struct QueuePlace {
    producer: usize,
    /// Frame production starts.
    begin: u32,
    /// Frame it ends.
    done: u32,
}

/// A tech or upgrade in progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Research {
    item: Item,
    done_frame: u32,
}

/// Supply that a provider under construction will add.
#[derive(Debug, Clone, Copy)]
struct PendingSupply {
    done_frame: u32,
    supply_x2: u16,
    /// Event that ordered the provider.
    event: usize,
}

/// Model of one player's production while the commands are replayed.
#[derive(Debug)]
pub(super) struct State {
    player: Player,
    events: Vec<Event>,
    /// Placement position of each event, parallel to `events`.
    positions: Vec<Option<TilePosition>>,
    /// Producer index used by each train event, parallel to `events`.
    producer_of: Vec<Option<usize>>,
    producers: Vec<Producer>,
    hatcheries: Vec<Hatchery>,
    used_x2: u16,
    /// Supply from finished providers, in half units.
    cap_x2: u16,
    /// Providers under construction.
    pending_supply: Vec<PendingSupply>,
    /// Research in progress.
    researching: Vec<Research>,
    left_frame: Option<u32>,
    /// Buildings lifted off and landed.
    flights: Vec<Flight>,
    economy: Economy,
    /// What each event paid, parallel to `events`.
    paid: Vec<Cost>,
    /// Who makes each unit, parallel to `events`.
    makers: Vec<Option<Maker>>,
    /// Level ordered last of each upgrade.
    levels: HashMap<UpgradeType, u8>,
}

impl State {
    pub(super) fn new(player: Player) -> Self {
        let race = player.race;
        let mut st = State {
            player,
            events: Vec::new(),
            positions: Vec::new(),
            producer_of: Vec::new(),
            producers: Vec::new(),
            hatcheries: Vec::new(),
            used_x2: START_SUPPLY_X2,
            cap_x2: data::start_supply_cap_x2(race),
            pending_supply: Vec::new(),
            researching: Vec::new(),
            left_frame: None,
            flights: Vec::new(),
            economy: Economy::new(),
            paid: Vec::new(),
            makers: Vec::new(),
            levels: HashMap::new(),
        };
        // Starting main building.
        match race {
            Race::Terran => st.producers.push(Producer::new(UnitType::COMMAND_CENTER, 0)),
            Race::Protoss => st.producers.push(Producer::new(UnitType::NEXUS, 0)),
            Race::Zerg => st.hatcheries.push(Hatchery { ready_at: 0, larva: MAX_LARVA, since: 0 }),
            Race::Other(_) => {}
        }
        st
    }

    /// The build order the commands left.
    pub(super) fn finish(mut self, rallies: &Rallies) -> PlayerBuild {
        for (event, maker) in self.events.iter_mut().zip(&self.makers) {
            event.rally = maker.and_then(|maker| rallies.at(maker, event.done_frame));
        }
        // Steps in the order production started (a stable sort keeps the
        // order of the clicks for the same moment).
        self.events.sort_by_key(|e| e.frame);
        PlayerBuild {
            player: self.player,
            events: self.events,
            flights: self.flights,
            left_frame: self.left_frame,
            shared: 0,
            reference: false,
        }
    }

    /// Says who makes the unit of the command just applied, if it gave an event.
    pub(super) fn made_by(&mut self, maker: Option<Maker>) {
        self.makers.resize(self.events.len(), maker);
    }

    /// Supply available at `frame`, adding the providers that have finished.
    fn supply_cap_x2(&mut self, frame: u32) -> u16 {
        let mut i = 0;
        while i < self.pending_supply.len() {
            if self.pending_supply[i].done_frame <= frame {
                self.cap_x2 += self.pending_supply.swap_remove(i).supply_x2;
            } else {
                i += 1;
            }
        }
        self.cap_x2.min(MAX_SUPPLY_X2)
    }

    /// Supply available at `frame` (a later moment), without moving the
    /// providers that finish by then.
    fn cap_at(&self, frame: u32) -> u16 {
        let pending: u16 = self.pending_supply.iter().filter(|p| p.done_frame <= frame).map(|p| p.supply_x2).sum();
        (self.cap_x2 + pending).min(MAX_SUPPLY_X2)
    }

    /// Applies one decoded command to the player's state.
    ///
    /// `walk` is the time a worker takes to the site of a building.
    pub(super) fn apply(&mut self, frame: u32, action: Action, check_requirements: bool, walk: u32) {
        let (item, source, pos) = match action {
            Action::Build { unit, tile } => (Item::Building(unit), Source::Build, Some(tile)),
            Action::Train(unit) => (Item::Unit(unit), Source::Train, None),
            Action::UnitMorph(unit) => (Item::Unit(unit), Source::UnitMorph, None),
            Action::BuildingMorph(unit) => (Item::Building(unit), Source::BuildingMorph, None),
            Action::MergeArchon => (Item::Unit(UnitType::ARCHON), Source::Merge, None),
            Action::MergeDarkArchon => (Item::Unit(UnitType::DARK_ARCHON), Source::Merge, None),
            Action::Tech(id) => (Item::Tech(id), Source::Research, None),
            Action::Upgrade(id) => (Item::Upgrade(id), Source::Research, None),
            Action::CancelTrain => return self.cancel(frame, |e| e.source == Source::Train, 0),
            Action::CancelMorph => {
                return self.cancel(frame, |e| matches!(e.source, Source::UnitMorph | Source::BuildingMorph), 0);
            }
            Action::CancelBuild => {
                return self.cancel(frame, |e| e.source == Source::Build && !is_addon(e.item), BUILD_TRAVEL_FRAMES);
            }
            Action::CancelAddon => return self.cancel(frame, |e| is_addon(e.item), BUILD_TRAVEL_FRAMES),
            Action::CancelTech => return self.cancel(frame, |e| matches!(e.item, Item::Tech(_)), 0),
            Action::CancelUpgrade => return self.cancel(frame, |e| matches!(e.item, Item::Upgrade(_)), 0),
            Action::LeaveGame(_) => {
                self.left_frame.get_or_insert(frame);
                return;
            }
            Action::Land { unit, tile } => {
                self.flights.push(Flight { frame, action: FlightAction::Land { building: unit, tile } });
                return;
            }
            Action::LiftOff { at } => {
                self.flights.push(Flight { frame, action: FlightAction::LiftOff { at } });
                return;
            }
        };

        // Only known items of the kind the command expects.
        let (time, race, unit_data) = match item {
            Item::Unit(id) | Item::Building(id) => {
                let Some(d) = data::unit(id) else { return };
                let want = if matches!(item, Item::Unit(_)) { Kind::Unit } else { Kind::Building };
                if d.kind != want {
                    return;
                }
                // The production time and what follows it: a unit leaving, a warp-in (PRD-CST-006/007).
                (data::total_time(id), d.race, Some(d))
            }
            Item::Scout => return,
            Item::Tech(id) => match data::tech(id) {
                Some(d) => (u32::from(d.time), d.race, None),
                None => return,
            },
            Item::Upgrade(id) => match data::upgrade(id) {
                Some(d) => (u32::from(d.time), d.race, None),
                None => return,
            },
        };

        // Upgrade level: only 3-level upgrades get a number; levels 2 and 3
        // cost more and take longer.
        let mut level = 0;
        let mut time = time;
        if let Item::Upgrade(id) = item
            && let Some(d) = data::upgrade(id).filter(|d| d.max_level() > 1)
        {
            level = (self.levels.get(&id).copied().unwrap_or(0) + 1).min(3);
            time = u32::from(d.time_at(level));
        }
        let cost = cost_of(item, level);
        // A building starts when the worker reaches the site (add-ons and
        // morphs are made by the building itself).
        let start = if source == Source::Build && !is_addon(item) { frame + walk } else { frame };
        let mut ev = Event {
            order_frame: frame,
            done_frame: start + time,
            level,
            supply_x2: self.used_x2,
            supply_cap_x2: self.supply_cap_x2(frame),
            tile: pos,
            ..Event::new(start, item, source)
        };
        let mut producer = None;
        let mut paid = Cost::default();

        let own_race = matches!(self.player.race, Race::Other(_)) || race == self.player.race;
        if own_race && check_requirements && !self.requirement_met(item, level, frame) {
            self.prove_requirements(item, level, frame);
            self.prove_tech(item, level, frame);
        }
        if !own_race || (check_requirements && !self.requirement_met(item, level, frame)) {
            ev.status = Status::Impossible;
        } else {
            let d = unit_data;
            let needs_x2 = d.map_or(0, |d| supply_delta_x2(d.id, source));
            // A queued unit needs supply only when its turn comes; the first
            // of the queue needs it now.
            let queued = source == Source::Train && self.queue_busy(frame, item);
            if needs_x2 > 0 && !queued && self.used_x2 + needs_x2 > ev.supply_cap_x2 {
                ev.status = Status::SupplyBlocked;
            } else if !self.economy.can_pay(start, cost) {
                ev.status = Status::NoResources;
            } else {
                match source {
                    Source::Train => match self.take_producer(frame, item, time) {
                        Some(QueuePlace { producer: i, begin, done }) => {
                            // Its turn comes at `begin`; without supply then,
                            // the building waits for the next provider.
                            let fits = |cap: u16| self.used_x2 + needs_x2 <= cap;
                            let start = if needs_x2 == 0 || fits(self.cap_at(begin)) {
                                Some(begin)
                            } else {
                                let mut later: Vec<u32> = self.pending_supply.iter().map(|p| p.done_frame).filter(|&f| f > begin).collect();
                                later.sort_unstable();
                                later.into_iter().find(|&f| fits(self.cap_at(f)))
                            };
                            if let Some(start) = start {
                                let done = done + (start - begin);
                                let p = &mut self.producers[i];
                                p.free_at = done + data::NEXT_IN_QUEUE_FRAMES;
                                if let Some(last) = p.queue.last_mut() {
                                    *last = done;
                                }
                                producer = Some(i);
                                ev.slot = u16::try_from(i + 1).unwrap_or(u16::MAX);
                                ev.frame = start;
                                ev.done_frame = done;
                                ev.supply_cap_x2 = self.cap_at(start);
                            } else {
                                let p = &mut self.producers[i];
                                p.free_at = begin;
                                p.queue.pop();
                                ev.status = Status::SupplyBlocked;
                            }
                        }
                        None => ev.status = Status::Rejected,
                    },
                    Source::UnitMorph if from_larva(item) => {
                        if !self.take_larva(frame) {
                            ev.status = Status::Rejected;
                        }
                    }
                    Source::Build => {
                        self.mark_repeated_placement(frame, item, pos);
                        self.mark_lost(frame, item, pos);
                    }
                    Source::Research => {
                        self.researching.retain(|r| frame < r.done_frame);
                        // The same research twice, or every building that
                        // researches it already busy: the click did nothing.
                        let race = self.player.race;
                        let busy = crate::tech::producer(race, item, level).is_some_and(|p| {
                            let free = self.finished(p, frame);
                            let taken = self
                                .researching
                                .iter()
                                .filter(|r| crate::tech::producer(race, r.item, 1).is_some_and(|q| crate::tech::counts_as(q, p) || q == p))
                                .count();
                            taken >= free
                        });
                        if busy || self.researching.iter().any(|r| r.item == item) {
                            ev.status = Status::Rejected;
                        }
                    }
                    _ => {}
                }
            }
            if ev.status == Status::Ok {
                self.economy.pay(start, cost);
                paid = cost;
                if let Item::Upgrade(id) = item {
                    self.levels.insert(id, level);
                }
                self.economy.on_accepted(item, source, ev.frame, ev.done_frame);
                self.used_x2 = (self.used_x2 + needs_x2).saturating_sub(self.supply_freed_x2(item, source));
                self.add_producer(item, ev.done_frame);
                if let Some(d) = d.filter(|d| d.provides_x2 > 0) {
                    self.pending_supply.push(PendingSupply {
                        done_frame: ev.done_frame,
                        supply_x2: d.provides_x2,
                        event: self.events.len(),
                    });
                }
                if matches!(item, Item::Tech(_) | Item::Upgrade(_)) {
                    self.researching.push(Research { item, done_frame: ev.done_frame });
                }
            }
        }

        self.events.push(ev);
        self.positions.push(pos);
        self.producer_of.push(producer);
        self.paid.push(paid);
    }

    /// Tells whether every producer of the unit is busy at `frame`: the
    /// order would wait in a queue.
    fn queue_busy(&self, frame: u32, item: Item) -> bool {
        let Item::Unit(id) = item else { return false };
        let Some(building) = producer_of(id) else { return false };
        self.producers.iter().filter(|p| p.building == building && p.ready_at <= frame).all(|p| p.free_at > frame)
    }

    /// Supply freed when a Zerg drone turns into the building.
    fn supply_freed_x2(&self, item: Item, source: Source) -> u16 {
        match (item, source) {
            (Item::Building(_), Source::Build) if self.player.race == Race::Zerg => 2,
            _ => 0,
        }
    }

    /// A command that needs something finished proves that it was made: the
    /// game would not have offered it otherwise. The latest attempt at what
    /// it needs that could be finished by then, turned down only by the
    /// estimate of the economy or supply, or taken as cancelled (a cancel
    /// meant for something else), went through after all.
    fn prove_requirements(&mut self, item: Item, level: u8, frame: u32) {
        let r = crate::tech::rule(item, level);
        for &need in r.requires {
            if self.finished(need, frame) > 0 {
                continue;
            }
            // The latest attempt that could be finished by then, counting
            // from the click (the walk to the site may have been shorter).
            let k = (0..self.events.len()).rev().find(|&k| {
                let e = &self.events[k];
                matches!(e.status, Status::Ok | Status::NoResources | Status::SupplyBlocked | Status::Cancelled)
                    && e.done_frame - e.frame + e.order_frame <= frame
                    && matches!(e.item, Item::Building(id) | Item::Unit(id) if crate::tech::counts_as(id, need))
            });
            let Some(k) = k else { continue };
            {
                let e = &mut self.events[k];
                if e.done_frame > frame {
                    let shift = e.done_frame - frame;
                    e.frame -= shift;
                    e.done_frame -= shift;
                }
                if e.status == Status::Ok {
                    continue;
                }
            }
            // What the cancel took back is given again.
            self.events[k].status = Status::Ok;
            self.events[k].end_frame = None;
            let (it, done) = (self.events[k].item, self.events[k].done_frame);
            self.add_producer(it, done);
            if let Item::Building(id) | Item::Unit(id) = it
                && let Some(d) = data::unit(id).filter(|d| d.provides_x2 > 0)
            {
                self.pending_supply.push(PendingSupply { done_frame: done, supply_x2: d.provides_x2, event: k });
            }
        }
    }

    /// [`Self::prove_requirements`] for a tech: a Lurker proves Lurker Aspect.
    fn prove_tech(&mut self, item: Item, level: u8, frame: u32) {
        let Some(t) = crate::tech::rule(item, level).tech else { return };
        let done = |e: &Event| e.item == Item::Tech(t) && e.done_frame <= frame;
        if self.events.iter().any(|e| e.status == Status::Ok && done(e)) {
            return;
        }
        let k = (0..self.events.len()).rev().find(|&k| {
            matches!(self.events[k].status, Status::NoResources | Status::Cancelled | Status::Rejected) && done(&self.events[k])
        });
        if let Some(k) = k {
            self.events[k].status = Status::Ok;
            self.events[k].end_frame = None;
        }
    }

    /// How many of a building (or what it became) are finished at `frame`,
    /// the town hall the player starts with included.
    fn finished(&self, kind: UnitType, frame: u32) -> usize {
        let start = usize::from(crate::tech::start_buildings(self.player.race).contains(&kind));
        start
            + self
                .events
                .iter()
                .filter(|e| matches!(e.status, Status::Ok | Status::Lost) && e.done_frame <= frame)
                .filter(|e| e.status == Status::Ok || e.end_frame.is_none_or(|end| frame < end))
                .filter(|e| matches!(e.item, Item::Building(id) | Item::Unit(id) if crate::tech::counts_as(id, kind)))
                .count()
    }

    /// Tells whether what the item needs is finished at `frame` (the game
    /// refuses the command otherwise): its buildings, its tech, the
    /// previous level of an upgrade.
    fn requirement_met(&self, item: Item, level: u8, frame: u32) -> bool {
        let r = crate::tech::rule(item, level);
        let done = |it: Item, lv: u8| {
            self.events.iter().any(|e| e.status == Status::Ok && e.item == it && (lv == 0 || e.level == lv) && e.done_frame <= frame)
        };
        r.requires.iter().all(|&need| self.finished(need, frame) > 0)
            && r.tech.is_none_or(|t| done(Item::Tech(t), 0))
            && match item {
                Item::Upgrade(id) if level > 1 => done(Item::Upgrade(id), level - 1),
                _ => true,
            }
    }

    /// Puts the unit in the queue of the producer that frees up first, if
    /// one has room.
    fn take_producer(&mut self, frame: u32, item: Item, time: u32) -> Option<QueuePlace> {
        let Item::Unit(id) = item else { return None };
        let building = producer_of(id)?;
        let (i, p) = self
            .producers
            .iter_mut()
            .enumerate()
            .filter(|(_, p)| p.building == building && p.ready_at <= frame)
            .filter(|(_, p)| p.queue.iter().filter(|&&d| d > frame).count() < QUEUE_SLOTS)
            .min_by_key(|(_, p)| p.free_at)?;
        let begin = p.free_at.max(frame);
        let done = begin + time;
        // The next order starts the frame after this one completes.
        p.free_at = done + data::NEXT_IN_QUEUE_FRAMES;
        p.queue.retain(|&d| d > frame);
        p.queue.push(done);
        Some(QueuePlace { producer: i, begin, done })
    }

    /// Takes a larva from the hatchery that has the most, if any.
    fn take_larva(&mut self, frame: u32) -> bool {
        let mut best: Option<&mut Hatchery> = None;
        for h in self.hatcheries.iter_mut().filter(|h| h.ready_at <= frame) {
            if h.larva < MAX_LARVA {
                let born = (frame - h.since.max(h.ready_at)) / LARVA_FRAMES;
                h.larva = (h.larva + born).min(MAX_LARVA);
                h.since = if h.larva == MAX_LARVA { frame } else { h.since.max(h.ready_at) + born * LARVA_FRAMES };
            }
            if h.larva > 0 && best.as_ref().is_none_or(|b| h.larva > b.larva) {
                best = Some(h);
            }
        }
        match best {
            Some(h) => {
                if h.larva == MAX_LARVA {
                    h.since = frame;
                }
                h.larva -= 1;
                true
            }
            None => false,
        }
    }

    /// Registers new producers and hatcheries, available once finished.
    fn add_producer(&mut self, item: Item, done: u32) {
        let Item::Building(id) = item else { return };
        match id {
            UnitType::HATCHERY => self.hatcheries.push(Hatchery { ready_at: done, larva: 1, since: done }),
            UnitType::COMMAND_CENTER
            | UnitType::BARRACKS
            | UnitType::FACTORY
            | UnitType::STARPORT
            | UnitType::NEXUS
            | UnitType::ROBOTICS_FACILITY
            | UnitType::GATEWAY
            | UnitType::STARGATE => {
                self.producers.push(Producer::new(id, done));
            }
            _ => {}
        }
    }

    /// Placement retried on the same spot: only the latest one is kept.
    fn mark_repeated_placement(&mut self, frame: u32, item: Item, tile: Option<TilePosition>) {
        let Some(tile) = tile else { return };
        for i in (0..self.events.len()).rev() {
            let e = &self.events[i];
            if frame.saturating_sub(e.order_frame) > BUILD_REPEAT_FRAMES {
                break;
            }
            if e.status == Status::Ok
                && e.item == item
                && e.source == Source::Build
                && self.positions[i].is_some_and(|other| other.touches(tile))
            {
                self.revert(i);
                self.events[i].status = Status::Rejected;
            }
        }
    }

    /// A building placed again on the spot of an older one of the same kind:
    /// the older one was gone by then.
    fn mark_lost(&mut self, frame: u32, item: Item, tile: Option<TilePosition>) {
        let Some(tile) = tile else { return };
        for i in 0..self.events.len() {
            let e = &self.events[i];
            if e.status == Status::Ok
                && e.item == item
                && e.source == Source::Build
                && frame.saturating_sub(e.order_frame) > BUILD_REPEAT_FRAMES
                && self.positions[i].is_some_and(|other| other.touches(tile))
            {
                self.events[i].status = Status::Lost;
                self.events[i].end_frame = Some(frame);
            }
        }
    }

    /// Cancels the latest accepted order that matches `pred` and is still in progress.
    fn cancel(&mut self, frame: u32, pred: impl Fn(&Event) -> bool, margin: u32) {
        if let Some(i) = (0..self.events.len()).rev().find(|&i| {
            let e = &self.events[i];
            e.status == Status::Ok && pred(e) && frame <= e.done_frame + margin
        }) {
            self.revert(i);
            self.events[i].status = Status::Cancelled;
            self.events[i].end_frame = Some(frame);
        }
    }

    /// Undoes the effects of an accepted event (supply, queue, producer).
    fn revert(&mut self, i: usize) {
        let e = self.events[i].clone();
        // Money back: all of it for a unit or research, part of it for a
        // building already started.
        let paid = std::mem::take(&mut self.paid[i]);
        let share = if matches!(e.item, Item::Building(_)) && e.source != Source::BuildingMorph { BUILDING_REFUND } else { 1.0 };
        self.economy.refund(paid, share);
        self.economy.on_reverted(e.item, e.source, e.frame, e.done_frame);
        if let Item::Unit(id) | Item::Building(id) = e.item {
            self.used_x2 = (self.used_x2 + self.supply_freed_x2(e.item, e.source)).saturating_sub(supply_delta_x2(id, e.source));
        }
        if let Some(p) = self.producer_of[i] {
            let production = match e.item {
                Item::Unit(id) => data::unit(id).map_or(0, |d| u32::from(d.time)),
                _ => 0,
            };
            let time = e.done_frame.saturating_sub(e.frame).min(production);
            let p = &mut self.producers[p];
            p.free_at = p.free_at.saturating_sub(time);
            if let Some(k) = p.queue.iter().position(|&d| d == e.done_frame) {
                p.queue.remove(k);
            }
        }
        // Supply provider: if it already finished, take it off the available supply.
        if let Some(k) = self.pending_supply.iter().position(|p| p.event == i) {
            self.pending_supply.swap_remove(k);
        } else if let Item::Unit(id) | Item::Building(id) = e.item
            && let Some(d) = data::unit(id).filter(|d| d.provides_x2 > 0)
        {
            self.cap_x2 = self.cap_x2.saturating_sub(d.provides_x2);
        }
        if let Some(k) = self.researching.iter().position(|r| *r == Research { item: e.item, done_frame: e.done_frame }) {
            self.researching.swap_remove(k);
        }
        if let Item::Building(id) = e.item {
            // The producer this building would have added will never exist.
            if let Some(k) = self.producers.iter().rposition(|p| p.building == id && p.ready_at == e.done_frame) {
                self.producers[k].ready_at = u32::MAX;
            }
            if id == UnitType::HATCHERY
                && let Some(k) = self.hatcheries.iter().rposition(|h| h.ready_at == e.done_frame)
            {
                self.hatcheries[k].ready_at = u32::MAX;
            }
        }
    }
}

/// Supply the order takes, in half units.
fn supply_delta_x2(id: UnitType, source: Source) -> u16 {
    let Some(d) = data::unit(id) else { return 0 };
    match source {
        Source::Train => d.supply_x2,
        Source::UnitMorph => match id {
            // What it morphs from already took supply: one for a Hydralisk, two for a Mutalisk.
            UnitType::LURKER => d.supply_x2 - 2,
            UnitType::GUARDIAN | UnitType::DEVOURER => 0,
            _ => d.supply_x2,
        },
        _ => 0,
    }
}

/// Tells whether the item is a Terran add-on.
fn is_addon(item: Item) -> bool {
    matches!(item, Item::Building(id) if data::ADDONS.contains(&id))
}

/// Zerg units that morph from a larva.
fn from_larva(item: Item) -> bool {
    matches!(item, Item::Unit(id) if !matches!(id, UnitType::GUARDIAN | UnitType::DEVOURER | UnitType::LURKER))
}

/// Building that trains each Terran or Protoss unit.
fn producer_of(unit: UnitType) -> Option<UnitType> {
    Some(match unit {
        UnitType::SCV => UnitType::COMMAND_CENTER,
        UnitType::MARINE | UnitType::GHOST | UnitType::FIREBAT | UnitType::MEDIC => UnitType::BARRACKS,
        UnitType::VULTURE | UnitType::GOLIATH | UnitType::SIEGE_TANK => UnitType::FACTORY,
        UnitType::WRAITH | UnitType::SCIENCE_VESSEL | UnitType::DROPSHIP | UnitType::BATTLECRUISER | UnitType::VALKYRIE => {
            UnitType::STARPORT
        }
        UnitType::PROBE => UnitType::NEXUS,
        UnitType::DARK_TEMPLAR | UnitType::ZEALOT | UnitType::DRAGOON | UnitType::HIGH_TEMPLAR => UnitType::GATEWAY,
        UnitType::SHUTTLE | UnitType::REAVER | UnitType::OBSERVER => UnitType::ROBOTICS_FACILITY,
        UnitType::CORSAIR | UnitType::SCOUT | UnitType::ARBITER | UnitType::CARRIER => UnitType::STARGATE,
        _ => return None,
    })
}

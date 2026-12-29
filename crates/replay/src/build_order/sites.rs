//! Where every building of a player was, and when.
//!
//! A command names the tile of a building placed by a worker and of an add-on. A building that morphs stays
//! where it was, and the command does not say which one it was: the one that had waited longest is taken,
//! and the site is marked as deduced. A Terran building that lifts off is known by its position, so its old
//! site ends there and a new one starts where it lands.
//!
//! The same serves a build order written by hand whose buildings were given a tile: an add-on then goes next
//! to its building.

use crate::data;
use crate::header::Race;
use crate::ids::UnitType;
use crate::position::{Position, TilePosition};
use crate::tech::{rule, start_buildings};

use super::{Event, FlightAction, Item, PlayerBuild, Source, Status};

/// A building on the map during a part of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Site {
    /// The event that ordered it, by its place in [`PlayerBuild::events`]; `None` for the starting town hall.
    pub event: Option<usize>,
    /// What it is.
    pub building: UnitType,
    /// Its top left tile.
    pub tile: TilePosition,
    /// Frame it is there from: construction started, or it was sent to land there.
    pub from: u32,
    /// Frame it is finished.
    pub done: u32,
    /// Frame it is there until, if it left or was gone.
    pub until: Option<u32>,
    /// Which building morphed is a guess, so the tile may be another's of the same kind.
    pub deduced: bool,
    /// It flew here.
    pub landed: bool,
}

impl Site {
    /// Whether the building is there at a frame.
    pub fn is_there(&self, frame: u32) -> bool {
        self.from <= frame && self.until.is_none_or(|until| frame < until)
    }

    /// The middle of the building.
    pub fn center(&self) -> Position {
        center(self.building, self.tile)
    }
}

/// The middle of a building whose top left tile is this one.
pub fn center(building: UnitType, tile: TilePosition) -> Position {
    let (width, height) = data::stats(building).map_or((0, 0), |s| s.place);
    let corner = tile.corner();
    Position { x: corner.x + u32::from(width) / 2, y: corner.y + u32::from(height) / 2 }
}

/// The top left tile of a building whose middle is there.
pub fn tile_of(building: UnitType, center: Position) -> TilePosition {
    let (width, height) = data::stats(building).map_or((0, 0), |s| s.place);
    let corner = |middle: u32, size: u16| middle.saturating_sub(u32::from(size) / 2);
    Position { x: corner(center.x, width), y: corner(center.y, height) }.tile()
}

/// The town hall a race starts with.
pub fn start_hall(race: Race) -> Option<UnitType> {
    start_buildings(race).first().copied()
}

/// The sites of a player's buildings, in the order they start; `start` is the player's start location. A
/// building without a known tile is left out.
pub fn sites(build: &PlayerBuild, start: Option<Position>) -> Vec<Site> {
    let mut sites = Sites::default();
    if let (Some(building), Some(start)) = (start_hall(build.player.race), start) {
        let tile = tile_of(building, start);
        sites.all.push(Site { event: None, building, tile, from: 0, done: 0, until: None, deduced: false, landed: false });
    }
    let mut flights = build.flights.iter().peekable();
    for (i, event) in build.events.iter().enumerate() {
        while let Some(flight) = flights.next_if(|f| f.frame <= event.frame) {
            sites.fly(flight.frame, flight.action);
        }
        sites.build(i, event);
    }
    for flight in flights {
        sites.fly(flight.frame, flight.action);
    }
    // A building cancelled before the worker arrived was never there.
    sites.all.retain(|s| s.until.is_none_or(|until| s.from < until));
    sites.all.sort_by_key(|s| s.from);
    sites.all
}

#[derive(Debug, Default)]
struct Sites {
    all: Vec<Site>,
    /// The buildings in the air, as they were on the ground.
    flying: Vec<Site>,
}

impl Sites {
    fn build(&mut self, index: usize, event: &Event) {
        let Item::Building(building) = event.item else { return };
        if !matches!(event.status, Status::Ok | Status::Lost | Status::Cancelled) {
            return;
        }
        let from = event.frame;
        let site =
            |tile, until, deduced| Site { event: Some(index), building, tile, from, done: event.done_frame, until, deduced, landed: false };
        if let Some(tile) = event.tile {
            self.all.push(site(tile, event.end_frame, false));
        } else if let Some(parent) = rule(event.item, 0).addon_of {
            // Written by hand: next to the first building that has none.
            let taken = |tile: TilePosition| self.all.iter().any(|s| s.tile == tile && s.is_there(from));
            let free = |s: &&Site| s.building == parent && s.done <= from && s.is_there(from) && !taken(addon_tile(s.tile));
            if let Some(parent) = self.all.iter().filter(free).min_by_key(|s| s.done) {
                let tile = addon_tile(parent.tile);
                self.all.push(site(tile, event.end_frame, true));
            }
        } else if event.source == Source::BuildingMorph && event.end_frame.is_none_or(|end| from < end) {
            let could = |s: &Site| morphs_into(s.building, building) && s.done <= from && s.is_there(from);
            let candidates = self.all.iter().filter(|s| could(s)).count();
            let Some(old) = self.all.iter_mut().filter(|s| could(s)).min_by_key(|s| s.done) else { return };
            let before = *old;
            old.until = Some(from);
            // With a single one that could morph there is no doubt.
            self.all.push(site(before.tile, event.end_frame.or(before.until), before.deduced || candidates > 1));
            if let (Status::Cancelled, Some(back)) = (event.status, event.end_frame) {
                self.all.push(Site { from: back, done: back, ..before });
            }
        }
    }

    fn fly(&mut self, frame: u32, action: FlightAction) {
        match action {
            // The order may be repeated: the building is no longer on the ground then.
            FlightAction::LiftOff { at } => {
                if let Some(site) = self.all.iter_mut().find(|s| s.is_there(frame) && s.center() == at) {
                    // Gone "later" from a place it had left: another building took it.
                    self.flying.push(Site { until: None, ..*site });
                    site.until = Some(frame);
                }
            }
            FlightAction::Land { building, tile } => {
                if let Some(i) = self.flying.iter().position(|s| s.building == building) {
                    let site = self.flying.remove(i);
                    self.all.push(Site { tile, from: frame, done: frame, landed: true, ..site });
                } else if let Some(site) = self.all.iter_mut().rfind(|s| s.building == building && s.landed && s.is_there(frame)) {
                    // It had not landed yet and is sent elsewhere.
                    site.tile = tile;
                }
            }
        }
    }
}

/// Whether a building becomes another in one step.
fn morphs_into(from: UnitType, into: UnitType) -> bool {
    rule(Item::Building(into), 0).from.is_some_and(|(source, _)| source == from)
}

/// The tile of an add-on, from the one of its building.
fn addon_tile(parent: TilePosition) -> TilePosition {
    TilePosition::new(parent.x.saturating_add(4), parent.y.saturating_add(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build_order::Flight;
    use crate::header::{Player, player_type};

    fn player(race: Race, events: Vec<Event>, flights: Vec<Flight>) -> PlayerBuild {
        let player = Player { slot_index: 0, slot_id: 0, id: 0, kind: player_type::HUMAN, race, team: 1, name: String::new(), color: None };
        PlayerBuild { player, events, flights, left_frame: None, shared: 0, reference: false }
    }

    fn placed(frame: u32, building: UnitType, x: u16) -> Event {
        Event {
            done_frame: frame + 100,
            tile: Some(TilePosition::new(x, 10)),
            ..Event::new(frame, Item::Building(building), Source::Build)
        }
    }

    #[test]
    fn a_morph_stays_where_the_building_was() {
        let sunken = Event { done_frame: 900, ..Event::new(500, Item::Building(UnitType::SUNKEN_COLONY), Source::BuildingMorph) };
        let events = vec![placed(100, UnitType::CREEP_COLONY, 20), placed(200, UnitType::CREEP_COLONY, 30), sunken];
        let sites = sites(&player(Race::Zerg, events, Vec::new()), Some(Position { x: 320, y: 240 }));
        assert_eq!(sites[0].tile, TilePosition::new(8, 6), "the starting Hatchery, around the start location");
        assert_eq!((sites[1].tile.x, sites[1].until), (20, Some(500)));
        assert_eq!((sites[3].tile.x, sites[3].deduced, sites[3].event), (20, true, Some(2)));
        assert!(sites[2].is_there(1000) && !sites[1].is_there(500));
    }

    #[test]
    fn a_building_that_lifts_off_is_where_it_lands() {
        let (barracks, tile) = (UnitType::BARRACKS, TilePosition::new(40, 50));
        let at = center(barracks, TilePosition::new(20, 10));
        let flight = |frame, action| Flight { frame, action };
        let flights = vec![
            flight(300, FlightAction::LiftOff { at }),
            flight(310, FlightAction::LiftOff { at }),
            flight(400, FlightAction::Land { building: barracks, tile: TilePosition::new(41, 50) }),
            flight(420, FlightAction::Land { building: barracks, tile }),
        ];
        let sites = sites(&player(Race::Terran, vec![placed(100, barracks, 20), placed(110, barracks, 30)], flights), None);
        assert_eq!(sites.len(), 3);
        assert_eq!((sites[0].until, sites[1].until), (Some(300), None));
        assert_eq!((sites[2].tile, sites[2].from, sites[2].event, sites[2].landed), (tile, 400, Some(0), true));
    }

    #[test]
    fn an_add_on_without_a_tile_goes_next_to_its_building() {
        let shop = |frame| Event::new(frame, Item::Building(UnitType::MACHINE_SHOP), Source::Build);
        let events = vec![placed(100, UnitType::FACTORY, 20), placed(110, UnitType::FACTORY, 30), shop(300), shop(310), shop(320)];
        let tiles: Vec<TilePosition> = sites(&player(Race::Terran, events, Vec::new()), None).iter().map(|s| s.tile).collect();
        assert_eq!(tiles[2..], [TilePosition::new(24, 11), TilePosition::new(34, 11)], "the third has no Factory");
    }

    #[test]
    fn a_tile_and_the_middle_of_its_building_agree() {
        for building in [UnitType::COMMAND_CENTER, UnitType::BARRACKS, UnitType::PYLON, UnitType::SUNKEN_COLONY] {
            let tile = TilePosition::new(7, 9);
            assert_eq!(tile_of(building, center(building, tile)), tile);
        }
    }
}

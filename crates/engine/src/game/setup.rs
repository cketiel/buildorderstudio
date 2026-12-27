//! The start of a game: the map's units, then the players' ones.

use std::cmp::Reverse;

use replay::data;
use replay::header::{Header, Race};
use replay::ids::UnitType;

use crate::map::Map;
use crate::select::Selection;
use crate::slots::Place;
use crate::world::{Player, PlayerId, Resources, UnitId, UnitState};

use super::{Game, Geyser, MAX_LARVAE};

/// What every player starts with (ECO-STA-001, SUP-STA-001).
const START_MINERALS: i32 = 50;
const START_WORKERS: u16 = 4;

/// A player, and the slot that tells where and when their units are created.
struct Starting {
    owner: PlayerId,
    slot: u16,
}

impl Game {
    /// Creates the units in the order of MDL-WLD-022: the map's, then each player's from the highest slot
    /// down, then the Zerg players' third Larva.
    pub(super) fn set_up(&mut self, header: &Header, map: &Map) {
        let places: Vec<Option<Place>> = (0..map.preplaced).map(|_| self.world.slots.take(None)).collect();
        let geysers = map.resources.iter().filter(|r| !r.is_minerals());
        self.geysers = geysers.filter_map(|r| Some(Geyser { position: r.position, place: (*places.get(r.order)?)? })).collect();

        let mut players = self.add_players(header);
        players.sort_by_key(|p| Reverse(p.slot));
        let mut hatcheries = Vec::new();
        for player in &players {
            let town_hall = self.add_starting_units(player.owner);
            // The town hall stands on the start location (MAP-STA-001).
            self.world[town_hall].position = u8::try_from(player.slot).ok().and_then(|slot| map.start_of(slot));
            if self.is_race(player.owner, Race::Zerg) {
                hatcheries.push(town_hall);
            }
        }
        for hatchery in hatcheries {
            self.world.add_larva(hatchery, 0);
        }
    }

    /// Adds the players that give commands.
    fn add_players(&mut self, header: &Header) -> Vec<Starting> {
        let mut players = Vec::new();
        for (header_index, player) in header.players.iter().enumerate() {
            if player.id == u8::MAX || matches!(player.race, Race::Other(_)) {
                continue;
            }
            let owner = self.world.add_player(Player {
                header_index,
                race: player.race,
                stock: Resources { minerals: START_MINERALS, gas: 0 },
                gathered: Resources::default(),
                supply_used_x2: 0,
                left_frame: None,
            });
            self.players_by_id.insert(player.id, owner);
            self.selections.push(Selection::default());
            players.push(Starting { owner, slot: player.slot_id });
        }
        players
    }

    /// Adds a player's starting units, and returns the town hall.
    fn add_starting_units(&mut self, owner: PlayerId) -> UnitId {
        let race = self.world[owner].race;
        let kind = match race {
            Race::Terran => UnitType::COMMAND_CENTER,
            Race::Protoss => UnitType::NEXUS,
            Race::Zerg | Race::Other(_) => UnitType::HATCHERY,
        };
        let town_hall = self.world.add_unit(kind, owner, UnitState::Complete, 0);
        self.number_producer(town_hall);
        if race == Race::Zerg {
            // The third Larva comes after every player's units (MDL-WLD-022).
            for _ in 0..MAX_LARVAE - 1 {
                self.world.add_larva(town_hall, 0);
            }
            self.world.add_unit(UnitType::OVERLORD, owner, UnitState::Complete, 0);
        }
        for _ in 0..START_WORKERS {
            self.world.add_unit(data::worker(race), owner, UnitState::Complete, 0);
        }
        self.world[owner].supply_used_x2 = START_WORKERS * 2;
        town_hall
    }

    /// Gives a producing building its number among the player's producers.
    pub(super) fn number_producer(&mut self, unit: UnitId) {
        let owner = self.world[unit].owner;
        let others = self.producer_numbers.keys().filter(|&&u| self.world[u].owner == owner).count();
        self.producer_numbers.entry(unit).or_insert(u16::try_from(others + 1).unwrap_or(u16::MAX));
    }
}

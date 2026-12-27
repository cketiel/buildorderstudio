//! Places of a build order on a map of the table: from words to positions, and back.

use buildorder::bo::{BoFile, Place};
use maps::{Base, Game, KnownMap};
use replay::build_order::BuildOrder;
use replay::position::{Position, TilePosition};

/// A building belongs to a place when it is this close to its centre, in pixels (20 tiles).
const NEAR_PLACE: u32 = 20 * 32;

/// The centre of a place, for a player at `own` against one at `enemy`.
pub(crate) fn position(map: &KnownMap, own: &Base, enemy: &Base, place: Place) -> Position {
    match place {
        Place::Main => own.main,
        Place::Natural => own.natural,
        Place::EnemyMain => enemy.main,
        Place::EnemyNatural => enemy.natural,
        Place::Middle => TilePosition::new(map.width / 2, map.height / 2).center(),
    }
}

/// The place a building was put in: the nearest, if it is near. Other expansions have no name.
fn place_of(map: &KnownMap, own: &Base, enemy: &Base, tile: TilePosition) -> Option<Place> {
    let at = tile.center();
    Place::ALL
        .into_iter()
        .map(|place| (place, position(map, own, enemy, place)))
        .filter(|(_, center)| at.is_within(*center, NEAR_PLACE))
        .min_by_key(|(_, center)| at.distance_squared(*center))
        .map(|(place, _)| place)
}

/// Says where the buildings of a player went, in steps just read from a replay. Only for a 1v1 on a map of
/// the table: anywhere else the enemy's base or the naturals are not known.
pub(crate) fn fill(file: &mut BoFile, bo: &BuildOrder, player: usize, game: Option<&Game<'_>>) {
    let (Some(game), true) = (game, bo.is_1v1() && player < 2) else { return };
    let base = |i: usize| game.base(game.side(bo.players[i].player.slot_index)?.base?);
    let (Some(own), Some(enemy)) = (base(player), base(1 - player)) else { return };
    file.set_places(&bo.players[player], |tile| place_of(game.map(), own, enemy, tile));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_named_from_each_player_s_side() {
        for map in maps::Table::builtin().maps() {
            let (a, b) = (&map.bases[0], &map.bases[1]);
            let tile = |p: Position| TilePosition::new(u16::try_from(p.x / 32).unwrap(), u16::try_from(p.y / 32).unwrap());
            for (from, main, natural) in [((a, b), Place::Main, Place::Natural), ((b, a), Place::EnemyMain, Place::EnemyNatural)] {
                assert_eq!(place_of(map, from.0, from.1, tile(a.main)), Some(main), "{}", map.title);
                assert_eq!(place_of(map, from.0, from.1, tile(a.natural)), Some(natural), "{}", map.title);
            }
        }
    }

    #[test]
    fn a_replay_on_a_known_map_says_where_buildings_went() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../tests/corpus/scr121_1v1_zvt_long_knockout.rep");
        let Ok(data) = std::fs::read(path) else {
            eprintln!("no replays in tests/corpus; skipped (see docs/CORPUS.md)");
            return;
        };
        let bo = replay::parse(&data).unwrap();
        let game = Game::from_replay(&data, maps::Table::builtin()).unwrap();
        for player in 0..2 {
            let mut file = BoFile::from_replay(&bo, player, "x.rep");
            fill(&mut file, &bo, player, game.as_ref());
            let first = file.steps.iter().find(|s| s.place.is_some()).unwrap();
            assert_eq!(first.place, Some(Place::Main), "the first building goes up at home");
            assert!(file.steps.iter().any(|s| s.place == Some(Place::Natural)));
            assert_eq!(BoFile::parse(&file.to_text()).unwrap(), file);
        }
    }
}

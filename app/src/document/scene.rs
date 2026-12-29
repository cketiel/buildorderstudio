//! What the big map shows of a document: its buildings on their tiles, its units at the rally points of the
//! buildings that make them, and the ways of its scouts.
//!
//! A replay says where every building went. A build order saved from one keeps those tiles, good only on their
//! map and from the same start location; written by hand, it only names places, and its buildings go next to
//! the middle of each, marked as approximate. A tile that was lost is never made up.
//!
//! Only the steps the timeline shows are on the map, with the same numbers.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use buildorder::bo::{BoFile, Place, Step, TileMap};
use maps::{Base, GEYSER, Game, MapId, Route, Table, Terrain};
use replay::build_order::{BuildOrder, Item, PlayerBuild, Site, Status, sites, start_hall, tile_of};
use replay::data;
use replay::header::Race;
use replay::ids::UnitType;
use replay::position::{Position, TILE_SIZE, TilePosition};

use super::places;
use super::source::lacks_positions;
use crate::app::Doc;
use crate::strings as s;
use crate::ui::editor::{MapChoice, Overview, PlanView, map_title};
use crate::ui::explorer::Kind;
use crate::ui::map_view::{Building, Leg, Owner, Scene, ScenePlayer, Start, Step as SceneStep, Trip, Unit, building_size};
use crate::ui::theme::DANGER;
use crate::ui::view::{PlayerLabel, pcolor};

/// Two start locations are the same when they are this close, in pixels.
const SAME_START: u32 = 4 * TILE_SIZE;
/// Tiles left free around the middle of a main, where its town hall and its workers are.
const MAIN_CLEARING: i32 = 7;
/// How far from the middle of a place a building is put, in tiles.
const PLACE_REACH: i32 = 24;
/// Buildings that go on a geyser.
const ON_GAS: [UnitType; 3] = [UnitType::REFINERY, UnitType::EXTRACTOR, UnitType::ASSIMILATOR];

/// What the map shows of a document; `None` when its map is not known. `choice` is the map chosen for the
/// build orders that do not come from a replay, and `numbers` those of the steps (0: hidden by the filters).
pub(crate) fn of(d: &Doc, choice: &MapChoice, numbers: &[Vec<u32>]) -> Option<Scene> {
    match &d.file {
        Some(file) => of_file(d, file, choice, numbers),
        None if d.kind == Kind::Map => Some(of_map(d, d.overview.as_deref()?)),
        None => Some(of_replay(d, d.overview.as_deref()?, numbers)),
    }
}

/// Whether the document has a map to show.
pub(crate) fn has_map(d: &Doc) -> bool {
    d.file.is_some() || d.overview.is_some()
}

fn players(d: &Doc, start: impl Fn(usize) -> Option<Position>) -> Vec<ScenePlayer> {
    (0..d.bo.players.len())
        .map(|i| ScenePlayer {
            name: PlayerLabel::of(&d.bo, i).name,
            color: pcolor(&d.bo, i),
            race: d.bo.players[i].player.race,
            start: start(i),
        })
        .collect()
}

/// The parts of a scene that change with the document.
struct Parts {
    terrain: Rc<Terrain>,
    title: String,
    players: Vec<ScenePlayer>,
    buildings: Vec<Building>,
    units: Vec<Unit>,
    trips: Vec<Trip>,
    starts: Vec<Start>,
    /// The replay the tiles were in, when it is not found.
    missing_replay: Option<String>,
}

/// Puts a scene together, with the steps the timeline shows in order.
fn scene(d: &Doc, numbers: &[Vec<u32>], parts: Parts) -> Scene {
    let Parts { terrain, title, players, mut buildings, mut units, mut trips, starts, missing_replay } = parts;
    let number = |player: usize, event: Option<usize>| match event {
        Some(event) => numbers.get(player).and_then(|n| n.get(event)).copied().unwrap_or(0),
        None => 0,
    };
    let last = buildings.iter().map(|b| b.site.done).max().unwrap_or(0);
    let end = if d.file.is_some() { d.bo.header.frames.max(last) } else { d.bo.header.frames };
    buildings.retain(|b| b.site.event.is_none() || number(b.player, b.site.event) > 0);
    units.retain(|u| number(u.player, Some(u.event)) > 0);
    trips.retain(|t| number(t.player, Some(t.event)) > 0);
    buildings.sort_by_key(|b| b.site.from);

    let mut steps: Vec<SceneStep> = Vec::new();
    for building in buildings.iter().filter(|b| b.site.event.is_none() && !b.site.landed) {
        let item = Item::Building(building.site.building);
        steps.push(SceneStep { player: building.player, event: None, item, level: 0, number: 0, frame: 0, done: 0, end: None });
    }
    for (player, build) in d.bo.players.iter().enumerate() {
        for (i, e) in build.events.iter().enumerate() {
            let number = number(player, Some(i));
            if number > 0 {
                let (item, level) = (e.item, e.level);
                steps.push(SceneStep { player, event: Some(i), item, level, number, frame: e.frame, done: e.done_frame, end: e.end_frame });
            }
        }
    }
    steps.sort_by_key(|s| (s.frame, s.number, s.player));
    // What was cancelled or refused was never on the map.
    let was_there = |s: &SceneStep| {
        let event = s.event.and_then(|i| d.bo.players[s.player].events.get(i));
        event.is_some_and(|e| matches!(e.status, Status::Ok | Status::Lost))
    };
    let placeless = steps
        .iter()
        .filter(|s| matches!(s.item, Item::Building(_)) && was_there(s))
        .filter(|s| !buildings.iter().any(|b| b.key() == s.key()))
        .count();
    Scene {
        terrain,
        title,
        players,
        buildings,
        units,
        steps,
        trips,
        starts,
        is_map_file: d.kind == Kind::Map,
        end: end.max(1),
        placeless,
        missing_replay,
    }
}

/// Room between a building and a unit that comes out of it, in pixels.
const BESIDE: u32 = 20;

/// The units of a player, where they go when they are made: the rally point of their building or, without one,
/// under it. Which building it was is then a guess when there are several.
fn units(player: usize, build: &PlayerBuild, sites: &[Site]) -> Vec<Unit> {
    let race = build.player.race;
    let mut free_at = vec![0u32; sites.len()];
    let mut out = Vec::new();
    for (event, e) in build.events.iter().enumerate() {
        let Item::Unit(kind) = e.item else { continue };
        if kind == data::worker(race) || !matches!(e.status, Status::Ok | Status::Lost) {
            continue;
        }
        let maker = replay::tech::producer(race, e.item, e.level);
        let makes = |s: &Site| maker.is_some_and(|m| replay::tech::counts_as(s.building, m)) && s.done <= e.frame && s.is_there(e.frame);
        let beside = (0..sites.len()).filter(|&i| makes(&sites[i])).min_by_key(|&i| free_at[i]).map(|i| {
            free_at[i] = e.done_frame;
            let (center, height) = (sites[i].center(), building_size(sites[i].building).1);
            Position { x: center.x, y: center.y + u32::from(height) / 2 + BESIDE }
        });
        if let Some(at) = e.rally.or(beside) {
            out.push(Unit { player, event, kind, at, done: e.done_frame, rallied: e.rally.is_some() });
        }
    }
    out
}

fn of_replay(d: &Doc, overview: &Overview, numbers: &[Vec<u32>]) -> Scene {
    let bo = &d.bo;
    let start = |i: usize| overview.start_of(bo.players.get(i)?.player.slot_index);
    let (mut buildings, mut soldiers) = (Vec::new(), Vec::new());
    for (i, build) in bo.players.iter().enumerate() {
        let sites = sites(build, start(i));
        soldiers.extend(units(i, build, &sites));
        buildings.extend(sites.into_iter().map(|site| Building { player: i, site, approximate: false }));
    }
    let trips = d.map.as_ref().map_or_else(Vec::new, |game| replay_trips(game, d));
    let title = d.map.as_ref().map_or_else(|| bo.header.map_name.clone(), |g| map_title(g.map()));
    let players = players(d, start);
    let terrain = overview.terrain();
    let starts = starts(&terrain, &owners(&players));
    scene(d, numbers, Parts { terrain, title, players, buildings, units: soldiers, trips, starts, missing_replay: None })
}

/// A map without a game.
fn of_map(d: &Doc, overview: &Overview) -> Scene {
    let terrain = overview.terrain();
    let known = Table::builtin().map(terrain.id());
    let name = known.map_or_else(|| d.bo.header.map_name.clone(), map_title);
    let title = format!("{name} · {}", s::map_summary(&terrain));
    let starts = starts(&terrain, &[]);
    let (players, buildings, units, trips) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    scene(d, &[], Parts { terrain, title, players, buildings, units, trips, starts, missing_replay: None })
}

/// A player at a start location.
struct Owned {
    start: Position,
    owner: Owner,
}

/// The players whose start is known, in order.
fn owners(players: &[ScenePlayer]) -> Vec<Owned> {
    let owned = |p: &ScenePlayer| Some(Owned { start: p.start?, owner: Owner { name: p.name.clone(), color: p.color } });
    players.iter().filter_map(owned).collect()
}

/// The start locations of a map: those of the players, in their order, then the rest around the clock. On a map
/// of the table they have their natural.
fn starts(terrain: &Terrain, owned: &[Owned]) -> Vec<Start> {
    let owner = |main: Position| owned.iter().position(|o| o.start.is_within(main, SAME_START));
    let start = |main: Position| Start {
        base: None,
        clock: terrain.clock(main),
        main,
        natural: None,
        owner: owner(main).map(|i| owned[i].owner.clone()),
    };
    let mut out: Vec<Start> = match Table::builtin().map(terrain.id()) {
        Some(map) => {
            map.bases.iter().map(|b| Start { base: Some(b.number), clock: b.clock, natural: Some(b.natural), ..start(b.main) }).collect()
        }
        None => terrain.starts().iter().map(|&main| start(main)).collect(),
    };
    // The hours go round from 1 to 12.
    out.sort_by_key(|s| (owner(s.main).unwrap_or(usize::MAX), s.clock));
    out
}

/// The ways of each player's scouts, until each finds the enemy.
fn replay_trips(game: &Game<'_>, d: &Doc) -> Vec<Trip> {
    let side = |i: usize| game.side(d.bo.players.get(i)?.player.slot_index);
    let enemy = |i: usize| if d.bo.players.len() == 2 { side(1 - i)?.base } else { None };
    let mut out = Vec::new();
    for (player, build) in d.bo.players.iter().enumerate() {
        let Some((side, base)) = side(player).and_then(|side| Some((side, side.base?))) else { continue };
        for (scout, event) in side.scouts.iter().zip(scout_steps(build)) {
            let found = scout.visits.iter().position(|&v| Some(v) == enemy(player)).map_or(scout.visits.len(), |at| at + 1);
            let sent = Sent { player, event, race: side.race, base, left: scout.left };
            out.extend(trip(game, &sent, &scout.visits[..found]));
        }
    }
    out
}

/// The steps that send a scout, in order.
fn scout_steps(build: &PlayerBuild) -> impl Iterator<Item = usize> {
    build.events.iter().enumerate().filter(|(_, e)| e.item == Item::Scout).map(|(i, _)| i)
}

/// A worker sent to look for the enemy.
struct Sent {
    player: usize,
    /// The step that sent it.
    event: usize,
    race: Race,
    /// The base it leaves.
    base: u8,
    /// The frame it leaves.
    left: u32,
}

/// A scout's way through some bases, at the measured times; it ends at the first way that is not recorded.
fn trip(game: &Game<'_>, sent: &Sent, visits: &[u8]) -> Option<Trip> {
    let &Sent { player, event, race, base, left } = sent;
    let worker = data::worker(race);
    let mut at = base;
    let mut legs = Vec::new();
    for &visit in visits {
        let measured = game.travel(Route::MainToMain, at, visit, worker).and_then(maps::Travel::arrived);
        let (Some(points), Some(frames)) = (game.path(at, visit, worker), measured) else { break };
        legs.push(Leg { points: points.to_vec(), frames: frames.max(1) });
        at = visit;
    }
    (!legs.is_empty()).then_some(Trip { player, event, worker, left, legs })
}

/// Where a build order is shown.
struct Ground {
    terrain: Rc<Terrain>,
    title: String,
    own: Position,
    enemy: Option<Position>,
    /// The map in the table, with the bases.
    view: Option<PlanView>,
}

impl Ground {
    /// The map chosen, or the one the tiles of the file are for.
    fn of(file: &BoFile, tiles: Option<&TileMap>, choice: &MapChoice) -> Option<Ground> {
        let known = |t: &&TileMap| t.map.parse().is_ok_and(|id: MapId| Table::builtin().map(id).is_some());
        if let Some(tiles) = tiles.filter(|t| !choice.is_made() && !known(t)) {
            let terrain = saved_terrain(&maps_dir(), &tiles.map)?;
            return Some(Ground {
                terrain: Rc::new(terrain),
                title: file.map.clone(),
                own: tiles.start,
                enemy: tiles.enemy_start,
                view: None,
            });
        }
        let view = choice.view(file)?;
        let mut terrain = Terrain::of_known(view.game.map());
        if terrain.tiles().is_empty() {
            terrain = saved_terrain(&maps_dir(), &view.game.map().id.to_string()).unwrap_or(terrain);
        }
        let (own, enemy) = (view.own.main, Some(view.enemy.main));
        Some(Ground { terrain: Rc::new(terrain), title: map_title(view.game.map()), own, enemy, view: Some(view) })
    }

    /// The players on this ground, and the enemy the build order is against when it is not one of them.
    fn owners(&self, players: &[ScenePlayer]) -> Vec<Owned> {
        let mut out = owners(players);
        if let Some(start) = self.enemy.filter(|&enemy| !out.iter().any(|o| o.start == enemy)) {
            out.push(Owned { start, owner: Owner { name: s::tr().plan_enemy.to_owned(), color: DANGER } });
        }
        out
    }

    /// The bases of a player and of its enemy, seen from the player.
    fn bases(&self, is_enemy: bool) -> Option<(&Base, &Base)> {
        let view = self.view.as_ref()?;
        Some(if is_enemy { (&view.enemy, &view.own) } else { (&view.own, &view.enemy) })
    }
}

fn of_file(d: &Doc, file: &BoFile, choice: &MapChoice, numbers: &[Vec<u32>]) -> Option<Scene> {
    let tiles = file.tile_map();
    // A map that was not kept on this computer: the build order is shown on one that is known.
    let ground = Ground::of(file, tiles.as_ref(), choice).or_else(|| Ground::of(file, None, choice))?;
    let is_enemy = |i: usize| d.bo.players[i].reference || (d.variation.is_none() && i == 1);
    // Next to a variation without an opponent goes its main line, for comparison: it is the same player.
    let compared =
        d.variation.as_deref().and_then(|id| file.variation(id)).is_some_and(|v| v.opponent_id.is_empty() && v.opponent_steps.is_empty());
    let start = |i: usize| match (is_enemy(i), compared) {
        (true, true) => None,
        (true, false) => ground.enemy,
        (false, _) => Some(ground.own),
    };
    let near = |a: Option<Position>, b: Option<Position>| matches!((a, b), (Some(a), Some(b)) if a.is_within(b, SAME_START));
    // Its tiles were in a replay that is not here: none is made up.
    let lost = lacks_positions(file);
    let (mut buildings, mut soldiers) = (Vec::new(), Vec::new());
    for (i, build) in d.bo.players.iter().enumerate() {
        if start(i).is_none() {
            continue;
        }
        let (enemy, reference) = (is_enemy(i), build.reference);
        let steps = match (reference, &d.variation) {
            // A line of the database is on no map in particular.
            (true, _) => Vec::new(),
            (false, Some(id)) => file.line(Some(id)),
            (false, None) => file.side(i).steps.clone(),
        };
        let exact = !reference
            && tiles.as_ref().is_some_and(|t| {
                t.map == ground.terrain.id().to_string()
                    && near(Some(if enemy { t.enemy_start.unwrap_or(t.start) } else { t.start }), start(i))
            });
        let steps = if lost { Vec::new() } else { steps };
        let placed = placed(build, &steps, exact, &ground, enemy, start(i));
        soldiers.extend(units(i, &placed.build, &placed.sites));
        buildings.extend(placed.sites.into_iter().map(|site| {
            let approximate = site.event.is_some_and(|e| placed.approximate.contains(&e));
            Building { player: i, site, approximate }
        }));
    }
    let trips = ground.view.as_ref().map_or_else(Vec::new, |view| {
        (0..d.bo.players.len()).filter(|&i| !is_enemy(i)).filter_map(|i| planned_trip(view, i, &d.bo.players[i])).collect()
    });
    let players = players(d, start);
    let starts = starts(&ground.terrain, &ground.owners(&players));
    let (terrain, title) = (Rc::clone(&ground.terrain), ground.title.clone());
    let missing_replay = lost.then(|| file.replay.clone());
    Some(scene(d, numbers, Parts { terrain, title, players, buildings, units: soldiers, trips, starts, missing_replay }))
}

/// The way of the first scout of a build order, in the fastest order to look for the enemy.
fn planned_trip(view: &PlanView, player: usize, build: &PlayerBuild) -> Option<Trip> {
    let event = scout_steps(build).next()?;
    let search = view.game.search(view.own.number, data::worker(build.player.race))?;
    let order: Vec<u8> = search.sightings.iter().map(|s| s.base).collect();
    let found = order.iter().position(|&b| b == view.enemy.number).map_or(order.len(), |at| at + 1);
    let sent = Sent { player, event, race: build.player.race, base: view.own.number, left: build.events[event].frame };
    trip(&view.game, &sent, &order[..found])
}

/// The buildings of a build order on the ground.
struct Placed {
    /// Its orders, with the tiles and rally points that are good on this ground.
    build: PlayerBuild,
    sites: Vec<Site>,
    /// Events whose tile was chosen here.
    approximate: Vec<usize>,
}

/// Gives a tile to the buildings that only name a place, and finds where everything stands.
fn placed(build: &PlayerBuild, steps: &[Step], exact: bool, ground: &Ground, enemy: bool, start: Option<Position>) -> Placed {
    let mut build = build.clone();
    if !exact {
        for event in &mut build.events {
            event.tile = None;
            event.rally = None;
        }
        build.flights.clear();
    }
    let mut taken = Taken::new(&ground.terrain);
    if let (Some(start), Some(hall)) = (start, start_hall(build.player.race)) {
        taken.add(tile_of(hall, start), hall);
    }
    for event in &build.events {
        if let (Item::Building(id), Some(tile)) = (event.item, event.tile) {
            taken.add(tile, id);
        }
    }
    let mut approximate = Vec::new();
    for (i, event) in build.events.iter_mut().enumerate() {
        let Some(step) = steps.get(i).filter(|s| s.item == event.item && s.goes_somewhere()) else { continue };
        let (Item::Building(id), Some(place), None, Some((own, other))) = (event.item, step.place, event.tile, ground.bases(enemy)) else {
            continue;
        };
        let center = places::position(ground.view.as_ref().expect("the bases come from it").game.map(), own, other, place);
        if let Some(tile) = taken.room_for(id, place, center) {
            taken.add(tile, id);
            event.tile = Some(tile);
            approximate.push(i);
        }
    }
    Placed { sites: sites(&build, start), build, approximate }
}

/// Tiles already taken, to put buildings side by side.
struct Taken<'a> {
    terrain: &'a Terrain,
    areas: Vec<Area>,
}

/// A rectangle of tiles.
#[derive(Clone, Copy)]
struct Area {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
}

impl Area {
    fn new(tile: TilePosition, building: UnitType) -> Area {
        let (width, height) = building_size(building);
        let tiles = |pixels: u16| i32::from(pixels.div_ceil(TILE_SIZE as u16));
        Area { left: tile.x.into(), top: tile.y.into(), width: tiles(width), height: tiles(height) }
    }

    /// Whether they touch or are less than `gap` tiles apart.
    fn is_near(&self, other: &Area, gap: i32) -> bool {
        self.left < other.left + other.width + gap
            && other.left < self.left + self.width + gap
            && self.top < other.top + other.height + gap
            && other.top < self.top + self.height + gap
    }
}

impl<'a> Taken<'a> {
    fn new(terrain: &'a Terrain) -> Self {
        let areas = terrain.neutrals().iter().map(|n| Area::new(tile_of(n.kind, n.position), n.kind)).collect();
        Self { terrain, areas }
    }

    fn add(&mut self, tile: TilePosition, building: UnitType) {
        self.areas.push(Area::new(tile, building));
    }

    /// A tile for a building of a place: the nearest free one to its middle.
    fn room_for(&self, building: UnitType, place: Place, center: Position) -> Option<TilePosition> {
        if ON_GAS.contains(&building) {
            // The geyser itself is there; a second area is a building on it.
            let free = |tile: &TilePosition| self.areas.iter().filter(|a| (a.left, a.top) == (tile.x.into(), tile.y.into())).count() < 2;
            return self
                .terrain
                .neutrals()
                .iter()
                .filter(|n| n.kind == GEYSER && n.position.is_within(center, PLACE_REACH as u32 * TILE_SIZE))
                .map(|n| (n.position.distance_squared(center), tile_of(building, n.position)))
                .filter(|(_, tile)| free(tile))
                .min_by_key(|(distance, _)| *distance)
                .map(|(_, tile)| tile);
        }
        let hall = [Race::Protoss, Race::Terran, Race::Zerg].into_iter().any(|r| start_hall(r) == Some(building));
        let middle = tile_of(building, center);
        let size = Area::new(middle, building);
        let clearing = match place {
            Place::Main | Place::EnemyMain => MAIN_CLEARING,
            // The town hall itself goes in the middle of an expansion.
            Place::Natural | Place::EnemyNatural if !hall => MAIN_CLEARING - 2,
            _ => 0,
        };
        let (width, height) = (i32::from(self.terrain.width()), i32::from(self.terrain.height()));
        let mut offsets: Vec<(i32, i32)> = (-PLACE_REACH..=PLACE_REACH)
            .flat_map(|y| (-PLACE_REACH..=PLACE_REACH).map(move |x| (x, y)))
            .filter(|(x, y)| x * x + y * y >= clearing * clearing)
            .collect();
        offsets.sort_by_key(|&(x, y)| (x * x + y * y, y, x));
        offsets.into_iter().find_map(|(x, y)| {
            let area = Area { left: size.left + x, top: size.top + y, ..size };
            let inside = area.left >= 0 && area.top >= 0 && area.left + area.width <= width && area.top + area.height <= height;
            let free = inside && !self.areas.iter().any(|a| area.is_near(a, 1));
            free.then(|| Some(TilePosition::new(u16::try_from(area.left).ok()?, u16::try_from(area.top).ok()?)))?
        })
    }
}

/// The folder with the ground of the maps of the replays that build orders were saved from.
fn maps_dir() -> PathBuf {
    crate::settings::data_dir().join("maps")
}

/// The ground kept in a folder for a map, by its fingerprint.
fn saved_terrain(dir: &Path, map: &str) -> Option<Terrain> {
    // The name comes from a file: only a fingerprint is taken.
    let id: MapId = map.parse().ok()?;
    let terrain = Terrain::from_bytes(&std::fs::read(dir.join(id.to_string())).ok()?)?;
    (terrain.id() == id).then_some(terrain)
}

/// Keeps the ground of a replay's map, so that a build order saved from it can be seen on it. The build order
/// is saved all the same when it cannot be kept.
pub(crate) fn keep_ground(overview: &Overview) {
    let _ = keep_terrain(&maps_dir(), &overview.terrain());
}

fn keep_terrain(dir: &Path, terrain: &Terrain) -> std::io::Result<()> {
    let path = dir.join(terrain.id().to_string());
    if path.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    std::fs::write(path, terrain.to_bytes())
}

/// Keeps in a build order the tile of each building and the rally point of each unit, from its replay, and the
/// map they are for. `opponent` too when the file has both players.
pub(crate) fn fill(file: &mut BoFile, bo: &BuildOrder, overview: &Overview, player: usize, opponent: Option<usize>) {
    let start = |i: usize| overview.start_of(bo.players.get(i)?.player.slot_index);
    let Some(own) = start(player) else { return };
    let enemy_start = if bo.is_1v1() && player < 2 { start(1 - player) } else { opponent.and_then(start) };
    file.set_positions(&bo.players[player]);
    if let (Some(other), Some(_)) = (opponent, enemy_start) {
        file.opponent_mut().set_positions(&bo.players[other]);
    }
    file.set_tile_map(&TileMap { map: overview.terrain().id().to_string(), start: own, enemy_start });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::layout::{Options, ordinals};

    fn doc(kind: Kind, bo: replay::build_order::BuildOrder, file: Option<BoFile>) -> Doc {
        let ordinals = ordinals(&bo);
        Doc::new(kind, bo, file, PathBuf::new(), "x".to_owned(), String::new(), ordinals)
    }

    /// A replay of the test corpus; `None` when the corpus is not installed (see docs/CORPUS.md).
    fn replay_doc(name: &str) -> Option<Doc> {
        let data = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/corpus").join(name)).ok()?;
        let sections = replay::container::read_sections(&data).unwrap();
        let mut d = doc(Kind::Replay, replay::parse(&data).unwrap(), None);
        d.map = Game::from_sections(&sections, Table::builtin()).unwrap();
        d.overview = Overview::of_replay(&sections).map(Rc::new);
        Some(d)
    }

    /// The scene with every step shown.
    fn shown(d: &Doc) -> Scene {
        let options = Options { workers: true, cancelled: true, failed: true, ..Options::default() };
        of(d, &MapChoice::default(), &options.numbers(&d.bo)).unwrap()
    }

    fn file_doc(file: &BoFile) -> Doc {
        let file = BoFile::parse(&file.to_text()).unwrap();
        doc(Kind::BuildOrder, file.to_build_order(), Some(file))
    }

    /// A building of the timeline on the ground.
    #[derive(Debug, PartialEq)]
    struct Stand {
        building: UnitType,
        tile: TilePosition,
        approximate: bool,
    }

    fn stands(scene: &Scene, player: usize) -> Vec<Stand> {
        let its = scene.buildings.iter().filter(|b| b.player == player && !b.site.landed);
        its.map(|b| Stand { building: b.site.building, tile: b.site.tile, approximate: b.approximate }).collect()
    }

    #[test]
    fn a_build_order_saved_from_a_replay_keeps_every_tile() {
        let Some(d) = replay_doc("scr121_1v1_zvt_long_knockout.rep") else { return };
        let played = shown(&d);
        assert_eq!(played.trips.len(), 2);
        assert_eq!(played.placeless, 0);

        let mut file = BoFile::from_replay_both(&d.bo, 0, 1, "x.rep");
        fill(&mut file, &d.bo, d.overview.as_deref().unwrap(), 0, Some(1));
        let saved = shown(&file_doc(&file));
        assert_eq!(saved.terrain.id(), played.terrain.id());
        for player in 0..2 {
            let (played, saved) = (stands(&played, player), stands(&saved, player));
            // The file keeps what was really built, the replay also what was lost before it was finished.
            assert!(saved.len() > 20);
            for building in &saved {
                assert!(played.contains(building), "{building:?}");
            }
        }
        let places = |scene: &Scene| scene.units.iter().map(|u| (u.player, u.kind, u.done, u.at)).collect::<Vec<_>>();
        assert!(played.units.iter().filter(|u| u.rallied).count() > 20);
        assert_eq!(places(&saved), places(&played));
    }

    #[test]
    fn the_tiles_of_a_player_are_right_from_either_corner() {
        let Some(d) = replay_doc("scr121_1v1_zvt_long_knockout.rep") else { return };
        let played = shown(&d);
        let mut file = BoFile::from_replay(&d.bo, 1, "x.rep");
        fill(&mut file, &d.bo, d.overview.as_deref().unwrap(), 1, None);
        let saved = shown(&file_doc(&file));
        assert_eq!(saved.players[0].start, played.players[1].start);
        assert!(stands(&saved, 0).iter().all(|b| stands(&played, 1).contains(b)));
    }

    #[test]
    fn the_ground_of_any_map_is_kept_for_its_build_orders() {
        let Some(d) = replay_doc("scr121_1v1_pvz_polypoid.rep") else { return };
        let mut file = BoFile::from_replay(&d.bo, 0, "x.rep");
        fill(&mut file, &d.bo, d.overview.as_deref().unwrap(), 0, None);
        let map = file.tile_map().unwrap().map;
        let dir = std::env::temp_dir().join(format!("bos-maps-{}", std::process::id()));
        assert!(saved_terrain(&dir, &map).is_none());
        let terrain = d.overview.as_deref().unwrap().terrain();
        keep_terrain(&dir, &terrain).unwrap();
        let kept = saved_terrain(&dir, &map);
        std::fs::remove_dir_all(&dir).unwrap();
        let kept = kept.unwrap();
        assert_eq!(kept.to_bytes(), terrain.to_bytes());
        assert!(saved_terrain(&dir, "../settings.ini").is_none());
    }

    #[test]
    fn places_written_by_hand_are_told_apart_and_do_not_overlap() {
        let text = "BuildOrderStudio build-order 2
race = Zerg
map = KnockOut 1.4

[steps]
1:20 1905 9/9 Scouting
1:40 2381 9/9 Hatchery @at(natural)
1:50 2619 9/9 Spawning Pool @at(main)
2:10 3095 9/9 Extractor @at(main)
2:30 3571 9/9 Hydralisk Den @at(main)
2:50 4048 9/9 Evolution Chamber
3:20 4762 9/9 Lair
";
        let scene = shown(&file_doc(&BoFile::parse(text).unwrap()));
        // The Evolution Chamber says no place; the Lair is where the first Hatchery was.
        assert_eq!(scene.placeless, 1);
        let of_kind = |kind| scene.buildings.iter().find(|b| b.site.building == kind).unwrap();
        assert!(of_kind(UnitType::SPAWNING_POOL).approximate);
        let lair = of_kind(UnitType::LAIR);
        assert!(!lair.approximate);
        assert_eq!(Some(lair.site.center()), scene.players[0].start);
        let geysers = || scene.terrain.neutrals().iter().filter(|n| n.kind == GEYSER);
        assert!(geysers().count() == 0 || geysers().any(|n| n.position == of_kind(UnitType::EXTRACTOR).site.center()));
        assert_eq!(scene.trips.len(), 1);
        for (i, a) in scene.buildings.iter().enumerate() {
            for b in &scene.buildings[i + 1..] {
                let (a_area, b_area) = (Area::new(a.site.tile, a.site.building), Area::new(b.site.tile, b.site.building));
                assert!(a.site.tile == b.site.tile || !a_area.is_near(&b_area, 0), "{a:?} {b:?}");
            }
        }
    }
}

//! The Map tab: a build order on a map the reader chooses, with a start location for each player.
//!
//! The build order names places and moments; the table of travel times turns them into positions, ways and
//! arrival times.

use std::collections::HashSet;
use std::rc::Rc;

use maps::{Base, Game, KnownMap, MapId, Route, Table, Terrain, Travel};
use replay::build_order::{Item, PlayerBuild, Status};
use replay::data;
use replay::ids::UnitType;
use replay::position::Position;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use crate::document::places;
use crate::i18n::fill;
use crate::platform::gfx::rect;
use crate::strings as s;
use crate::ui::theme::DANGER;
use buildorder::bo::{self, BoFile, Place};

use super::layout::{finish_scroll, layout_tabs, map_line, open_map_button};
use super::map_section::{clock, map_title, relation_text};
use super::minimap::{BuildingGroup, Marker, Minimap, Way, has_ways};
use super::{Editor, Hit, MapLine, MapLineKind, PAD, Rects};

/// Height of a map in the open list, and of the buttons.
const LIST_ROW: f32 = 24.0;
const BUTTON_H: f32 = 28.0;
/// Width of the labels at the left of the buttons.
const LABEL_W: f32 = 54.0;
/// Most scouts whose arrival is told.
const MAX_SCOUTS: usize = 3;
/// Most buildings of a place told by name.
const MAX_BUILDINGS: usize = 8;

/// The map and the start locations chosen in the Map tab; kept from one build order to the next.
#[derive(Debug, Default, Clone)]
pub(crate) struct MapChoice {
    map: Option<MapId>,
    own: Option<u8>,
    enemy: Option<u8>,
    /// The list of maps is open.
    pub open: bool,
}

impl MapChoice {
    /// Chooses a map by its place in the table; the start locations go back to the first ones.
    pub(crate) fn pick_map(&mut self, index: usize) {
        *self = MapChoice { map: Table::builtin().maps().get(index).map(|m| m.id), ..MapChoice::default() };
    }

    /// Chooses the player's start location. Taking the enemy's swaps the two.
    pub(crate) fn pick_own(&mut self, view: &PlanView, base: u8) {
        let enemy = if view.enemy.number == base { view.own.number } else { view.enemy.number };
        (self.own, self.enemy) = (Some(base), Some(enemy));
    }

    /// Chooses the enemy's start location. Taking the player's swaps the two.
    pub(crate) fn pick_enemy(&mut self, view: &PlanView, base: u8) {
        let own = if view.own.number == base { view.enemy.number } else { view.own.number };
        (self.own, self.enemy) = (Some(own), Some(base));
    }

    /// Whether a map was chosen.
    pub(crate) fn is_made(&self) -> bool {
        self.map.is_some()
    }

    /// What the tab shows for a build order: the choice, or the map its tiles are for, or the one the file
    /// names, or the first map whose ways are recorded.
    pub(crate) fn view(&self, file: &BoFile) -> Option<PlanView> {
        let table = Table::builtin();
        let named = |m: &&KnownMap| !file.map.is_empty() && (m.title == file.map || m.aka == file.map);
        let tiles = file.tile_map();
        let map = self
            .map
            .and_then(|id| table.map(id))
            .or_else(|| table.map(tiles.as_ref()?.map.parse().ok()?))
            .or_else(|| table.maps().iter().find(named))
            .or_else(|| table.maps().iter().find(|m| has_ways(&Game::on_map(table, m))))
            .or_else(|| table.maps().first())?;
        let base = |number: Option<u8>| map.bases.iter().copied().find(|b| Some(b.number) == number);
        // On the map of its tiles, the players start where they did.
        let tiles = tiles.filter(|t| t.map == map.id.to_string());
        let started = |at: Option<Position>| {
            let at = at?;
            map.bases.iter().copied().min_by_key(|b| b.main.distance_squared(at))
        };
        let own = base(self.own).or_else(|| started(tiles.as_ref().map(|t| t.start))).or_else(|| map.bases.first().copied())?;
        let enemy = base(self.enemy)
            .or_else(|| started(tiles.as_ref()?.enemy_start))
            .filter(|b| *b != own)
            .or_else(|| map.bases.iter().copied().find(|b| *b != own))?;
        Some(PlanView { game: Game::on_map(table, map), own, enemy })
    }
}

/// A map with a start location for each player.
pub(crate) struct PlanView {
    pub game: Game<'static>,
    pub own: Base,
    pub enemy: Base,
}

/// The build order on the map.
pub(crate) struct Plan {
    view: PlanView,
    minimap: Minimap,
    lines: Vec<MapLine>,
}

impl Plan {
    /// Puts the steps of a player on the map; `events` are the same steps as the viewer shows them.
    pub(crate) fn new(view: PlanView, side: &BoFile, build: &PlayerBuild, tint: u32) -> Self {
        let lines = lines(&view, side, build);
        let minimap = minimap(&view, side, tint);
        Self { view, minimap, lines }
    }
}

/// Lays out the Map tab.
pub(crate) fn layout_plan(panel: D2D_RECT_F, ed: &Editor, plan: Plan) -> Rects {
    let t = s::tr();
    let mut r = Rects { panel, ..Default::default() };
    let mut y = layout_tabs(&mut r, ed.scroll);
    let (x0, x1) = (panel.left + PAD, panel.right - PAD);
    let Plan { view, minimap, lines } = plan;
    let map = view.game.map();

    r.buttons.push((t.plan_map, rect(x0, y, x0 + LABEL_W, y + BUTTON_H)));
    r.choices.push(Choice { hit: Hit::MapList, text: map_title(map), chosen: false, list: true });
    r.hits.push((Hit::MapList, rect(x0 + LABEL_W, y, x1, y + BUTTON_H)));
    y += BUTTON_H + 2.0;
    if ed.map.open {
        for (i, known) in listed(Table::builtin(), map) {
            r.choices.push(Choice { hit: Hit::MapPick(i), text: map_title(known), chosen: known.id == map.id, list: false });
            r.hits.push((Hit::MapPick(i), rect(x0 + LABEL_W, y, x1, y + LIST_ROW)));
            y += LIST_ROW;
        }
    }
    y += 6.0;
    for (label, chosen, hit) in
        [(t.plan_you, view.own, Hit::OwnBase as fn(u8) -> Hit), (t.plan_enemy, view.enemy, Hit::EnemyBase as fn(u8) -> Hit)]
    {
        r.buttons.push((label, rect(x0, y, x0 + LABEL_W, y + BUTTON_H)));
        let mut bases = map.bases.clone();
        bases.sort_by_key(|b| b.clock);
        let width = (x1 - x0 - LABEL_W) / bases.len() as f32;
        for (i, base) in bases.iter().enumerate() {
            let left = x0 + LABEL_W + i as f32 * width;
            r.choices.push(Choice { hit: hit(base.number), text: base.clock.to_string(), chosen: *base == chosen, list: false });
            r.hits.push((hit(base.number), rect(left, y, left + width - 4.0, y + BUTTON_H)));
        }
        y += BUTTON_H + 6.0;
    }
    r.hints.push((t.plan_clock_hint, rect(x0 + LABEL_W, y - 2.0, x1, y + 16.0)));
    y += 24.0;

    let (width, height) = minimap.size(x1 - x0);
    let left = x0 + (x1 - x0 - width) / 2.0;
    let caption = minimap.caption;
    r.minimap = Some((minimap, rect(left, y, left + width, y + height)));
    r.hits.push((Hit::Minimap, rect(left, y, left + width, y + height)));
    y += height + 8.0;
    y = open_map_button(&mut r, y, x0, x1);
    if let Some(text) = caption {
        y = map_line(&mut r, MapLine::text(text), y, x0, x1) + 6.0;
    }
    for line in lines {
        y = map_line(&mut r, line, y, x0, x1);
    }
    finish_scroll(&mut r, y + 10.0, ed.scroll);
    r
}

/// A button of the Map tab.
pub(super) struct Choice {
    pub hit: Hit,
    pub text: String,
    /// It is the one in use.
    pub chosen: bool,
    /// It opens a list.
    pub list: bool,
}

/// The maps to choose from, with their index in the table: the season's first and then the others by name. A map
/// that is known by the name of another before it is left out, unless it is the chosen one.
fn listed<'a>(table: &'a Table, chosen: &KnownMap) -> Vec<(usize, &'a KnownMap)> {
    let mut maps: Vec<_> = table.maps().iter().enumerate().collect();
    let season = table.season().len();
    maps[season..].sort_by_cached_key(|(_, map)| {
        // Some names start with the number of players: "(4)Nostalgic".
        let name = if map.aka.is_empty() { &map.title } else { &map.aka };
        name.trim_start_matches(|c: char| !c.is_alphabetic()).to_lowercase()
    });
    let mut names = HashSet::new();
    if table.map(chosen.id).is_some() {
        names.insert(map_title(chosen));
    }
    maps.retain(|(_, map)| map.id == chosen.id || names.insert(map_title(map)));
    maps
}

/// The map with the players, the buildings away from the main and the ways of a scout.
fn minimap(view: &PlanView, side: &BoFile, tint: u32) -> Minimap {
    let t = s::tr();
    let PlanView { game, own, enemy } = view;
    let terrain = Terrain::of_known(game.map());
    let worker = data::worker(side.race());
    let mut ways = Vec::new();
    let order: Vec<u8> = game.search(own.number, worker).map_or_else(Vec::new, |s| s.sightings.iter().map(|s| s.base).collect());
    let mut at = own.number;
    for &base in &order {
        if let Some(points) = game.path(at, base, worker) {
            ways.push(Way { points: points.to_vec(), color: tint, dashed: false });
        }
        at = base;
        if base == enemy.number {
            break;
        }
    }
    if order.first() != Some(&enemy.number)
        && let Some(points) = game.path(own.number, enemy.number, worker)
    {
        ways.push(Way { points: points.to_vec(), color: tint, dashed: true });
    }
    let caption = if terrain.pixels().is_empty() {
        Some(t.plan_no_ground)
    } else if ways.is_empty() {
        Some(t.map_no_ways)
    } else if ways.iter().all(|w| !w.dashed) {
        Some(t.plan_way_straight)
    } else {
        Some(t.plan_ways)
    };
    let buildings = Place::ALL
        .into_iter()
        // The main has too many to draw: they are in the list.
        .filter(|&place| place != Place::Main)
        .filter_map(|place| {
            let mut items = Vec::new();
            for step in side.steps.iter().filter(|s| s.carried_out() && s.place == Some(place)) {
                if !items.contains(&step.item) {
                    items.push(step.item);
                }
            }
            (!items.is_empty()).then(|| BuildingGroup { at: places::position(game.map(), own, enemy, place), items, color: tint })
        })
        .collect();
    let starts = vec![Marker { at: own.main, color: tint }, Marker { at: enemy.main, color: DANGER }];
    Minimap::on_known_map(Rc::new(terrain), starts, ways, buildings, caption)
}

/// What the measured times tell of the build order on the map.
fn lines(view: &PlanView, side: &BoFile, build: &PlayerBuild) -> Vec<MapLine> {
    let mut out = Vec::new();
    if let Some(relation) = view.game.relation(view.own.number, view.enemy.number) {
        out.push(MapLine::text(relation_text(relation)));
    }
    scouting(&mut out, view, build);
    attack(&mut out, view, build);
    buildings(&mut out, side);
    out
}

/// When each scout sees the enemy's main, in the fastest order and going straight.
fn scouting(out: &mut Vec<MapLine>, view: &PlanView, build: &PlayerBuild) {
    let t = s::tr();
    let PlanView { game, own, enemy } = view;
    let worker = data::worker(build.player.race);
    out.push(MapLine::new(t.plan_scouting.to_owned(), MapLineKind::Subheading));
    let straight = game.seen(own.number, enemy.number, worker);
    let search = game.search(own.number, worker);
    let mut scouts = build.events.iter().filter(|e| e.item == Item::Scout).take(MAX_SCOUTS).peekable();
    if scouts.peek().is_none() {
        out.push(MapLine::text(t.plan_no_scout));
        if let Some(frames) = straight {
            out.push(MapLine::text(fill(t.plan_scout_trip, &[&bo::clock(frames)])));
        }
        return;
    }
    for scout in scouts {
        let left = bo::clock(scout.frame);
        if let Some(search) = &search
            && search.sightings.len() > 1
        {
            let stops: Vec<String> =
                search.sightings.iter().map(|s| format!("{} ({})", clock(game, s.base), bo::clock(scout.frame + s.frames))).collect();
            out.push(MapLine::text(fill(t.plan_scout_order, &[&left, &stops.join(" → ")])));
        }
        out.push(MapLine::text(match straight {
            Some(frames) => fill(t.plan_scout_straight, &[&left, &bo::clock(scout.frame + frames)]),
            None => fill(t.plan_scout_no_time, &[&left]),
        }));
    }
}

/// When the first unit of each kind can be in the enemy's main.
fn attack(out: &mut Vec<MapLine>, view: &PlanView, build: &PlayerBuild) {
    let t = s::tr();
    let PlanView { game, own, enemy } = view;
    let worker = data::worker(build.player.race);
    let arrivals: Vec<String> = game
        .travels(Route::MainToMain, own.number, enemy.number)
        // The Overlord is a scout, and the first one is there from the start, with no step of its own.
        .filter(|trip| trip.unit != worker && trip.unit != UnitType::OVERLORD)
        .filter_map(|trip| {
            let first =
                build.events.iter().filter(|e| e.status == Status::Ok && e.item == Item::Unit(trip.unit)).map(|e| e.done_frame).min()?;
            let name = data::unit(trip.unit)?.name;
            Some(match Travel::arrived(trip) {
                Some(frames) => fill(t.plan_arrival, &[&name, &bo::clock(first), &bo::clock(first + frames)]),
                None => fill(t.plan_arrival_unknown, &[&name, &bo::clock(first)]),
            })
        })
        .collect();
    if arrivals.is_empty() {
        return;
    }
    out.push(MapLine::new(t.plan_attack.to_owned(), MapLineKind::Subheading));
    out.extend(arrivals.into_iter().map(MapLine::text));
    out.push(MapLine::text(t.plan_attack_note));
}

/// The buildings of each place, and how many have none.
fn buildings(out: &mut Vec<MapLine>, side: &BoFile) {
    let t = s::tr();
    let steps: Vec<_> = side.steps.iter().filter(|s| s.carried_out() && matches!(s.item, Item::Building(_))).collect();
    if steps.is_empty() {
        return;
    }
    out.push(MapLine::new(t.plan_buildings.to_owned(), MapLineKind::Subheading));
    for place in Place::ALL {
        let here: Vec<String> = steps
            .iter()
            .filter(|s| s.place == Some(place))
            .map(|s| format!("{} {}", bo::item_name(s.item, s.level), bo::clock(s.frame)))
            .collect();
        if !here.is_empty() {
            let more = here.len().saturating_sub(MAX_BUILDINGS);
            let more = if more > 0 { format!(" · +{more}") } else { String::new() };
            let shown = &here[..here.len().min(MAX_BUILDINGS)];
            out.push(MapLine::text(format!("{}: {}{more}", s::place_name(place), shown.join(" · "))));
        }
    }
    let without = steps.iter().filter(|s| s.place.is_none() && s.goes_somewhere()).count();
    if without > 0 {
        out.push(MapLine::new(fill(t.plan_no_place, &[&without]), MapLineKind::Caveat));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "BuildOrderStudio build-order 2
race = Zerg
map = KnockOut 1.4

[steps]
1:00 1429 9/9 Spawning Pool @at(main)
1:20 1905 9/9 Scouting
1:40 2381 9/9 Hatchery @at(natural)
2:00 2857 9/9 Zergling
2:10 3095 9/9 Extractor
3:20 4762 9/9 Lair
";

    fn plan(choice: &MapChoice) -> Plan {
        let file = BoFile::parse(TEXT).unwrap();
        let bo = file.to_build_order();
        Plan::new(choice.view(&file).unwrap(), &file, &bo.players[0], 0xff_00_00)
    }

    #[test]
    fn a_build_order_starts_on_the_map_it_names() {
        let plan = plan(&MapChoice::default());
        assert_eq!(plan.view.game.map().title, "KnockOut 1.4");
        assert_ne!(plan.view.own, plan.view.enemy);
        let dashed = plan.minimap.has_dashes();
        assert_eq!(plan.minimap.caption, Some(if dashed { s::tr().plan_ways } else { s::tr().plan_way_straight }));
    }

    #[test]
    fn arrivals_are_the_step_plus_the_trip() {
        let plan = plan(&MapChoice::default());
        let PlanView { game, own, enemy } = &plan.view;
        let seen = game.seen(own.number, enemy.number, UnitType::DRONE).unwrap();
        let scout = fill(s::tr().plan_scout_straight, &[&bo::clock(1905), &bo::clock(1905 + seen)]);
        assert!(plan.lines.iter().any(|l| l.text == scout), "{:#?}", plan.lines);
        let trip = game.travel(Route::MainToMain, own.number, enemy.number, UnitType::ZERGLING).unwrap();
        let done = 2857 + bo::build_time(Item::Unit(UnitType::ZERGLING), 0);
        let arrival = fill(s::tr().plan_arrival, &[&"Zergling", &bo::clock(done), &bo::clock(done + trip.arrived().unwrap())]);
        assert!(plan.lines.iter().any(|l| l.text == arrival), "{arrival}: {:#?}", plan.lines);
        // The Extractor has no place; the Lair needs none.
        assert_eq!(plan.lines.last().unwrap().text, fill(s::tr().plan_no_place, &[&1]));
    }

    #[test]
    fn choosing_the_other_player_s_base_swaps_them() {
        let file = BoFile::default();
        let mut choice = MapChoice::default();
        for index in 0..Table::builtin().maps().len() {
            choice.pick_map(index);
            let before = choice.view(&file).unwrap();
            choice.pick_own(&before, before.enemy.number);
            let after = choice.view(&file).unwrap();
            assert_eq!((after.own, after.enemy), (before.enemy, before.own));
            choice.pick_enemy(&after, after.own.number);
            let again = choice.view(&file).unwrap();
            assert_eq!((again.own, again.enemy), (before.own, before.enemy));
        }
    }
    #[test]
    fn the_list_starts_with_the_season_and_repeats_no_name() {
        let table = Table::builtin();
        for chosen in table.maps() {
            let maps = listed(table, chosen);
            assert!(maps.iter().any(|(_, map)| map.id == chosen.id));
            let names: HashSet<_> = maps.iter().map(|(_, map)| map_title(map)).collect();
            assert_eq!(names.len(), maps.len());
            assert!(maps.iter().all(|&(i, map)| table.maps()[i].id == map.id));
        }
        assert_eq!(listed(table, &table.maps()[0])[0].1.id, table.maps()[0].id);
    }
}

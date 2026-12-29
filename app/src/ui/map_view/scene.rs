//! What is on the map, at every moment.

use std::rc::Rc;

use maps::Terrain;
use replay::build_order::{Item, Site};
use replay::data;
use replay::header::Race;
use replay::ids::UnitType;
use replay::position::{Position, TILE_SIZE};

use super::camera::MapPoint;
use super::distances::Start;

/// A replay or a build order on its map.
pub(crate) struct Scene {
    pub terrain: Rc<Terrain>,
    /// The map's name.
    pub title: String,
    /// The players, in the order of the timeline.
    pub players: Vec<ScenePlayer>,
    /// The buildings, in the order they were started.
    pub buildings: Vec<Building>,
    /// The units, in the order they were started.
    pub units: Vec<Unit>,
    /// The steps of the timeline and the buildings the players start with, in time order.
    pub steps: Vec<Step>,
    pub trips: Vec<Trip>,
    /// The start locations whose distances are told: those of the players first, then the rest around the clock.
    pub starts: Vec<Start>,
    /// Only the map, without a game: it has no moments and nothing to choose.
    pub is_map_file: bool,
    /// The last moment, in frames.
    pub end: u32,
    /// Buildings of the timeline with no place to draw them in.
    pub placeless: usize,
    /// The replay with the places of the buildings, when it is not on this computer.
    pub missing_replay: Option<String>,
}

/// Something on the map: a player and an event of its timeline, or the building it starts with (no event).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Key {
    pub player: usize,
    pub event: Option<usize>,
}

/// A step of the timeline.
#[derive(Debug, Clone)]
pub(crate) struct Step {
    pub player: usize,
    pub event: Option<usize>,
    pub item: Item,
    pub level: u8,
    /// Its number in the timeline, from 1; 0 for the building a player starts with.
    pub number: u32,
    pub frame: u32,
    pub done: u32,
    /// When it was gone or cancelled.
    pub end: Option<u32>,
}

impl Step {
    pub(crate) fn key(&self) -> Key {
        Key { player: self.player, event: self.event }
    }
}

/// A unit where it goes when it is made. Where it went later is not known.
#[derive(Debug, Clone)]
pub(crate) struct Unit {
    pub player: usize,
    pub event: usize,
    pub kind: UnitType,
    pub at: Position,
    /// The frame it comes out.
    pub done: u32,
    /// `at` is a rally point, and not the side of its building.
    pub rallied: bool,
}

impl Unit {
    pub(crate) fn point(&self) -> MapPoint {
        MapPoint { x: self.at.x as f32, y: self.at.y as f32 }
    }
}

/// Units drawn as one: a single one, or all of a kind in a crowd.
#[derive(Debug, Clone)]
pub(crate) struct Troop {
    pub key: Key,
    pub kind: UnitType,
    pub at: MapPoint,
    pub count: usize,
}

/// Rally points closer than this, in pixels, are taken as the same meeting.
const SAME_MEETING: u32 = 96;
/// Room for each unit of a meeting, in pixels.
const UNIT_ROOM: f32 = 42.0;
/// Units of a meeting drawn one by one; more are drawn by kind, with how many there are.
const MAX_SINGLE: usize = 12;

/// Two ways this near each other, in pixels, are taken as the same.
const SAME_WAY: f32 = 8.0;

/// A player on the map.
pub(crate) struct ScenePlayer {
    pub name: String,
    pub color: u32,
    pub race: Race,
    pub start: Option<Position>,
}

/// A building on the map.
#[derive(Debug, Clone)]
pub(crate) struct Building {
    /// Index of its player.
    pub player: usize,
    pub site: Site,
    /// Only the part of the map it goes in is known, not the tile.
    pub approximate: bool,
}

/// The ground a building takes, in pixels of the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Footprint {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl Footprint {
    fn contains(&self, at: MapPoint) -> bool {
        at.x >= self.left && at.x < self.left + self.width && at.y >= self.top && at.y < self.top + self.height
    }

    pub(crate) fn center(&self) -> MapPoint {
        MapPoint { x: self.left + self.width / 2.0, y: self.top + self.height / 2.0 }
    }
}

impl Building {
    pub(crate) fn key(&self) -> Key {
        Key { player: self.player, event: self.site.event }
    }

    pub(crate) fn footprint(&self) -> Footprint {
        let corner = self.site.tile.corner();
        let size = size(self.site.building);
        Footprint { left: corner.x as f32, top: corner.y as f32, width: f32::from(size.0), height: f32::from(size.1) }
    }

    /// The tiles it takes: columns and rows.
    pub(crate) fn tiles(&self) -> (u16, u16) {
        let (width, height) = size(self.site.building);
        (width / TILE_SIZE as u16, height / TILE_SIZE as u16)
    }

    pub(crate) fn name(&self) -> &'static str {
        data::unit(self.site.building).map_or("?", |d| d.name)
    }
}

/// Width and height a building takes, in pixels.
pub(crate) fn size(building: UnitType) -> (u16, u16) {
    data::stats(building).map_or((0, 0), |s| s.place)
}

/// The way of a player's scout, from base to base.
pub(crate) struct Trip {
    pub player: usize,
    /// The step that sent it, an event of its timeline.
    pub event: usize,
    /// The worker sent.
    pub worker: UnitType,
    /// The frame it left.
    pub left: u32,
    pub legs: Vec<Leg>,
}

/// The way from a base to the next.
pub(crate) struct Leg {
    pub points: Vec<Position>,
    /// Frames it takes.
    pub frames: u32,
}

impl Leg {
    /// Its length, in pixels.
    pub(crate) fn length(&self) -> f32 {
        self.points.windows(2).map(|w| distance(w[0], w[1])).sum()
    }
}

/// The distance from a point to a straight stretch, in pixels.
fn from_segment(at: MapPoint, a: Position, b: Position) -> f32 {
    let (ax, ay) = (a.x as f32, a.y as f32);
    let (dx, dy) = (b.x as f32 - ax, b.y as f32 - ay);
    let along = ((at.x - ax) * dx + (at.y - ay) * dy) / (dx * dx + dy * dy).max(1.0);
    let along = along.clamp(0.0, 1.0);
    (at.x - ax - dx * along).hypot(at.y - ay - dy * along)
}

/// The distance between two points, in pixels.
pub(crate) fn distance(a: Position, b: Position) -> f32 {
    (a.x as f32 - b.x as f32).hypot(a.y as f32 - b.y as f32)
}

impl Trip {
    pub(crate) fn key(&self) -> Key {
        Key { player: self.player, event: Some(self.event) }
    }

    /// The place it gets to.
    pub(crate) fn end(&self) -> Option<Position> {
        self.legs.last()?.points.last().copied()
    }

    /// How near its way passes a point of the map, in pixels.
    pub(crate) fn distance_to(&self, at: MapPoint) -> f32 {
        let segments = self.legs.iter().flat_map(|leg| leg.points.windows(2));
        segments.map(|w| from_segment(at, w[0], w[1])).fold(f32::INFINITY, f32::min)
    }

    /// The frame it gets to the last base.
    pub(crate) fn arrival(&self) -> u32 {
        self.left + self.legs.iter().map(|l| l.frames).sum::<u32>()
    }

    /// What the scout has gone through at a frame: the points it passed, ending where it is. Empty before it
    /// leaves.
    pub(crate) fn travelled(&self, frame: u32) -> Vec<MapPoint> {
        let point = |p: Position| MapPoint { x: p.x as f32, y: p.y as f32 };
        let mut out = Vec::new();
        let Some(mut time) = frame.checked_sub(self.left) else { return out };
        for leg in &self.legs {
            if time >= leg.frames {
                out.extend(leg.points.iter().copied().map(point));
                time -= leg.frames;
                continue;
            }
            let mut left = leg.length() * time as f32 / leg.frames as f32;
            out.extend(leg.points.first().copied().map(point));
            for pair in leg.points.windows(2) {
                let (a, b) = (point(pair[0]), point(pair[1]));
                let length = distance(pair[0], pair[1]);
                if left < length {
                    out.push(MapPoint { x: a.x + (b.x - a.x) * left / length, y: a.y + (b.y - a.y) * left / length });
                    break;
                }
                out.push(b);
                left -= length;
            }
            break;
        }
        out
    }
}

impl Scene {
    /// The steps started by a frame, the last first.
    pub(crate) fn started(&self, frame: u32, visible: [bool; 8]) -> Vec<usize> {
        let shown = |s: &Step| s.frame <= frame && visible.get(s.player).copied().unwrap_or(true);
        (0..self.steps.len()).rev().filter(|&i| shown(&self.steps[i])).collect()
    }

    /// Whether a building is there at a frame, and its player is shown.
    pub(crate) fn is_shown(&self, building: usize, frame: u32, visible: [bool; 8]) -> bool {
        let b = &self.buildings[building];
        b.site.is_there(frame) && visible.get(b.player).copied().unwrap_or(true)
    }

    /// The building at a point of the map.
    pub(crate) fn building_at(&self, at: MapPoint, frame: u32, visible: [bool; 8]) -> Option<Key> {
        let shown = (0..self.buildings.len()).rev().filter(|&i| self.is_shown(i, frame, visible));
        shown.map(|i| &self.buildings[i]).find(|b| b.footprint().contains(at)).map(Building::key)
    }

    /// The units there are at a frame, side by side around the rally point they went to.
    pub(crate) fn troops(&self, frame: u32, visible: [bool; 8]) -> Vec<Troop> {
        let mut meetings: Vec<Vec<&Unit>> = Vec::new();
        for unit in self.units.iter().filter(|u| u.done <= frame && visible.get(u.player).copied().unwrap_or(true)) {
            let same = |m: &&mut Vec<&Unit>| m[0].player == unit.player && m[0].at.is_within(unit.at, SAME_MEETING);
            match meetings.iter_mut().find(same) {
                Some(meeting) => meeting.push(unit),
                None => meetings.push(vec![unit]),
            }
        }
        let mut out = Vec::new();
        for meeting in meetings {
            let mut groups: Vec<(&Unit, usize)> = Vec::new();
            for unit in &meeting {
                match groups.iter_mut().find(|(first, _)| meeting.len() > MAX_SINGLE && first.kind == unit.kind) {
                    Some((_, count)) => *count += 1,
                    None => groups.push((unit, 1)),
                }
            }
            let center = meeting[0].at;
            for ((unit, count), (x, y)) in groups.into_iter().zip(around()) {
                let at = MapPoint { x: center.x as f32 + x as f32 * UNIT_ROOM, y: center.y as f32 + y as f32 * UNIT_ROOM };
                out.push(Troop { key: Key { player: unit.player, event: Some(unit.event) }, kind: unit.kind, at, count });
            }
        }
        out
    }

    /// The scouts that have left by a frame, of the players shown.
    pub(crate) fn scouts(&self, frame: u32, visible: [bool; 8]) -> impl Iterator<Item = &Trip> {
        self.trips.iter().filter(move |t| t.left <= frame && visible.get(t.player).copied().unwrap_or(true))
    }

    /// Where a scout is seen at a frame. Once it arrives, where it goes next is not known: it is seen at the
    /// end of its way only while it is chosen.
    pub(crate) fn scout_place(trip: &Trip, frame: u32, chosen: Option<Key>) -> Option<MapPoint> {
        (frame < trip.arrival() || chosen == Some(trip.key())).then(|| trip.travelled(frame).last().copied()).flatten()
    }

    /// The scout whose way passes within `reach` pixels of a point: the nearest. Where several go the same
    /// way, the one after the chosen, so that each click gives the next.
    pub(crate) fn scout_near(&self, at: MapPoint, reach: f32, frame: u32, visible: [bool; 8], chosen: Option<Key>) -> Option<Key> {
        let near: Vec<(Key, f32)> =
            self.scouts(frame, visible).map(|t| (t.key(), t.distance_to(at))).filter(|&(_, d)| d <= reach).collect();
        let nearest = near.iter().map(|&(_, d)| d).fold(f32::INFINITY, f32::min);
        let same: Vec<Key> = near.into_iter().filter(|&(_, d)| d <= nearest + SAME_WAY).map(|(key, _)| key).collect();
        let next = same.iter().position(|&key| chosen == Some(key)).map_or(0, |at| (at + 1) % same.len());
        same.get(next).copied()
    }

    /// The way of the scout of a step.
    pub(crate) fn trip_of(&self, key: Key) -> Option<&Trip> {
        self.trips.iter().find(|t| t.key() == key)
    }

    /// The unit of an event.
    pub(crate) fn unit_of(&self, key: Key) -> Option<&Unit> {
        self.units.iter().find(|u| u.player == key.player && Some(u.event) == key.event)
    }

    /// The step of something on the map.
    pub(crate) fn step_of(&self, key: Key) -> Option<&Step> {
        self.steps.iter().find(|s| s.key() == key)
    }

    /// The building of a key; the site it has at `frame` when it moved.
    pub(crate) fn building_of(&self, key: Key, frame: u32) -> Option<&Building> {
        let mut its = self.buildings.iter().filter(|b| b.key() == key);
        its.clone().find(|b| b.site.is_there(frame)).or_else(|| its.next())
    }
}

/// Squares around the middle one, the nearest first.
fn around() -> impl Iterator<Item = (i32, i32)> {
    const REACH: i32 = 4;
    let mut squares: Vec<(i32, i32)> = (-REACH..=REACH).flat_map(|y| (-REACH..=REACH).map(move |x| (x, y))).collect();
    squares.sort_by_key(|&(x, y)| (x * x + y * y, y, x));
    squares.into_iter()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scout_goes_at_the_pace_of_each_leg() {
        let at = |x, y| Position { x, y };
        let legs = vec![
            Leg { points: vec![at(0, 0), at(100, 0), at(100, 100)], frames: 100 },
            Leg { points: vec![at(100, 100), at(300, 100)], frames: 50 },
        ];
        let trip = Trip { player: 0, event: 3, worker: UnitType::DRONE, left: 1000, legs };
        let head = |frame| trip.travelled(frame).last().copied();
        assert_eq!(head(999), None);
        assert_eq!(head(1025), Some(MapPoint { x: 50.0, y: 0.0 }));
        assert_eq!(head(1075), Some(MapPoint { x: 100.0, y: 50.0 }));
        assert_eq!(head(1125), Some(MapPoint { x: 200.0, y: 100.0 }));
        assert_eq!(trip.arrival(), 1150);
        assert_eq!(head(9000), Some(MapPoint { x: 300.0, y: 100.0 }));
        let near = trip.distance_to(MapPoint { x: 250.0, y: 104.0 });
        assert!((near - 4.0).abs() < 0.01, "{near}");
        // Once there, it is seen only while it is chosen.
        assert_eq!(Scene::scout_place(&trip, 1149, None), head(1149));
        assert_eq!(Scene::scout_place(&trip, 1150, None), None);
        assert_eq!(Scene::scout_place(&trip, 1150, Some(trip.key())), head(1150));
    }
}

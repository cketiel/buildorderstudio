//! The minimap: the map from above, where each player starts, the ways of the scouts and, for a build order
//! on a chosen map, its buildings.

use std::rc::Rc;

use maps::{Game, Terrain};
use replay::build_order::{BuildOrder, Item};
use replay::container::Sections;
use replay::data;
use replay::header::Race;
use replay::position::{Position, TILE_SIZE};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use crate::platform::gfx::{Painter, rect, rgba};
use crate::strings as s;
use crate::ui::theme::{BG, BORDER, SHADOW, WHITE};
use crate::ui::view::{lighter, pcolor};

/// Largest height of the picture, in pixels.
const MAX_HEIGHT: f32 = 340.0;
/// Width of a way, and of the shadow that keeps it readable on any ground.
const WAY_WIDTH: f32 = 1.8;
const WAY_SHADOW: f32 = 3.6;
/// Lengths of a dash and of the gap after it.
const DASH: f32 = 5.0;
const GAP: f32 = 4.0;
/// Radius of a start location.
const START_RADIUS: f32 = 4.5;
/// Side of a building's icon, and how many a place shows.
const ICON: f32 = 20.0;
const MAX_ICONS: usize = 4;

/// The map of a replay and where its players started, read once when the replay is opened.
#[derive(Debug)]
pub(crate) struct Overview {
    terrain: Rc<Terrain>,
    starts: Vec<PlayerStart>,
}

/// Where a player started.
#[derive(Debug)]
struct PlayerStart {
    /// Slot of the player in the replay's header.
    slot_index: u8,
    position: Position,
}

impl Overview {
    /// Reads the map of a replay; `None` when it cannot be drawn.
    pub(crate) fn of_replay(sections: &Sections) -> Option<Self> {
        let terrain = Terrain::of_chk(&sections.map)?;
        let header = replay::header::parse_header(sections).ok()?;
        let scouting = replay::build_order::scouting(&header, &sections.commands);
        let starts = header
            .players
            .iter()
            .zip(&scouting)
            .filter_map(|(player, scouting)| {
                Some(PlayerStart { slot_index: player.slot_index, position: terrain.start_near(scouting.base()?)? })
            })
            .collect();
        Some(Self { terrain: Rc::new(terrain), starts })
    }

    /// A map without a game on it.
    pub(crate) fn of_map(terrain: Terrain) -> Self {
        Self { terrain: Rc::new(terrain), starts: Vec::new() }
    }

    pub(crate) fn terrain(&self) -> Rc<Terrain> {
        Rc::clone(&self.terrain)
    }

    /// Where the player of a slot of the header started, if it is known.
    pub(crate) fn start_of(&self, slot_index: u8) -> Option<Position> {
        self.starts.iter().find(|s| s.slot_index == slot_index).map(|s| s.position)
    }
}

/// What the minimap shows, in the colours of the players.
pub(crate) struct Minimap {
    terrain: Rc<Terrain>,
    starts: Vec<Marker>,
    ways: Vec<Way>,
    buildings: Vec<BuildingGroup>,
    /// Text under the picture.
    pub caption: Option<&'static str>,
}

/// A start location with its player's colour.
pub(super) struct Marker {
    pub at: Position,
    pub color: u32,
}

/// The buildings of a place, one of each kind.
pub(super) struct BuildingGroup {
    pub at: Position,
    pub items: Vec<Item>,
    pub color: u32,
}

/// A way over the map.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Way {
    pub points: Vec<Position>,
    pub color: u32,
    /// The straight trip, and not the one the scout made.
    pub dashed: bool,
}

impl Minimap {
    /// The minimap of a replay; `game` is the replay on its map when the map is in the table.
    pub(crate) fn new(overview: &Overview, game: Option<&Game<'_>>, bo: &BuildOrder) -> Self {
        let starts = (0..bo.players.len())
            .filter_map(|i| {
                let slot = bo.players[i].player.slot_index;
                let start = overview.starts.iter().find(|s| s.slot_index == slot)?;
                Some(Marker { at: start.position, color: pcolor(bo, i) })
            })
            .collect();
        let ways = game.map_or_else(Vec::new, |g| scouting_ways(g, bo));
        let t = s::tr();
        let caption = match game {
            Some(_) if !ways.is_empty() => Some(t.map_ways),
            Some(g) if !has_ways(g) => Some(t.map_no_ways),
            _ => None,
        };
        Self { terrain: Rc::clone(&overview.terrain), starts, ways, buildings: Vec::new(), caption }
    }

    /// The minimap of a map of the table, with no replay.
    pub(super) fn on_known_map(
        terrain: Rc<Terrain>,
        starts: Vec<Marker>,
        ways: Vec<Way>,
        buildings: Vec<BuildingGroup>,
        caption: Option<&'static str>,
    ) -> Self {
        Self { terrain, starts, ways, buildings, caption }
    }

    /// Whether a straight way is drawn next to the scout's.
    #[cfg(test)]
    pub(super) fn has_dashes(&self) -> bool {
        self.ways.iter().any(|w| w.dashed)
    }

    /// The size of the picture in a panel of this width.
    pub(super) fn size(&self, width: f32) -> (f32, f32) {
        let (columns, rows) = (f32::from(self.terrain.width()), f32::from(self.terrain.height()));
        let scale = (width / columns).min(MAX_HEIGHT / rows);
        (columns * scale, rows * scale)
    }

    /// Draws the minimap in `r`.
    pub(super) fn paint(&self, p: &Painter<'_>, r: D2D_RECT_F) {
        let terrain = &self.terrain;
        if terrain.pixels().is_empty() {
            p.fill(r, rgba(BG, 1.0));
        } else {
            p.terrain(terrain, r);
        }
        p.stroke_round(r, 0.0, rgba(BORDER, 1.0), 1.0);
        let scale = (r.right - r.left) / (f32::from(terrain.width()) * TILE_SIZE as f32);
        let place = |at: Position| Point { x: r.left + at.x as f32 * scale, y: r.top + at.y as f32 * scale };
        // The shadows first, so that none covers another way.
        for (color, opacity, width) in [(Some(SHADOW), 0.55, WAY_SHADOW), (None, 1.0, WAY_WIDTH)] {
            for way in &self.ways {
                let points: Vec<Point> = way.points.iter().copied().map(place).collect();
                let strokes =
                    if way.dashed { dashes(&points) } else { points.windows(2).map(|w| Stroke { from: w[0], to: w[1] }).collect() };
                for Stroke { from, to } in strokes {
                    p.line(from.x, from.y, to.x, to.y, rgba(color.unwrap_or_else(|| lighter(way.color)), opacity), width);
                }
            }
        }
        for &start in terrain.starts() {
            let at = place(start);
            p.ring(at.x, at.y, START_RADIUS, rgba(WHITE, 0.7), 1.2);
        }
        for marker in &self.starts {
            let at = place(marker.at);
            p.circle(at.x, at.y, START_RADIUS + 1.5, rgba(SHADOW, 0.8));
            p.circle(at.x, at.y, START_RADIUS, rgba(marker.color, 1.0));
        }
        for group in &self.buildings {
            let shown = &group.items[..group.items.len().min(MAX_ICONS)];
            let half = ICON * shown.len() as f32 / 2.0;
            let at = place(group.at);
            // Whole inside the picture, however near its edge the place is.
            let x = at.x.clamp(r.left + half + 2.0, (r.right - half - 2.0).max(r.left + half + 2.0)) - half;
            let y = at.y.clamp(r.top + ICON / 2.0 + 2.0, r.bottom - ICON / 2.0 - 2.0) - ICON / 2.0;
            let back = rect(x - 1.0, y - 1.0, x + half * 2.0 + 1.0, y + ICON + 1.0);
            p.fill_round(back, 3.0, rgba(BG, 0.8));
            p.stroke_round(back, 3.0, rgba(lighter(group.color), 0.9), 1.0);
            for (i, &item) in shown.iter().enumerate() {
                let left = x + i as f32 * ICON;
                crate::ui::view::item_image(p, item, rect(left + 1.0, y + 1.0, left + ICON - 1.0, y + ICON - 1.0), group.color, 1.0);
            }
        }
    }
}

/// The way of each player's scouts from base to base, and the straight trip to the enemy in a 1v1.
fn scouting_ways(game: &Game<'_>, bo: &BuildOrder) -> Vec<Way> {
    let players: Vec<_> = (0..bo.players.len())
        .filter_map(|i| {
            let side = game.side(bo.players[i].player.slot_index)?;
            Some((side, side.base?, pcolor(bo, i)))
        })
        .collect();
    let mut out = Vec::new();
    for (k, &(side, base, color)) in players.iter().enumerate() {
        let worker = data::worker(side.race);
        let enemy = if players.len() == 2 { players.get(1 - k).map(|e| e.1) } else { None };
        for scout in &side.scouts {
            // What came after finding the enemy is no longer scouting.
            let upto = scout.visits.iter().position(|&v| Some(v) == enemy).map_or(scout.visits.len(), |at| at + 1);
            let mut at = base;
            for &visit in &scout.visits[..upto] {
                if let Some(points) = game.path(at, visit, worker) {
                    out.push(Way { points: points.to_vec(), color, dashed: false });
                }
                at = visit;
            }
        }
        let visits = side.scouts.first().map_or(&[][..], |s| s.visits.as_slice());
        if let Some(enemy) = enemy
            && visits.first() != Some(&enemy)
            && let Some(points) = game.path(base, enemy, worker)
        {
            out.push(Way { points: points.to_vec(), color, dashed: true });
        }
    }
    out
}

/// Whether the ways of the map were recorded.
pub(super) fn has_ways(game: &Game<'_>) -> bool {
    let bases = &game.map().bases;
    bases.iter().any(|a| bases.iter().any(|b| game.path(a.number, b.number, data::worker(Race::Terran)).is_some()))
}

/// A point of the window.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Point {
    x: f32,
    y: f32,
}

/// A straight piece of a way.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stroke {
    from: Point,
    to: Point,
}

/// The dashes of a way. They go on around its turns: starting again at each one would leave a way of many
/// short pieces without gaps.
fn dashes(points: &[Point]) -> Vec<Stroke> {
    let mut out = Vec::new();
    let mut drawing = true;
    let mut left = DASH;
    for piece in points.windows(2) {
        let (a, b) = (piece[0], piece[1]);
        let length = (b.x - a.x).hypot(b.y - a.y);
        let along = |d: f32| Point { x: a.x + (b.x - a.x) * d / length, y: a.y + (b.y - a.y) * d / length };
        let mut done = 0.0;
        while done < length {
            let step = left.min(length - done);
            if drawing {
                out.push(Stroke { from: along(done), to: along(done + step) });
            }
            done += step;
            left -= step;
            if left <= 0.0 {
                drawing = !drawing;
                left = if drawing { DASH } else { GAP };
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A replay of the test corpus; `None` when the corpus is not installed (see docs/CORPUS.md).
    fn corpus(name: &str) -> Option<Vec<u8>> {
        std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/corpus").join(name)).ok()
    }

    fn minimap(data: &[u8]) -> Minimap {
        let sections = replay::container::read_sections(data).unwrap();
        let game = Game::from_sections(&sections, maps::Table::builtin()).unwrap();
        Minimap::new(&Overview::of_replay(&sections).unwrap(), game.as_ref(), &replay::parse(data).unwrap())
    }

    #[test]
    fn dashes_go_on_around_a_turn() {
        let at = |x: f32, y: f32| Point { x, y };
        let strokes = dashes(&[at(0.0, 0.0), at(3.0, 0.0), at(3.0, 20.0)]);
        assert_eq!(strokes[0], Stroke { from: at(0.0, 0.0), to: at(3.0, 0.0) });
        assert_eq!(strokes[1], Stroke { from: at(3.0, 0.0), to: at(3.0, 2.0) });
        assert_eq!(strokes[2], Stroke { from: at(3.0, 6.0), to: at(3.0, 11.0) });
    }

    #[test]
    fn lighter_colours_keep_their_channels() {
        assert_eq!(lighter(0x00_00_ff), 0x55_55_ff);
        assert_eq!(lighter(0xff_ff_ff), 0xff_ff_ff);
    }

    #[test]
    fn repeated_points_draw_nothing() {
        let same = Point { x: 1.0, y: 1.0 };
        assert_eq!(dashes(&[same, same]), []);
    }

    #[test]
    fn a_known_map_shows_the_scouts() {
        let Some(data) = corpus("scr121_1v1_zvt_long_knockout.rep") else { return };
        let map = minimap(&data);
        assert_eq!(map.starts.len(), 2);
        // Both looked at another base first: two trips of the scout and the straight one, for each player.
        assert_eq!(map.ways.iter().filter(|w| w.dashed).count(), 2);
        assert_eq!(map.ways.iter().filter(|w| !w.dashed).count(), 4);
        assert_eq!(map.caption, Some(s::tr().map_ways));
    }

    #[test]
    fn an_unknown_map_is_still_drawn() {
        let Some(data) = corpus("legacy_ums_1v1_hunters_short.rep") else { return };
        let map = minimap(&data);
        assert_eq!((map.starts.len(), map.ways.len(), map.caption), (1, 0, None));
        let (width, height) = map.size(300.0);
        assert!(width <= 300.0 && height <= MAX_HEIGHT);
    }
}

//! What a map looks like from above: its size, its ground and where the resources and the start locations are.
//!
//! A map is read from its own `CHK`, so any replay shows its map, known or not. For the known maps whose file
//! was at hand, `data/ground.bin` keeps the same, to draw them without a replay.
//!
//! The colours of a small picture come from a table that ships with the program (`data/tile_colors.bin`): the
//! average colour of every tile of the eight tilesets, generated from the game's files by `sc-data`'s
//! `tile_colors` example. A large picture takes the tiles themselves ([`Terrain::tiles`]) and draws them with
//! the graphics of an installation.

use crate::MapId;
use crate::chk::sections;
use crate::pack::{self, Packed};
use crate::table::KnownMap;
use replay::ids::UnitType;
use replay::position::{Position, TILE_SIZE};
use std::sync::OnceLock;

/// A colour: red, green and blue.
pub type Rgb = [u8; 3];

/// Colours of the resources, bright enough to stand out on every tileset.
const MINERALS: Rgb = [90, 200, 255];
const GEYSER_COLOR: Rgb = [60, 230, 120];

/// Largest side of a map, in tiles (FMT-CHK-011).
const MAX_SIDE: u16 = 256;

/// `units.dat` entries placed on a map that a picture shows.
const MINERAL_FIELDS: std::ops::RangeInclusive<u16> = 176..=178;
const VESPENE_GEYSER: u16 = 188;
/// The geyser, as a unit of the map.
pub const GEYSER: UnitType = UnitType::new(VESPENE_GEYSER);
const START_LOCATION: u16 = 214;

/// Bytes of a `UNIT` record (FMT-CHK-016).
const UNIT_RECORD: usize = 36;

/// Bytes of a unit of a kept map: its kind and its position.
const KEPT_UNIT: usize = 6;

/// Tiles of a tile group (FMT-CHK-015a).
const GROUP_TILES: usize = 16;
/// Tilesets of the game.
const TILESETS: usize = 8;

/// Buildings and resources a map can have of its own, and the player they belong to: none.
const NEUTRAL_KINDS: std::ops::RangeInclusive<u16> = 106..=201;
const NEUTRAL_OWNER: u8 = 11;

/// A mineral field, a geyser or a building nobody owns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Neutral {
    /// What it is.
    pub kind: UnitType,
    /// Its middle.
    pub position: Position,
}

/// The tilesets, in the order of the `ERA ` section.
const TILESET_NAMES: [&str; TILESETS] =
    ["Badlands", "Space Platform", "Installation", "Ashworld", "Jungle World", "Desert", "Ice World", "Twilight"];

/// A map seen from above.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terrain {
    id: MapId,
    width: u16,
    height: u16,
    tileset: u8,
    tiles: Vec<u16>,
    pixels: Vec<Rgb>,
    neutrals: Vec<Neutral>,
    starts: Vec<Position>,
}

impl Terrain {
    /// Reads a map's `CHK`; `None` when it has no valid size.
    pub fn of_chk(chk: &[u8]) -> Option<Terrain> {
        let mut size = None;
        let mut tileset = 0;
        let mut tiles: Vec<u8> = Vec::new();
        let mut units: Vec<PlacedUnit> = Vec::new();
        for section in sections(chk) {
            match section.name {
                b"DIM " => size = section.data.first_chunk::<4>().map(|d| (u16_at(d, 0), u16_at(d, 2))).or(size),
                b"ERA " => tileset = section.data.first_chunk::<2>().map_or(tileset, |d| usize::from(u16::from_le_bytes(*d))),
                // Repeated sections lie over each other (FMT-CHK-003a).
                b"MTXM" => {
                    let over = section.data.len().min(tiles.len());
                    tiles[..over].copy_from_slice(&section.data[..over]);
                    tiles.extend_from_slice(&section.data[over..]);
                }
                b"UNIT" => units.extend(section.data.as_chunks::<UNIT_RECORD>().0.iter().map(PlacedUnit::read)),
                _ => {}
            }
        }
        let (width, height) = size.filter(|&(w, h)| (1..=MAX_SIDE).contains(&w) && (1..=MAX_SIDE).contains(&h))?;
        // A short section is completed with zeros (FMT-CHK-015b).
        tiles.resize(usize::from(width) * usize::from(height) * 2, 0);
        let tiles = tiles.as_chunks::<2>().0.iter().map(|t| u16::from_le_bytes(*t)).collect();
        let starts = units.iter().filter(|u| u.kind == START_LOCATION).map(|u| u.position).collect();
        let is_resource = |kind: u16| kind == VESPENE_GEYSER || MINERAL_FIELDS.contains(&kind);
        let neutrals = units
            .iter()
            .filter(|u| is_resource(u.kind) || (u.owner == NEUTRAL_OWNER && NEUTRAL_KINDS.contains(&u.kind)))
            .map(|u| Neutral { kind: UnitType::new(u.kind), position: u.position })
            .collect();
        let tileset = u8::try_from(tileset % TILESETS).unwrap_or_default();
        Some(Terrain { id: MapId::of_chk(chk), width, height, tileset, tiles, pixels: Vec::new(), neutrals, starts }.painted())
    }

    /// A map of the table, without a replay of it. Its ground is known only for some maps: for the others
    /// [`Self::pixels`] and [`Self::tiles`] are empty.
    pub fn of_known(map: &KnownMap) -> Terrain {
        let starts = map.bases.iter().map(|b| b.main).collect();
        match grounds().iter().find(|g| g.packed.id == map.id).and_then(Ground::terrain) {
            Some(terrain) => Terrain { starts, ..terrain.clone() },
            None => Terrain {
                id: map.id,
                width: map.width,
                height: map.height,
                tileset: 0,
                tiles: Vec::new(),
                pixels: Vec::new(),
                neutrals: Vec::new(),
                starts,
            },
        }
    }

    /// The map as bytes, to keep it: [`Self::from_bytes`] reads them.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = self.id.to_bytes().to_vec();
        out.extend(self.width.to_le_bytes());
        out.extend(self.height.to_le_bytes());
        out.push(self.tileset);
        out.extend(self.tiles.iter().flat_map(|t| t.to_le_bytes()));
        let starts = self.starts.iter().map(|&position| Neutral { kind: UnitType::new(START_LOCATION), position });
        let units: Vec<Neutral> = self.neutrals.iter().copied().chain(starts).collect();
        out.extend(u16::try_from(units.len()).unwrap_or(u16::MAX).to_le_bytes());
        for unit in units.iter().take(u16::MAX.into()) {
            // Every position comes from 16 bits.
            let short = |v: u32| u16::try_from(v).unwrap_or(u16::MAX);
            for value in [unit.kind.raw(), short(unit.position.x), short(unit.position.y)] {
                out.extend(value.to_le_bytes());
            }
        }
        out
    }

    /// Reads a map kept by [`Self::to_bytes`]; `None` if it is damaged.
    pub fn from_bytes(bytes: &[u8]) -> Option<Terrain> {
        let (id, rest) = bytes.split_first_chunk::<8>()?;
        let (head, rest) = rest.split_first_chunk::<5>()?;
        let (width, height, tileset) = (u16_at(head, 0), u16_at(head, 2), head[4]);
        if ![width, height].iter().all(|side| (1..=MAX_SIDE).contains(side)) || usize::from(tileset) >= TILESETS {
            return None;
        }
        let (tiles, rest) = rest.split_at_checked(usize::from(width) * usize::from(height) * 2)?;
        let tiles = tiles.as_chunks::<2>().0.iter().map(|t| u16::from_le_bytes(*t)).collect();
        let (count, rest) = rest.split_first_chunk::<2>()?;
        let units = Some(rest).filter(|r| r.len() == usize::from(u16::from_le_bytes(*count)) * KEPT_UNIT)?;
        let units = units
            .as_chunks::<KEPT_UNIT>()
            .0
            .iter()
            .map(|u| Neutral { kind: UnitType::new(u16_at(u, 0)), position: Position { x: u16_at(u, 2).into(), y: u16_at(u, 4).into() } });
        let (starts, neutrals): (Vec<Neutral>, Vec<Neutral>) = units.partition(|u| u.kind.raw() == START_LOCATION);
        let starts = starts.into_iter().map(|s| s.position).collect();
        let terrain = Terrain { id: MapId::from_bytes(*id), width, height, tileset, tiles, pixels: Vec::new(), neutrals, starts };
        Some(terrain.painted())
    }

    /// Works out the small picture from the tiles and the resources.
    fn painted(mut self) -> Terrain {
        let colors = tilesets().get(usize::from(self.tileset)).map_or(&[][..], Vec::as_slice);
        self.pixels = self.tiles.iter().map(|&t| colors.get(usize::from(t)).copied().unwrap_or_default()).collect();
        for i in 0..self.neutrals.len() {
            let Neutral { kind, position } = self.neutrals[i];
            if kind.raw() == VESPENE_GEYSER {
                self.paint(position, 4, 2, GEYSER_COLOR);
            } else if MINERAL_FIELDS.contains(&kind.raw()) {
                self.paint(position, 2, 1, MINERALS);
            }
        }
        self
    }

    /// The map's fingerprint.
    pub fn id(&self) -> MapId {
        self.id
    }

    /// Width in tiles.
    pub fn width(&self) -> u16 {
        self.width
    }

    /// Height in tiles.
    pub fn height(&self) -> u16 {
        self.height
    }

    /// One colour a tile, row by row from the top, with the resources painted over the ground; empty when the
    /// ground is not known (see [`Self::of_known`]).
    pub fn pixels(&self) -> &[Rgb] {
        &self.pixels
    }

    /// Number of the tileset in the `ERA ` section of a map (0 to 7).
    pub fn tileset(&self) -> u8 {
        self.tileset
    }

    /// Name of the tileset, as the game's own map editor calls it.
    pub fn tileset_name(&self) -> &'static str {
        TILESET_NAMES.get(usize::from(self.tileset)).copied().unwrap_or_default()
    }

    /// The tiles, row by row from the top, by their number in the tileset; empty when the ground is not known.
    pub fn tiles(&self) -> &[u16] {
        &self.tiles
    }

    /// The mineral fields, the geysers and the buildings of the map itself.
    pub fn neutrals(&self) -> &[Neutral] {
        &self.neutrals
    }

    /// The centres of the start locations.
    pub fn starts(&self) -> &[Position] {
        &self.starts
    }

    /// The start location nearest a position.
    pub fn start_near(&self, at: Position) -> Option<Position> {
        self.starts.iter().copied().min_by_key(|s| s.distance_squared(at))
    }

    /// The hour of a position on a clock face seen from the centre of the map (1 to 12), as players name the
    /// start locations. Halfway between two hours it leans to 12 or 6: the four corners are 1, 5, 7 and 11.
    pub fn clock(&self, at: Position) -> u8 {
        let half = |tiles: u16| f64::from(u32::from(tiles) * TILE_SIZE) / 2.0;
        let (dx, dy) = (f64::from(at.x) - half(self.width), half(self.height) - f64::from(at.y));
        let hours = dx.atan2(dy).to_degrees().rem_euclid(360.0) / 30.0;
        let is_halfway = (hours.fract() - 0.5).abs() < 0.2;
        let goes_down = (0.0..3.0).contains(&hours) || (6.0..9.0).contains(&hours);
        let hour = match (is_halfway, goes_down) {
            (true, true) => hours.floor(),
            (true, false) => hours.ceil(),
            (false, _) => hours.round(),
        };
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a value from 0 to 12")]
        let hour = hour as u8 % 12;
        if hour == 0 { 12 } else { hour }
    }

    /// Paints the tiles something of this size covers, from its centre.
    fn paint(&mut self, center: Position, columns: u32, rows: u32, color: Rgb) {
        let first = |at: u32, tiles: u32| (at + TILE_SIZE / 2).saturating_sub(tiles * TILE_SIZE / 2) / TILE_SIZE;
        let (left, top) = (first(center.x, columns), first(center.y, rows));
        for y in top..(top + rows).min(self.height.into()) {
            for x in left..(left + columns).min(self.width.into()) {
                self.pixels[y as usize * usize::from(self.width) + x as usize] = color;
            }
        }
    }
}

/// A record of the `UNIT` section (FMT-CHK-016).
struct PlacedUnit {
    kind: u16,
    owner: u8,
    position: Position,
}

impl PlacedUnit {
    fn read(record: &[u8; UNIT_RECORD]) -> PlacedUnit {
        PlacedUnit {
            kind: u16_at(record, 8),
            owner: record[16],
            position: Position { x: u16_at(record, 4).into(), y: u16_at(record, 6).into() },
        }
    }
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

/// The colours of the eight tilesets, in the order of the `ERA ` section, by `MTXM` value.
fn tilesets() -> &'static [Vec<Rgb>] {
    static COLORS: OnceLock<Vec<Vec<Rgb>>> = OnceLock::new();
    COLORS.get_or_init(|| read_tilesets(include_bytes!("../data/tile_colors.bin")).unwrap_or_default())
}

/// Reads the table: for each tileset the number of groups (`u16`), then 16 colours a group.
fn read_tilesets(packed: &[u8]) -> Option<Vec<Vec<Rgb>>> {
    let data = miniz_oxide::inflate::decompress_to_vec(packed).ok()?;
    let mut rest = data.as_slice();
    let mut out = Vec::new();
    while let Some((groups, after)) = rest.split_first_chunk::<2>() {
        let (colors, after) = after.split_at_checked(usize::from(u16::from_le_bytes(*groups)) * GROUP_TILES * 3)?;
        out.push(colors.as_chunks::<3>().0.to_vec());
        rest = after;
    }
    Some(out)
}

/// The ground of a known map that ships with the program.
struct Ground {
    packed: Packed<'static>,
    terrain: OnceLock<Option<Terrain>>,
}

impl Ground {
    /// The map; unpacked the first time.
    fn terrain(&self) -> Option<&Terrain> {
        self.terrain.get_or_init(|| Terrain::from_bytes(&self.packed.unpack()?)).as_ref()
    }
}

fn grounds() -> &'static [Ground] {
    static GROUNDS: OnceLock<Vec<Ground>> = OnceLock::new();
    GROUNDS.get_or_init(|| {
        let packed = pack::entries(include_bytes!("../data/ground.bin")).unwrap_or_default();
        packed.into_iter().map(|packed| Ground { packed, terrain: OnceLock::new() }).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_maps_have_their_ground_or_none() {
        assert_ne!(grounds().len(), 0);
        let maps = crate::Table::builtin().maps();
        for ground in grounds() {
            let terrain = ground.terrain().expect("undamaged");
            assert!(maps.iter().any(|m| m.id == terrain.id), "the ground of a map not in the table");
            assert_eq!((terrain.id, Terrain::from_bytes(&terrain.to_bytes()).as_ref()), (ground.packed.id, Some(terrain)));
        }
        for map in maps {
            let terrain = Terrain::of_known(map);
            let tiles = usize::from(map.width) * usize::from(map.height);
            assert!([0, tiles].contains(&terrain.pixels().len()), "{}", map.title);
            assert_eq!(terrain.tiles().len(), terrain.pixels().len());
            assert_eq!(terrain.starts().len(), map.bases.len());
            for base in &map.bases {
                assert_eq!(terrain.clock(base.main), base.clock, "{}", map.title);
            }
        }
    }

    fn section(name: &[u8], data: &[u8]) -> Vec<u8> {
        [name, &u32::try_from(data.len()).unwrap().to_le_bytes(), data].concat()
    }

    fn unit(kind: u16, x: u16, y: u16) -> Vec<u8> {
        let mut record = vec![0; UNIT_RECORD];
        record[4..6].copy_from_slice(&x.to_le_bytes());
        record[6..8].copy_from_slice(&y.to_le_bytes());
        record[8..10].copy_from_slice(&kind.to_le_bytes());
        record
    }

    #[test]
    fn the_table_has_the_eight_tilesets() {
        assert_eq!(tilesets().len(), 8);
        assert!(tilesets().iter().all(|t| t.len() > 1000 * GROUP_TILES && t.iter().any(|&c| c != [0; 3])));
    }

    #[test]
    fn repeated_terrain_lies_over_the_first() {
        let size = section(b"DIM ", &[2, 0, 2, 0]);
        let jungle = section(b"ERA ", &[4, 0]);
        let whole = section(b"MTXM", &[0x20, 0, 0x21, 0, 0x22, 0, 0x23, 0]);
        let start = section(b"MTXM", &[0x40, 0]);
        let terrain = Terrain::of_chk(&[size, jungle, whole, start].concat()).unwrap();
        let colors = &tilesets()[4];
        assert_eq!(terrain.pixels(), [colors[0x40], colors[0x21], colors[0x22], colors[0x23]]);
    }

    #[test]
    fn resources_are_painted_and_starts_kept() {
        let units = [unit(176, 64, 16), unit(214, 80, 80)].concat();
        let terrain = Terrain::of_chk(&[section(b"DIM ", &[4, 0, 4, 0]), section(b"UNIT", &units)].concat()).unwrap();
        let painted: Vec<usize> = (0..16).filter(|&i| terrain.pixels()[i] == MINERALS).collect();
        assert_eq!(painted, [1, 2], "a mineral field covers two tiles");
        assert_eq!(terrain.start_near(Position { x: 0, y: 0 }), Some(Position { x: 80, y: 80 }));
        assert_eq!(terrain.neutrals(), [Neutral { kind: UnitType::new(176), position: Position { x: 64, y: 16 } }]);
        let bytes = terrain.to_bytes();
        assert_eq!(Terrain::from_bytes(&bytes), Some(terrain));
        assert!((0..bytes.len()).all(|end| Terrain::from_bytes(&bytes[..end]).is_none()), "cut short");
    }

    #[test]
    fn a_damaged_map_gives_nothing_or_a_blank_one() {
        assert_eq!(Terrain::of_chk(b""), None);
        assert_eq!(Terrain::of_chk(&section(b"DIM ", &[0, 0, 4, 0])), None);
        assert_eq!(Terrain::of_chk(&section(b"DIM ", &[255, 255, 255, 255])), None);
        let edge = [section(b"DIM ", &[1, 0, 1, 0]), section(b"ERA ", &[255, 255]), section(b"UNIT", &unit(188, 65535, 65535))].concat();
        assert_eq!(Terrain::of_chk(&edge).unwrap().pixels().len(), 1);
    }
}

//! What a map looks like from above: its size, its ground and where the resources and the start locations are.
//!
//! The colours come from a table that ships with the program (`data/tile_colors.bin`): the average colour of
//! every tile of the eight tilesets, generated from the game's files by `sc-data`'s `tile_colors` example. A
//! map is drawn from its own `CHK`, so any replay has a picture, on a known map or not. For the known maps
//! whose file was at hand, `data/pictures.bin` keeps that picture, to draw them without a replay.

use crate::MapId;
use crate::chk::sections;
use crate::table::KnownMap;
use replay::position::{Position, TILE_SIZE};
use std::sync::OnceLock;

/// A colour: red, green and blue.
pub type Rgb = [u8; 3];

/// Colours of the resources, bright enough to stand out on every tileset.
const MINERALS: Rgb = [90, 200, 255];
const GEYSER: Rgb = [60, 230, 120];

/// Largest side of a map, in tiles (FMT-CHK-011).
const MAX_SIDE: u16 = 256;

/// `units.dat` entries placed on a map that a picture shows.
const MINERAL_FIELDS: std::ops::RangeInclusive<u16> = 176..=178;
const VESPENE_GEYSER: u16 = 188;
const START_LOCATION: u16 = 214;

/// Bytes of a `UNIT` record (FMT-CHK-016).
const UNIT_RECORD: usize = 36;

/// Tiles of a tile group (FMT-CHK-015a).
const GROUP_TILES: usize = 16;

/// A map seen from above.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terrain {
    id: MapId,
    width: u16,
    height: u16,
    pixels: Vec<Rgb>,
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
        let colors = tilesets().get(tileset % 8)?;
        let count = usize::from(width) * usize::from(height);
        // A short section is completed with zeros (FMT-CHK-015b).
        tiles.resize(count * 2, 0);
        let pixels =
            tiles.as_chunks::<2>().0.iter().map(|t| colors.get(usize::from(u16::from_le_bytes(*t))).copied().unwrap_or_default()).collect();
        let mut terrain = Terrain { id: MapId::of_chk(chk), width, height, pixels, starts: Vec::new() };
        for unit in units {
            match unit.kind {
                START_LOCATION => terrain.starts.push(unit.position),
                VESPENE_GEYSER => terrain.paint(unit.position, 4, 2, GEYSER),
                kind if MINERAL_FIELDS.contains(&kind) => terrain.paint(unit.position, 2, 1, MINERALS),
                _ => {}
            }
        }
        Some(terrain)
    }

    /// A map of the table, without a replay of it. Its ground is known only for some maps: for the others
    /// [`Self::pixels`] is empty.
    pub fn of_known(map: &KnownMap) -> Terrain {
        let pixels = pictures().iter().find(|p| p.id == map.id).map(|p| p.pixels.clone()).unwrap_or_default();
        let starts = map.bases.iter().map(|b| b.main).collect();
        Terrain { id: map.id, width: map.width, height: map.height, pixels, starts }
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

    /// The centres of the start locations.
    pub fn starts(&self) -> &[Position] {
        &self.starts
    }

    /// The start location nearest a position.
    pub fn start_near(&self, at: Position) -> Option<Position> {
        self.starts.iter().copied().min_by_key(|s| s.distance_squared(at))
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
    position: Position,
}

impl PlacedUnit {
    fn read(record: &[u8; UNIT_RECORD]) -> PlacedUnit {
        PlacedUnit { kind: u16_at(record, 8), position: Position { x: u16_at(record, 4).into(), y: u16_at(record, 6).into() } }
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

/// The picture of a known map.
struct Picture {
    id: MapId,
    pixels: Vec<Rgb>,
}

/// The pictures that ship with the program.
fn pictures() -> &'static [Picture] {
    static PICTURES: OnceLock<Vec<Picture>> = OnceLock::new();
    PICTURES.get_or_init(|| read_pictures(include_bytes!("../data/pictures.bin")).unwrap_or_default())
}

/// Reads the pictures: for each map its fingerprint (8 bytes), its width and height in tiles (`u16`), then a
/// colour a tile.
fn read_pictures(packed: &[u8]) -> Option<Vec<Picture>> {
    let data = miniz_oxide::inflate::decompress_to_vec(packed).ok()?;
    let mut rest = data.as_slice();
    let mut out = Vec::new();
    while let Some((id, after)) = rest.split_first_chunk::<8>() {
        let (size, after) = after.split_first_chunk::<4>()?;
        let tiles = usize::from(u16_at(size, 0)) * usize::from(u16_at(size, 2));
        let (pixels, after) = after.split_at_checked(tiles * 3)?;
        out.push(Picture { id: MapId::from_bytes(*id), pixels: pixels.as_chunks::<3>().0.to_vec() });
        rest = after;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_maps_have_a_picture_of_their_size_or_none() {
        assert_ne!(pictures().len(), 0);
        let maps = crate::Table::builtin().maps();
        for picture in pictures() {
            assert!(maps.iter().any(|m| m.id == picture.id), "a picture of a map not in the table");
        }
        for map in maps {
            let terrain = Terrain::of_known(map);
            let tiles = usize::from(map.width) * usize::from(map.height);
            assert!([0, tiles].contains(&terrain.pixels().len()), "{}", map.title);
            assert_eq!(terrain.starts().len(), map.bases.len());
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

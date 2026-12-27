//! The map a replay was played on: its size, resources and start locations (docs/engine/formats/chk.md).

use replay::ids::UnitType;
use replay::position::Position;

/// A mineral field or geyser placed on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resource {
    /// One of the three mineral fields, or a Vespene Geyser.
    pub kind: UnitType,
    /// Its centre.
    pub position: Position,
    /// Minerals or gas it holds.
    pub amount: u32,
    /// Position among the units the map creates at load ([`Map::preplaced`]).
    pub order: usize,
}

impl Resource {
    /// Whether it is a mineral field, and not a geyser.
    pub fn is_minerals(&self) -> bool {
        is_mineral_field(self.kind)
    }
}

/// Where a player starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartLocation {
    /// Player slot it belongs to.
    pub slot: u8,
    /// Its centre.
    pub position: Position,
}

/// What the engine uses of a map.
#[derive(Debug, Clone, Default)]
pub struct Map {
    /// Width in tiles (FMT-CHK-011).
    pub width: u16,
    /// Height in tiles (FMT-CHK-011).
    pub height: u16,
    /// Mineral fields and geysers, in the order of the map.
    pub resources: Vec<Resource>,
    /// Start locations.
    pub starts: Vec<StartLocation>,
    /// Units the map creates at load, before the players' starting units: `THG2` records that are units and
    /// `UNIT` records other than start locations (MDL-WLD-022).
    pub preplaced: usize,
}

const VESPENE_GEYSER: UnitType = UnitType::new(188);
const START_LOCATION: UnitType = UnitType::new(214);
/// `THG2` flag of a record that is a sprite, not a unit (FMT-CHK-017).
const THG2_SPRITE: u16 = 1 << 12;
/// Bytes of a record of `UNIT` and of `THG2`.
const UNIT_RECORD: usize = 36;
const THG2_RECORD: usize = 10;

fn is_mineral_field(kind: UnitType) -> bool {
    matches!(kind.raw(), 176..=178)
}

/// A section of a CHK.
struct Section<'a> {
    name: &'a [u8],
    data: &'a [u8],
}

/// Sections of a CHK (FMT-CHK-001). A section that runs past the end is cut short.
fn sections(chk: &[u8]) -> Vec<Section<'_>> {
    let mut sections = Vec::new();
    let mut rest = chk;
    while let Some((name, after)) = rest.split_at_checked(4)
        && let Some((length, after)) = after.split_first_chunk()
    {
        let length = i32::from_le_bytes(*length);
        rest = after;
        // A negative length is an empty section.
        if let Ok(length) = usize::try_from(length) {
            let (data, after) = rest.split_at(length.min(rest.len()));
            sections.push(Section { name, data });
            rest = after;
        }
    }
    sections
}

impl Map {
    /// Reads the parts of a CHK the engine uses.
    pub fn parse(chk: &[u8]) -> Map {
        let mut map = Map::default();
        let mut thg2_units = 0;
        for section in sections(chk) {
            match section.name {
                b"DIM " => {
                    if let Some(size) = section.data.first_chunk::<4>() {
                        map.width = u16::from_le_bytes([size[0], size[1]]);
                        map.height = u16::from_le_bytes([size[2], size[3]]);
                    }
                }
                b"UNIT" => map.read_units(section.data),
                b"THG2" => {
                    let records = section.data.as_chunks::<THG2_RECORD>().0;
                    thg2_units += records.iter().filter(|r| u16::from_le_bytes([r[8], r[9]]) & THG2_SPRITE == 0).count();
                }
                _ => {}
            }
        }
        // `THG2` units are created before `UNIT` ones, wherever the sections stand (MDL-WLD-022).
        map.preplaced += thg2_units;
        for resource in &mut map.resources {
            resource.order += thg2_units;
        }
        map
    }

    fn read_units(&mut self, data: &[u8]) {
        let mut order = 0;
        for record in data.as_chunks::<UNIT_RECORD>().0 {
            let u16_at = |i: usize| u16::from_le_bytes([record[i], record[i + 1]]);
            let position = Position { x: u16_at(4).into(), y: u16_at(6).into() };
            let kind = UnitType::new(u16_at(8));
            if kind == START_LOCATION {
                self.starts.push(StartLocation { slot: record[16], position });
                continue;
            }
            if is_mineral_field(kind) || kind == VESPENE_GEYSER {
                let amount = u32::from_le_bytes([record[20], record[21], record[22], record[23]]);
                self.resources.push(Resource { kind, position, amount, order });
            }
            order += 1;
        }
        self.preplaced += order;
    }

    /// The start location of a player slot.
    pub fn start_of(&self, slot: u8) -> Option<Position> {
        self.starts.iter().find(|s| s.slot == slot).map(|s| s.position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(name: &[u8], data: &[u8]) -> Vec<u8> {
        [name, &i32::try_from(data.len()).unwrap().to_le_bytes(), data].concat()
    }

    fn unit(kind: u16, x: u16, y: u16, owner: u8) -> Vec<u8> {
        let mut record = vec![0; UNIT_RECORD];
        record[4..6].copy_from_slice(&x.to_le_bytes());
        record[6..8].copy_from_slice(&y.to_le_bytes());
        record[8..10].copy_from_slice(&kind.to_le_bytes());
        record[16] = owner;
        record[20..24].copy_from_slice(&1500u32.to_le_bytes());
        record
    }

    #[test]
    fn counts_the_units_of_the_decoration_before_the_resources() {
        let units = [unit(214, 64, 96, 3), unit(176, 320, 16, 11), unit(188, 10, 20, 11)].concat();
        let mut sprite = [0; THG2_RECORD];
        sprite[9] = 0x10;
        let decoration = [sprite, [0; THG2_RECORD]].concat();
        let chk = [section(b"DIM ", &[64, 0, 96, 0]), section(b"UNIT", &units), section(b"THG2", &decoration)].concat();
        let map = Map::parse(&chk);
        assert_eq!((map.width, map.height, map.preplaced), (64, 96, 3));
        assert_eq!(map.start_of(3), Some(Position { x: 64, y: 96 }));
        assert_eq!(map.resources.iter().map(|r| (r.is_minerals(), r.order)).collect::<Vec<_>>(), [(true, 1), (false, 2)]);
    }

    #[test]
    fn a_damaged_map_does_not_panic() {
        assert_eq!(Map::parse(b"DIM \xff\xff\xff\xff").width, 0);
        assert_eq!(Map::parse(b"DIM \x04\x00\x00\x00\x01").width, 0);
        assert_eq!(Map::parse(b"DI").width, 0);
    }
}

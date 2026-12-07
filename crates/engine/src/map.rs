//! The map a replay was played on: its size, resources and start locations (docs/engine/formats/chk.md).

/// A mineral field or geyser placed on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resource {
    /// Unit type: 176 to 178 mineral fields, 188 Vespene Geyser.
    pub kind: u16,
    /// Centre, in pixels.
    pub x: u16,
    pub y: u16,
    pub amount: u32,
    /// Position among the units the map creates at load ([`Map::preplaced`]).
    pub order: u32,
}

impl Resource {
    pub fn is_minerals(&self) -> bool {
        matches!(self.kind, 176..=178)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Map {
    /// Size in tiles (FMT-CHK-011).
    pub width: u16,
    pub height: u16,
    pub resources: Vec<Resource>,
    /// Start locations: owner slot and centre, in pixels.
    pub starts: Vec<(u8, u16, u16)>,
    /// Units the map creates at load, before the players' starting units: `THG2` records that are units and
    /// `UNIT` records other than start locations (MDL-WLD-022).
    pub preplaced: u32,
}

const MINERALS: std::ops::RangeInclusive<u16> = 176..=178;
const GEYSER: u16 = 188;
const START_LOCATION: u16 = 214;
/// `THG2` flag of a record that is a sprite, not a unit (FMT-CHK-017).
const THG2_SPRITE: u16 = 1 << 12;

/// Sections of a CHK: name and data (FMT-CHK-001). A section that runs past the end is cut short.
fn sections(chk: &[u8]) -> Vec<(&[u8], &[u8])> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos + 8 <= chk.len() {
        let name = &chk[pos..pos + 4];
        let len = i32::from_le_bytes([chk[pos + 4], chk[pos + 5], chk[pos + 6], chk[pos + 7]]);
        pos += 8;
        if len < 0 {
            continue;
        }
        let end = (pos + len as usize).min(chk.len());
        out.push((name, &chk[pos..end]));
        pos = end;
    }
    out
}

impl Map {
    /// Reads the parts of a CHK the engine uses.
    pub fn parse(chk: &[u8]) -> Map {
        let mut map = Map::default();
        let mut thg2 = 0;
        for (name, data) in sections(chk) {
            match name {
                b"DIM " if data.len() >= 4 => {
                    map.width = u16::from_le_bytes([data[0], data[1]]);
                    map.height = u16::from_le_bytes([data[2], data[3]]);
                }
                b"UNIT" => {
                    let mut order = 0;
                    for r in data.as_chunks::<36>().0 {
                        let u16_at = |i: usize| u16::from_le_bytes([r[i], r[i + 1]]);
                        let (x, y, kind) = (u16_at(4), u16_at(6), u16_at(8));
                        let amount = u32::from_le_bytes([r[20], r[21], r[22], r[23]]);
                        if MINERALS.contains(&kind) || kind == GEYSER {
                            map.resources.push(Resource { kind, x, y, amount, order });
                        } else if kind == START_LOCATION {
                            map.starts.push((r[16], x, y));
                        }
                        if kind != START_LOCATION {
                            map.preplaced += 1;
                            order += 1;
                        }
                    }
                }
                b"THG2" => {
                    let units = data.as_chunks::<10>().0.iter().filter(|r| u16::from_le_bytes([r[8], r[9]]) & THG2_SPRITE == 0);
                    thg2 += units.count() as u32;
                }
                _ => {}
            }
        }
        // `THG2` units are created before `UNIT` ones, wherever the sections stand (MDL-WLD-022).
        map.preplaced += thg2;
        for r in &mut map.resources {
            r.order += thg2;
        }
        map
    }

    /// The start location of a player slot.
    pub fn start_of(&self, slot: u8) -> Option<(u16, u16)> {
        self.starts.iter().find(|s| s.0 == slot).map(|s| (s.1, s.2))
    }
}

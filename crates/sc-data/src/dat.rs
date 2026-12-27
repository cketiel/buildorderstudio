//! DAT tables (`docs/engine/formats/dat.md`).
//!
//! A DAT file is a sequence of columns, one per field, each holding that field for a range of entries
//! (FMT-DAT-001). Only the columns the simulator uses are declared here; their offsets come from the
//! layouts of `dat.md` and are checked by the file size (FMT-DAT-004).

use crate::{Error, Result};

/// A column: offset in the file, size of one value, first entry and number of entries it covers.
#[derive(Debug, Clone, Copy)]
pub struct Column {
    /// Where it starts in the file.
    pub offset: usize,
    /// Bytes of one value.
    pub size: usize,
    /// First entry it covers.
    pub first: usize,
    /// Entries it covers.
    pub count: usize,
}

const fn col(offset: usize, size: usize, first: usize, last: usize) -> Column {
    Column { offset, size, first, count: last - first + 1 }
}

/// A DAT file checked against its expected size.
#[derive(Debug, Clone)]
pub struct Dat {
    bytes: Vec<u8>,
}

impl Dat {
    /// Checks the size of a DAT file (FMT-DAT-004, FMT-UNT-001 and the like).
    ///
    /// # Errors
    ///
    /// [`Error::Format`] if the file does not have the expected size.
    pub fn new(bytes: Vec<u8>, expected_size: usize) -> Result<Dat> {
        if bytes.len() != expected_size {
            return Err(Error::Format("DAT file size"));
        }
        Ok(Dat { bytes })
    }

    /// The value of `column` for `entry`, or `None` when the column does not cover the entry
    /// (FMT-DAT-003).
    pub fn get(&self, column: Column, entry: usize) -> Option<u32> {
        if entry < column.first || entry - column.first >= column.count {
            return None;
        }
        let at = column.offset + (entry - column.first) * column.size;
        let b = self.bytes.get(at..at + column.size)?;
        Some(b.iter().rev().fold(0u32, |a, &x| (a << 8) | u32::from(x)))
    }

    /// The value of `column` for an entry it must cover.
    ///
    /// # Errors
    ///
    /// [`Error::Format`] if the column does not cover the entry.
    pub fn value(&self, column: Column, entry: usize) -> Result<u32> {
        self.get(column, entry).ok_or(Error::Format("DAT entry outside its column"))
    }
}

/// The image that shows a unit, an entry of `images.dat`: its `units.dat` entry names a flingy, which
/// names a sprite, which names the image.
///
/// # Errors
///
/// [`Error::Format`] if the unit or one of those entries does not exist.
pub fn unit_image(units: &Dat, flingy: &Dat, sprites: &Dat, unit: usize) -> Result<usize> {
    let flingy_entry = units.value(units::GRAPHICS, unit)? as usize;
    let sprite = flingy.value(flingy::SPRITE, flingy_entry)? as usize;
    Ok(sprites.value(sprites::IMAGE, sprite)? as usize)
}

/// `arr\flingy.dat`: 209 entries, 3 135 bytes.
pub mod flingy {
    use super::{Column, col};
    /// Bytes of the file.
    pub const SIZE: usize = 3_135;
    /// Sprite that shows it, an entry of `sprites.dat`.
    pub const SPRITE: Column = col(0, 2, 0, 208);
}

/// `arr\images.dat`: 999 entries, 37 962 bytes.
pub mod images {
    use super::{Column, col};
    /// Bytes of the file.
    pub const SIZE: usize = 37_962;
    /// Animation script, an entry of `iscript.bin`.
    pub const ISCRIPT: Column = col(9_990, 4, 0, 998);
}

/// `arr\orders.dat`: 189 entries, 4 158 bytes.
pub mod orders {
    use super::{Column, col};
    /// Bytes of the file.
    pub const SIZE: usize = 4_158;
    /// Entries of the table.
    pub const ENTRIES: usize = 189;
    /// Name: a string number of `stat_txt.tbl` counted from 1, or 0 for none.
    pub const LABEL: Column = col(0, 2, 0, 188);
    /// Whether another order may interrupt it.
    pub const INTERRUPTABLE: Column = col(1_323, 1, 0, 188);
    /// Whether it may wait in the queue.
    pub const QUEUEABLE: Column = col(1_701, 1, 0, 188);
    /// Animation it plays.
    pub const ANIMATION: Column = col(3_024, 1, 0, 188);
}

/// `arr\sprites.dat`: 517 entries, 3 229 bytes.
pub mod sprites {
    use super::{Column, col};
    /// Bytes of the file.
    pub const SIZE: usize = 3_229;
    /// Main image, the number of its `.anim` file.
    pub const IMAGE: Column = col(0, 2, 0, 516);
}

/// `arr\weapons.dat`: 130 entries, 5 460 bytes.
pub mod weapons {
    use super::{Column, col};
    /// Bytes of the file.
    pub const SIZE: usize = 5_460;
    /// Name: a string number of `stat_txt.tbl` counted from 1, or 0 for none.
    pub const LABEL: Column = col(0, 2, 0, 129);
    /// Damage of one hit, without upgrades.
    pub const DAMAGE: Column = col(3_640, 2, 0, 129);
    /// Frames between hits.
    pub const COOLDOWN: Column = col(4_160, 1, 0, 129);
}

/// `arr\units.dat`: 228 entries, 19 876 bytes.
pub mod units {
    use super::{Column, col};
    /// Bytes of the file.
    pub const SIZE: usize = 19_876;
    /// Entries of the table.
    pub const ENTRIES: usize = 228;
    /// How it moves and is shown, an entry of `flingy.dat`.
    pub const GRAPHICS: Column = col(0, 1, 0, 227);
    /// Weapon against ground units, an entry of `weapons.dat` (130 is none).
    pub const GROUND_WEAPON: Column = col(5_892, 1, 0, 227);
    /// Width of the placement box, in pixels; its height follows it.
    pub const PLACEMENT_BOX: Column = col(11_284, 4, 0, 227);
    /// Minerals it costs.
    pub const MINERAL_COST: Column = col(14_860, 2, 0, 227);
    /// Gas it costs.
    pub const VESPENE_COST: Column = col(15_316, 2, 0, 227);
    /// Frames it takes to build.
    pub const BUILD_TIME: Column = col(15_772, 2, 0, 227);
    /// Supply it provides, in half units.
    pub const SUPPLY_PROVIDED: Column = col(16_912, 1, 0, 227);
    /// Supply it uses, in half units.
    pub const SUPPLY_REQUIRED: Column = col(17_140, 1, 0, 227);
}

/// `arr\upgrades.dat`: 61 entries, 1 281 bytes.
pub mod upgrades {
    use super::{Column, col};
    /// Bytes of the file.
    pub const SIZE: usize = 1_281;
    /// Entries of the table.
    pub const ENTRIES: usize = 61;
    /// Minerals of the first level.
    pub const MINERAL_COST_BASE: Column = col(0, 2, 0, 60);
    /// Minerals added by each further level.
    pub const MINERAL_COST_FACTOR: Column = col(122, 2, 0, 60);
    /// Gas of the first level.
    pub const VESPENE_COST_BASE: Column = col(244, 2, 0, 60);
    /// Gas added by each further level.
    pub const VESPENE_COST_FACTOR: Column = col(366, 2, 0, 60);
    /// Frames of the first level.
    pub const RESEARCH_TIME_BASE: Column = col(488, 2, 0, 60);
    /// Frames added by each further level.
    pub const RESEARCH_TIME_FACTOR: Column = col(610, 2, 0, 60);
    /// Levels it has.
    pub const MAX_REPEATS: Column = col(1_159, 1, 0, 60);
}

/// `arr\techdata.dat`: 44 entries, 836 bytes.
pub mod techdata {
    use super::{Column, col};
    /// Bytes of the file.
    pub const SIZE: usize = 836;
    /// Entries of the table.
    pub const ENTRIES: usize = 44;
    /// Minerals it costs.
    pub const MINERAL_COST: Column = col(0, 2, 0, 43);
    /// Gas it costs.
    pub const VESPENE_COST: Column = col(88, 2, 0, 43);
    /// Frames it takes to research.
    pub const RESEARCH_TIME: Column = col(176, 2, 0, 43);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_little_endian_values_of_the_entries_a_column_covers() {
        let dat = Dat::new(vec![0, 1, 2, 3, 4], 5).unwrap();
        let column = Column { offset: 1, size: 2, first: 10, count: 2 };
        assert_eq!([9, 10, 11, 12].map(|entry| dat.get(column, entry)), [None, Some(0x0201), Some(0x0403), None]);
        assert!(dat.value(column, 12).is_err());
    }

    #[test]
    fn rejects_a_file_of_another_size() {
        assert!(Dat::new(vec![0; 4], 5).is_err());
    }
}

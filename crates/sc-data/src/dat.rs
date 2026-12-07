//! DAT tables (`docs/engine/formats/dat.md`).
//!
//! A DAT file is a sequence of columns, one per field, each holding that field for a range of entries
//! (FMT-DAT-001). Only the columns the simulator uses are declared here; their offsets come from the
//! layouts of `dat.md` and are checked by the file size (FMT-DAT-004).

use crate::{Error, Result};

/// A column: offset in the file, size of one value, first entry and number of entries it covers.
#[derive(Debug, Clone, Copy)]
pub struct Column {
    pub offset: usize,
    pub size: usize,
    pub first: usize,
    pub count: usize,
}

const fn col(offset: usize, size: usize, first: usize, last: usize) -> Column {
    Column { offset, size, first, count: last - first + 1 }
}

/// A DAT file checked against its expected size.
pub struct Dat {
    bytes: Vec<u8>,
}

impl Dat {
    /// Checks the size of a DAT file (FMT-DAT-004, FMT-UNT-001 and the like).
    pub fn new(bytes: Vec<u8>, expected_size: usize) -> Result<Dat> {
        if bytes.len() != expected_size {
            return Err(Error::Format("DAT file size"));
        }
        Ok(Dat { bytes })
    }

    /// The value of `column` for `entry`, or `None` when the column does not cover the entry
    /// (FMT-DAT-003).
    pub fn get(&self, column: Column, entry: usize) -> Option<u32> {
        if entry < column.first || entry >= column.first + column.count {
            return None;
        }
        let at = column.offset + (entry - column.first) * column.size;
        let b = self.bytes.get(at..at + column.size)?;
        Some(b.iter().rev().fold(0u32, |a, &x| (a << 8) | x as u32))
    }
}

/// `arr\units.dat`: 228 entries, 19 876 bytes.
pub mod units {
    use super::{Column, col};
    pub const SIZE: usize = 19876;
    pub const ENTRIES: usize = 228;
    pub const MINERAL_COST: Column = col(14860, 2, 0, 227);
    pub const VESPENE_COST: Column = col(15316, 2, 0, 227);
    pub const BUILD_TIME: Column = col(15772, 2, 0, 227);
    pub const SUPPLY_PROVIDED: Column = col(16912, 1, 0, 227);
    pub const SUPPLY_REQUIRED: Column = col(17140, 1, 0, 227);
}

/// `arr\upgrades.dat`: 61 entries, 1 281 bytes.
pub mod upgrades {
    use super::{Column, col};
    pub const SIZE: usize = 1281;
    pub const ENTRIES: usize = 61;
    pub const MINERAL_COST_BASE: Column = col(0, 2, 0, 60);
    pub const MINERAL_COST_FACTOR: Column = col(122, 2, 0, 60);
    pub const VESPENE_COST_BASE: Column = col(244, 2, 0, 60);
    pub const VESPENE_COST_FACTOR: Column = col(366, 2, 0, 60);
    pub const RESEARCH_TIME_BASE: Column = col(488, 2, 0, 60);
    pub const RESEARCH_TIME_FACTOR: Column = col(610, 2, 0, 60);
    pub const MAX_REPEATS: Column = col(1159, 1, 0, 60);
}

/// `arr\techdata.dat`: 44 entries, 836 bytes.
pub mod techdata {
    use super::{Column, col};
    pub const SIZE: usize = 836;
    pub const ENTRIES: usize = 44;
    pub const MINERAL_COST: Column = col(0, 2, 0, 43);
    pub const VESPENE_COST: Column = col(88, 2, 0, 43);
    pub const RESEARCH_TIME: Column = col(176, 2, 0, 43);
}

//! Command stream.
//!
//! The stream is a sequence of blocks: `frame: u32, length: u8`, followed by
//! that many bytes of commands, each `player: u8, opcode: u8, arguments`.
//!
//! Walking the stream allocates nothing: the iterator yields views into the
//! decompressed buffer. Only the commands the build order needs are decoded;
//! the rest are skipped by length. Payload lengths follow screp v1.14.2
//! (`repparser.go`, `repcmd/types.go`).

use crate::ids::{TechType, UnitType, UpgradeType};
use crate::position::{Position, TilePosition};

/// Opcodes this crate and the simulator read.
pub mod op {
    /// Place a building or add-on, or land one.
    pub const BUILD: u8 = 0x0c;
    /// Cancel a building under construction.
    pub const CANCEL_BUILD: u8 = 0x18;
    /// Cancel a Zerg morph.
    pub const CANCEL_MORPH: u8 = 0x19;
    /// Train a unit.
    pub const TRAIN: u8 = 0x1f;
    /// Cancel an order of a production queue.
    pub const CANCEL_TRAIN: u8 = 0x20;
    /// Morph a Zerg unit.
    pub const UNIT_MORPH: u8 = 0x23;
    /// Build an Interceptor or a Scarab.
    pub const TRAIN_FIGHTER: u8 = 0x27;
    /// Merge two High Templar.
    pub const MERGE_ARCHON: u8 = 0x2a;
    /// Lift a Terran building off.
    pub const LIFT_OFF: u8 = 0x2f;
    /// Research a tech.
    pub const TECH: u8 = 0x30;
    /// Cancel a tech.
    pub const CANCEL_TECH: u8 = 0x31;
    /// Research an upgrade.
    pub const UPGRADE: u8 = 0x32;
    /// Cancel an upgrade.
    pub const CANCEL_UPGRADE: u8 = 0x33;
    /// Cancel an add-on.
    pub const CANCEL_ADDON: u8 = 0x34;
    /// Morph a Zerg building.
    pub const BUILDING_MORPH: u8 = 0x35;
    /// Leave the game.
    pub const LEAVE_GAME: u8 = 0x57;
    /// Merge two Dark Templar.
    pub const MERGE_DARK_ARCHON: u8 = 0x5a;
    /// Replace the selection.
    pub const SELECT: u8 = 0x09;
    /// Add units to the selection.
    pub const SELECT_ADD: u8 = 0x0a;
    /// Take units out of the selection.
    pub const SELECT_REMOVE: u8 = 0x0b;
    /// Assign, recall or add to a hotkey group.
    pub const HOTKEY: u8 = 0x13;
    /// Right click.
    pub const RIGHT_CLICK: u8 = 0x14;
    /// Order with a target.
    pub const TARGETED_ORDER: u8 = 0x15;
    /// [`RIGHT_CLICK`] since 1.21.
    pub const RIGHT_CLICK_121: u8 = 0x60;
    /// [`TARGETED_ORDER`] since 1.21.
    pub const TARGETED_ORDER_121: u8 = 0x61;
    /// [`SELECT`] since 1.21.
    pub const SELECT_121: u8 = 0x63;
    /// [`SELECT_ADD`] since 1.21.
    pub const SELECT_ADD_121: u8 = 0x64;
    /// [`SELECT_REMOVE`] since 1.21.
    pub const SELECT_REMOVE_121: u8 = 0x65;
}

/// Landing order: it arrives as a Build command but builds nothing.
pub(crate) const ORDER_BUILDING_LAND: u8 = 0x47;

/// Bytes before the commands of a block: its frame (`u32`) and its length (`u8`).
const BLOCK_HEADER: usize = 5;

/// Payload length of an opcode, or `None` if the opcode is unknown.
///
/// `rest` holds the bytes after the opcode, needed by variable-length commands.
fn payload_len(op: u8, rest: &[u8]) -> Option<usize> {
    let n = |i: usize| rest.get(i).copied().map(usize::from);
    Some(match op {
        // Selections: a count, then 2-byte unit references (4 bytes since 1.21).
        0x09..=0x0b => 1 + 2 * n(0)?,
        0x63..=0x65 => 1 + 4 * n(0)?,
        // Save/load game: a u32 length, then the data.
        0x06 | 0x07 => 4 + u32::from_le_bytes(rest.get(..4)?.try_into().ok()?) as usize,
        0x05
        | 0x08
        | 0x10
        | 0x11
        | 0x18
        | 0x19
        | 0x1b..=0x1d
        | 0x27
        | 0x2a
        | 0x2e
        | 0x31
        | 0x33
        | 0x34
        | 0x36
        | 0x38
        | 0x39
        | 0x3c
        | 0x54
        | 0x5a
        | 0x5b => 0,
        0x0f
        | 0x1a
        | 0x1e
        | 0x21
        | 0x22
        | 0x25
        | 0x26
        | 0x28
        | 0x2b..=0x2d
        | 0x30
        | 0x32
        | 0x3a
        | 0x3b
        | 0x3d
        | 0x42
        | 0x43
        | 0x55
        | 0x57 => 1,
        0x0d | 0x13 | 0x1f | 0x20 | 0x23 | 0x29 | 0x35 | 0x41 | 0x44 | 0x45 => 2,
        0x0e | 0x12 | 0x2f | 0x58 | 0x5d | 0x62 => 4,
        0x3e => 5,
        0x37 => 6,
        0x0c | 0x3f => 7,
        0x14 | 0x56 => 9,
        0x15 => 10,
        0x60 => 11,
        0x48 | 0x61 => 12,
        0x40 => 17,
        0x5c => 81,
        _ => return None,
    })
}

/// An undecoded command: a view over its payload.
#[derive(Debug, Clone, Copy)]
pub struct RawCommand<'a> {
    /// Frame it was given at.
    pub frame: u32,
    /// Player that gave it, by [`crate::header::Player::id`].
    pub player: u8,
    /// Opcode; the ones read are in [`op`].
    pub op: u8,
    /// Its arguments.
    pub payload: &'a [u8],
}

/// Iterator over every command in the stream, from [`commands`].
///
/// On an unknown opcode, or a command that overruns its block, it jumps to the
/// end of the block (as screp does) and counts it in `skipped`.
#[derive(Debug, Clone)]
pub struct Commands<'a> {
    data: &'a [u8],
    pos: usize,
    block_end: usize,
    frame: u32,
    /// Blocks abandoned because their data could not be decoded.
    pub skipped: u32,
    /// The stream ends in the middle of a block.
    pub truncated: bool,
}

/// Returns an iterator over the commands in `data`.
pub fn commands(data: &[u8]) -> Commands<'_> {
    Commands { data, pos: 0, block_end: 0, frame: 0, skipped: 0, truncated: false }
}

impl<'a> Iterator for Commands<'a> {
    type Item = RawCommand<'a>;

    fn next(&mut self) -> Option<RawCommand<'a>> {
        loop {
            if self.pos >= self.block_end {
                // Start of a new block.
                self.pos = self.block_end;
                let head = self.data.get(self.pos..self.pos + BLOCK_HEADER)?;
                self.frame = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
                self.pos += BLOCK_HEADER;
                self.block_end = self.pos + usize::from(head[4]);
                if self.block_end > self.data.len() {
                    self.truncated = true;
                    self.block_end = self.data.len();
                }
                continue;
            }
            let block = &self.data[..self.block_end];
            let (Some(&player), Some(&op)) = (block.get(self.pos), block.get(self.pos + 1)) else {
                self.skip_block();
                continue;
            };
            let start = self.pos + 2;
            let Some(len) = payload_len(op, &block[start..]).filter(|l| start + l <= block.len()) else {
                self.skip_block();
                continue;
            };
            self.pos = start + len;
            return Some(RawCommand { frame: self.frame, player, op, payload: &block[start..start + len] });
        }
    }
}

impl Commands<'_> {
    fn skip_block(&mut self) {
        self.skipped += 1;
        self.pos = self.block_end;
    }
}

/// Decoded commands relevant to the build order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Place a building (including the Nydus exit and Terran add-ons).
    Build {
        /// What is built.
        unit: UnitType,
        /// Top left tile.
        tile: TilePosition,
    },
    /// Land a Terran building (arrives as a Build command).
    Land {
        /// The building that lands.
        unit: UnitType,
        /// Top left tile.
        tile: TilePosition,
    },
    /// Train a Terran or Protoss unit.
    Train(UnitType),
    /// Zerg unit morph (from larva, or hydralisk to lurker, etc.).
    UnitMorph(UnitType),
    /// Zerg building morph (hatchery to lair, creep colony to spore, etc.).
    BuildingMorph(UnitType),
    /// Research a tech.
    Tech(TechType),
    /// Research the next level of an upgrade.
    Upgrade(UpgradeType),
    /// Cancel a building under construction.
    CancelBuild,
    /// Cancel a Zerg morph.
    CancelMorph,
    /// Cancel an order of a production queue.
    CancelTrain,
    /// Cancel a tech.
    CancelTech,
    /// Cancel an upgrade.
    CancelUpgrade,
    /// Cancel an add-on.
    CancelAddon,
    /// Merge two High Templar.
    MergeArchon,
    /// Merge two Dark Templar.
    MergeDarkArchon,
    /// Lift a Terran building off.
    LiftOff {
        /// The middle of the building.
        at: Position,
    },
    /// Leave the game, with the reason.
    LeaveGame(u8),
}

impl RawCommand<'_> {
    /// The little-endian number at byte `i` of the payload.
    pub fn u16_at(&self, i: usize) -> Option<u16> {
        self.payload.get(i..).and_then(|b| b.first_chunk()).map(|b| u16::from_le_bytes(*b))
    }

    /// Decodes the command if it is relevant to the build order.
    pub fn action(&self) -> Option<Action> {
        let p = self.payload;
        let unit_at = |i: usize| self.u16_at(i).map(UnitType::new);
        Some(match self.op {
            op::BUILD if *p.first()? == ORDER_BUILDING_LAND => {
                Action::Land { unit: unit_at(5)?, tile: TilePosition::new(self.u16_at(1)?, self.u16_at(3)?) }
            }
            op::BUILD => Action::Build { unit: unit_at(5)?, tile: TilePosition::new(self.u16_at(1)?, self.u16_at(3)?) },
            op::TRAIN => Action::Train(unit_at(0)?),
            op::UNIT_MORPH => Action::UnitMorph(unit_at(0)?),
            op::BUILDING_MORPH => Action::BuildingMorph(unit_at(0)?),
            op::TECH => Action::Tech(TechType::new(*p.first()?)),
            op::UPGRADE => Action::Upgrade(UpgradeType::new(*p.first()?)),
            op::CANCEL_BUILD => Action::CancelBuild,
            op::CANCEL_MORPH => Action::CancelMorph,
            op::CANCEL_TRAIN => Action::CancelTrain,
            op::CANCEL_TECH => Action::CancelTech,
            op::CANCEL_UPGRADE => Action::CancelUpgrade,
            op::CANCEL_ADDON => Action::CancelAddon,
            op::MERGE_ARCHON => Action::MergeArchon,
            op::MERGE_DARK_ARCHON => Action::MergeDarkArchon,
            op::LIFT_OFF => Action::LiftOff { at: Position { x: self.u16_at(0)?.into(), y: self.u16_at(2)?.into() } },
            op::LEAVE_GAME => Action::LeaveGame(*p.first()?),
            _ => return None,
        })
    }
}

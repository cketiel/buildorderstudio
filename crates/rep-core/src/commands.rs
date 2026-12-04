//! Command stream.
//!
//! The stream is a sequence of blocks: `frame: u32, length: u8`, followed by
//! that many bytes of commands, each `player: u8, opcode: u8, arguments`.
//!
//! Walking the stream allocates nothing: the iterator yields views into the
//! decompressed buffer. Only the commands the build order needs are decoded;
//! the rest are skipped by length. Payload lengths follow screp v1.14.2
//! (`repparser.go`, `repcmd/types.go`).

/// Opcodes used by the build order.
pub mod op {
    pub const BUILD: u8 = 0x0c;
    pub const CANCEL_BUILD: u8 = 0x18;
    pub const CANCEL_MORPH: u8 = 0x19;
    pub const TRAIN: u8 = 0x1f;
    pub const CANCEL_TRAIN: u8 = 0x20;
    pub const UNIT_MORPH: u8 = 0x23;
    pub const TRAIN_FIGHTER: u8 = 0x27;
    pub const MERGE_ARCHON: u8 = 0x2a;
    pub const LIFT_OFF: u8 = 0x2f;
    pub const TECH: u8 = 0x30;
    pub const CANCEL_TECH: u8 = 0x31;
    pub const UPGRADE: u8 = 0x32;
    pub const CANCEL_UPGRADE: u8 = 0x33;
    pub const CANCEL_ADDON: u8 = 0x34;
    pub const BUILDING_MORPH: u8 = 0x35;
    pub const LEAVE_GAME: u8 = 0x57;
    pub const MERGE_DARK_ARCHON: u8 = 0x5a;
}

/// Landing order: it arrives as a Build command but builds nothing.
const ORDER_BUILDING_LAND: u8 = 0x47;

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
    pub frame: u32,
    pub player: u8,
    pub op: u8,
    pub payload: &'a [u8],
}

/// Iterator over every command in the stream.
///
/// On an unknown opcode, or a command that overruns its block, it jumps to the
/// end of the block (as screp does) and counts it in `skipped`.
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
                let head = self.data.get(self.pos..self.pos + 5)?;
                self.frame = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
                self.pos += 5;
                self.block_end = self.pos + head[4] as usize;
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
        unit: u16,
        x: u16,
        y: u16,
    },
    /// Land a Terran building (arrives as a Build command).
    Land {
        unit: u16,
    },
    Train(u16),
    /// Zerg unit morph (from larva, or hydralisk to lurker, etc.).
    UnitMorph(u16),
    /// Zerg building morph (hatchery to lair, creep colony to spore, etc.).
    BuildingMorph(u16),
    Tech(u8),
    Upgrade(u8),
    CancelBuild,
    CancelMorph,
    CancelTrain,
    CancelTech,
    CancelUpgrade,
    CancelAddon,
    MergeArchon,
    MergeDarkArchon,
    LiftOff,
    LeaveGame(u8),
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

impl RawCommand<'_> {
    /// Decodes the command if it is relevant to the build order.
    pub fn action(&self) -> Option<Action> {
        let p = self.payload;
        Some(match self.op {
            op::BUILD if p[0] == ORDER_BUILDING_LAND => Action::Land { unit: u16_at(p, 5) },
            op::BUILD => Action::Build { unit: u16_at(p, 5), x: u16_at(p, 1), y: u16_at(p, 3) },
            op::TRAIN => Action::Train(u16_at(p, 0)),
            op::UNIT_MORPH => Action::UnitMorph(u16_at(p, 0)),
            op::BUILDING_MORPH => Action::BuildingMorph(u16_at(p, 0)),
            op::TECH => Action::Tech(p[0]),
            op::UPGRADE => Action::Upgrade(p[0]),
            op::CANCEL_BUILD => Action::CancelBuild,
            op::CANCEL_MORPH => Action::CancelMorph,
            op::CANCEL_TRAIN => Action::CancelTrain,
            op::CANCEL_TECH => Action::CancelTech,
            op::CANCEL_UPGRADE => Action::CancelUpgrade,
            op::CANCEL_ADDON => Action::CancelAddon,
            op::MERGE_ARCHON => Action::MergeArchon,
            op::MERGE_DARK_ARCHON => Action::MergeDarkArchon,
            op::LIFT_OFF => Action::LiftOff,
            op::LEAVE_GAME => Action::LeaveGame(p[0]),
            _ => return None,
        })
    }
}

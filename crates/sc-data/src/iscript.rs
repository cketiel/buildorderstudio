//! `iscript.bin`: animation scripts (`docs/engine/formats/iscript.md`).

use crate::{Error, Result};
use std::collections::BTreeMap;

/// Opcodes with a meaning for the flow of the code.
mod opcode {
    pub(super) const GOTO: u8 = 7;
    pub(super) const END: u8 = 22;
    pub(super) const RANDOM_JUMP: u8 = 30;
    pub(super) const CALL: u8 = 53;
    pub(super) const RETURN: u8 = 54;
    pub(super) const POWER_UP_JUMP: u8 = 57;
    pub(super) const TARGET_RANGE_JUMP: u8 = 58;
    pub(super) const TARGET_ARC_JUMP: u8 = 59;
    pub(super) const DIRECTION_JUMP: u8 = 60;
    pub(super) const LIFT_OFF_JUMP: u8 = 63;
}

/// The script table ends at this id.
const END_OF_TABLE: u16 = 0xFFFF;

/// Name and parameter sizes of every opcode, generated from `PyMS`'s definitions (FMT-ISC-010). `None` marks
/// the commands whose first parameter is a count *n* followed by *n* sound ids (FMT-ISC-012).
pub const OPCODES: [(&str, Option<&[usize]>); 69] = [
    ("playfram", Some(&[2])),
    ("playframtile", Some(&[2])),
    ("sethorpos", Some(&[1])),
    ("setvertpos", Some(&[1])),
    ("setpos", Some(&[1, 1])),
    ("wait", Some(&[1])),
    ("waitrand", Some(&[1, 1])),
    ("goto", Some(&[2])),
    ("imgol", Some(&[2, 1, 1])),
    ("imgul", Some(&[2, 1, 1])),
    ("imgolorig", Some(&[2])),
    ("switchul", Some(&[2])),
    ("__0c", Some(&[])),
    ("imgoluselo", Some(&[2, 1, 1])),
    ("imguluselo", Some(&[2, 1, 1])),
    ("sprol", Some(&[2, 1, 1])),
    ("highsprol", Some(&[2, 1, 1])),
    ("lowsprul", Some(&[2, 1, 1])),
    ("uflunstable", Some(&[2])),
    ("spruluselo", Some(&[2, 1, 1])),
    ("sprul", Some(&[2, 1, 1])),
    ("sproluselo", Some(&[2, 1])),
    ("end", Some(&[])),
    ("setflipstate", Some(&[1])),
    ("playsnd", Some(&[2])),
    ("playsndrand", None),
    ("playsndbtwn", Some(&[2, 2])),
    ("domissiledmg", Some(&[])),
    ("attackmelee", None),
    ("followmaingraphic", Some(&[])),
    ("randcondjmp", Some(&[1, 2])),
    ("turnccwise", Some(&[1])),
    ("turncwise", Some(&[1])),
    ("turn1cwise", Some(&[])),
    ("turnrand", Some(&[1])),
    ("setspawnframe", Some(&[1])),
    ("sigorder", Some(&[1])),
    ("attackwith", Some(&[1])),
    ("attack", Some(&[])),
    ("castspell", Some(&[])),
    ("useweapon", Some(&[1])),
    ("move", Some(&[1])),
    ("gotorepeatattk", Some(&[])),
    ("engframe", Some(&[1])),
    ("engset", Some(&[1])),
    ("__2d", Some(&[])),
    ("nobrkcodestart", Some(&[])),
    ("nobrkcodeend", Some(&[])),
    ("ignorerest", Some(&[])),
    ("attkshiftproj", Some(&[1])),
    ("tmprmgraphicstart", Some(&[])),
    ("tmprmgraphicend", Some(&[])),
    ("setfldirect", Some(&[1])),
    ("call", Some(&[2])),
    ("return", Some(&[])),
    ("setflspeed", Some(&[2])),
    ("creategasoverlays", Some(&[1])),
    ("pwrupcondjmp", Some(&[2])),
    ("trgtrangecondjmp", Some(&[2, 2])),
    ("trgtarccondjmp", Some(&[2, 2, 2])),
    ("curdirectcondjmp", Some(&[2, 2, 2])),
    ("imgulnextid", Some(&[1, 1])),
    ("__3e", Some(&[])),
    ("liftoffcondjmp", Some(&[2])),
    ("warpoverlay", Some(&[2])),
    ("orderdone", Some(&[1])),
    ("grdsprol", Some(&[2, 1, 1])),
    ("__43", Some(&[])),
    ("dogrddamage", Some(&[])),
];

/// Number of animations of each header type (FMT-ISC-003).
fn animation_count(kind: u16) -> Option<usize> {
    Some(match kind {
        0 | 1 => 2,
        2 => 4,
        12 | 13 => 14,
        14 | 15 => 16,
        20 | 21 => 22,
        23 => 24,
        24 => 26,
        26..=29 => 28,
        _ => return None,
    })
}

/// The names of the 28 animations, in header order.
pub const ANIMATIONS: [&str; 28] = [
    "Init",
    "Death",
    "GndAttkInit",
    "AirAttkInit",
    "Unused1",
    "GndAttkRpt",
    "AirAttkRpt",
    "CastSpell",
    "GndAttkToIdle",
    "AirAttkToIdle",
    "Unused2",
    "Walking",
    "WalkingToIdle",
    "SpecialState1",
    "SpecialState2",
    "AlmostBuilt",
    "Built",
    "Landing",
    "LiftOff",
    "IsWorking",
    "WorkingToIdle",
    "WarpIn",
    "Unused3",
    "StarEditInit",
    "Disable",
    "Burrow",
    "UnBurrow",
    "Enable",
];

/// A decoded command.
#[derive(Debug, Clone)]
pub struct Command {
    /// Where it is in the file.
    pub offset: u16,
    /// Index into [`OPCODES`].
    pub opcode: u8,
    /// Its parameters, in order.
    pub args: Vec<u16>,
}

impl Command {
    /// Its name in [`OPCODES`].
    pub fn name(&self) -> &'static str {
        OPCODES[usize::from(self.opcode)].0
    }
}

/// A script: its type and the code offset of each animation (0 when absent).
#[derive(Debug, Clone)]
pub struct Script {
    /// Header type, which sets how many animations it has.
    pub kind: u16,
    /// Code offset of each animation, in the order of [`ANIMATIONS`].
    pub animations: Vec<u16>,
}

/// The decoded file.
#[derive(Debug, Clone)]
pub struct IScript {
    bytes: Vec<u8>,
    /// Every script, by its id.
    pub scripts: BTreeMap<u16, Script>,
}

fn u16_at(bytes: &[u8], at: usize) -> Result<u16> {
    let value = bytes.get(at..).and_then(|b| b.first_chunk()).ok_or(Error::Format("iscript: offset outside the file"))?;
    Ok(u16::from_le_bytes(*value))
}

/// The parameter values of the jump commands that name a code offset, by opcode.
fn label_params(opcode: u8) -> &'static [usize] {
    match opcode {
        opcode::GOTO | opcode::CALL | opcode::POWER_UP_JUMP | opcode::LIFT_OFF_JUMP => &[0],
        opcode::RANDOM_JUMP | opcode::TARGET_RANGE_JUMP => &[1],
        opcode::TARGET_ARC_JUMP | opcode::DIRECTION_JUMP => &[2],
        _ => &[],
    }
}

impl IScript {
    /// Decodes the script table and headers (FMT-ISC-001–007).
    ///
    /// # Errors
    ///
    /// [`Error::Format`] if the file is damaged.
    pub fn parse(bytes: Vec<u8>) -> Result<IScript> {
        let table = u32::from_le_bytes(*bytes.first_chunk().ok_or(Error::Format("iscript: empty"))?) as usize;
        Self::parse_at(bytes, table)
    }

    /// Decodes a file whose script table starts at `table`. `iscriptx.bin` of Remastered has its table at
    /// offset 0, with no leading offset (measured on 1.23.10).
    ///
    /// # Errors
    ///
    /// [`Error::Format`] if the file is damaged.
    pub fn parse_at(bytes: Vec<u8>, table: usize) -> Result<IScript> {
        if bytes.len() > usize::from(u16::MAX) {
            return Err(Error::Format("iscript: larger than 65535 bytes"));
        }
        let mut scripts = BTreeMap::new();
        let mut at = table;
        loop {
            let id = u16_at(&bytes, at)?;
            if id == END_OF_TABLE {
                break;
            }
            let header = usize::from(u16_at(&bytes, at + 2)?);
            if bytes.get(header..header + 4) != Some(b"SCPE") {
                return Err(Error::Format("iscript: missing SCPE"));
            }
            let kind = u16_at(&bytes, header + 4)?;
            let count = animation_count(kind).ok_or(Error::Format("iscript: unknown header type"))?;
            let animations = (0..count).map(|i| u16_at(&bytes, header + 8 + i * 2)).collect::<Result<_>>()?;
            scripts.insert(id, Script { kind, animations });
            at += 4;
        }
        Ok(IScript { bytes, scripts })
    }

    /// Decodes the command at `offset`.
    ///
    /// # Errors
    ///
    /// [`Error::Format`] if there is no valid command there.
    pub fn command(&self, offset: u16) -> Result<Command> {
        let at = usize::from(offset);
        let opcode = *self.bytes.get(at).ok_or(Error::Format("iscript: code outside the file"))?;
        let (_, layout) = *OPCODES.get(usize::from(opcode)).ok_or(Error::Format("iscript: unknown opcode"))?;
        let mut args = Vec::new();
        let byte_at = |at: usize| self.bytes.get(at).map(|&b| u16::from(b)).ok_or(Error::Format("iscript: truncated"));
        let mut next = at + 1;
        if let Some(sizes) = layout {
            for &size in sizes {
                args.push(if size == 1 { byte_at(next)? } else { u16_at(&self.bytes, next)? });
                next += size;
            }
        } else {
            let sounds = byte_at(next)?;
            args.push(sounds);
            for i in 0..usize::from(sounds) {
                args.push(u16_at(&self.bytes, next + 1 + i * 2)?);
            }
        }
        Ok(Command { offset, opcode, args })
    }

    /// Every command reachable from `start`, following jumps and calls, in offset order.
    ///
    /// # Errors
    ///
    /// [`Error::Format`] if the code leaves the file or holds an unknown command.
    pub fn reachable(&self, start: u16) -> Result<BTreeMap<u16, Command>> {
        let mut seen = BTreeMap::new();
        let mut todo = vec![start];
        while let Some(off) = todo.pop() {
            if off == 0 || seen.contains_key(&off) {
                continue;
            }
            let c = self.command(off)?;
            for &i in label_params(c.opcode) {
                todo.push(c.args[i]);
            }
            let ends = matches!(c.opcode, opcode::GOTO | opcode::END | opcode::RETURN);
            let size = match OPCODES[usize::from(c.opcode)].1 {
                None => 2 + 2 * usize::from(c.args[0]),
                Some(sizes) => 1 + sizes.iter().sum::<usize>(),
            };
            if !ends {
                todo.push(u16::try_from(usize::from(off) + size).map_err(|_| Error::Format("iscript: code outside the file"))?);
            }
            seen.insert(off, c);
        }
        Ok(seen)
    }
}

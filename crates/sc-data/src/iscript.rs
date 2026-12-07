//! `iscript.bin`: animation scripts (`docs/engine/formats/iscript.md`).

use crate::{Error, Result};
use std::collections::BTreeMap;

/// Name and parameter sizes of every opcode, generated from PyMS's definitions (FMT-ISC-010). `None` marks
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
    pub offset: u16,
    pub opcode: u8,
    pub args: Vec<u16>,
}

impl Command {
    pub fn name(&self) -> &'static str {
        OPCODES[self.opcode as usize].0
    }
}

/// A script: its type and the code offset of each animation (0 when absent).
#[derive(Debug, Clone)]
pub struct Script {
    pub kind: u16,
    pub animations: Vec<u16>,
}

/// The decoded file.
pub struct IScript {
    bytes: Vec<u8>,
    pub scripts: BTreeMap<u16, Script>,
}

fn u16_at(b: &[u8], at: usize) -> Result<u16> {
    let s = b.get(at..at + 2).ok_or(Error::Format("iscript: offset outside the file"))?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}

/// The parameter values of the jump commands that name a code offset, by opcode.
fn label_params(opcode: u8) -> &'static [usize] {
    match opcode {
        7 | 53 | 57 | 63 => &[0],
        30 | 58 => &[1],
        59 | 60 => &[2],
        _ => &[],
    }
}

impl IScript {
    /// Decodes the script table and headers (FMT-ISC-001–007).
    pub fn parse(bytes: Vec<u8>) -> Result<IScript> {
        let table = u32::from_le_bytes(bytes.get(0..4).ok_or(Error::Format("iscript: empty"))?.try_into().unwrap()) as usize;
        Self::parse_at(bytes, table)
    }

    /// Decodes a file whose script table starts at `table`. `iscriptx.bin` of Remastered has its table at
    /// offset 0, with no leading offset (measured on 1.23.10).
    pub fn parse_at(bytes: Vec<u8>, table: usize) -> Result<IScript> {
        if bytes.len() > 65535 {
            return Err(Error::Format("iscript: larger than 65535 bytes"));
        }
        let mut scripts = BTreeMap::new();
        let mut at = table;
        loop {
            let id = u16_at(&bytes, at)?;
            if id == 0xFFFF {
                break;
            }
            let header = u16_at(&bytes, at + 2)? as usize;
            if bytes.get(header..header + 4) != Some(b"SCPE") {
                return Err(Error::Format("iscript: missing SCPE"));
            }
            let kind = u16_at(&bytes, header + 4)?;
            let n = animation_count(kind).ok_or(Error::Format("iscript: unknown header type"))?;
            let animations = (0..n).map(|i| u16_at(&bytes, header + 8 + i * 2)).collect::<Result<_>>()?;
            scripts.insert(id, Script { kind, animations });
            at += 4;
        }
        Ok(IScript { bytes, scripts })
    }

    /// Decodes the command at `offset`.
    pub fn command(&self, offset: u16) -> Result<Command> {
        let at = offset as usize;
        let opcode = *self.bytes.get(at).ok_or(Error::Format("iscript: code outside the file"))?;
        let (_, layout) = *OPCODES.get(opcode as usize).ok_or(Error::Format("iscript: unknown opcode"))?;
        let mut args = Vec::new();
        let p = at + 1;
        match layout {
            None => {
                let n = *self.bytes.get(p).ok_or(Error::Format("iscript: truncated"))? as usize;
                args.push(n as u16);
                for i in 0..n {
                    args.push(u16_at(&self.bytes, p + 1 + i * 2)?);
                }
            }
            Some(sizes) => {
                let mut q = p;
                for &s in sizes {
                    args.push(if s == 1 {
                        *self.bytes.get(q).ok_or(Error::Format("iscript: truncated"))? as u16
                    } else {
                        u16_at(&self.bytes, q)?
                    });
                    q += s;
                }
            }
        }
        Ok(Command { offset, opcode, args })
    }

    /// Every command reachable from `start`, following jumps and calls, in offset order.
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
            let ends = matches!(c.opcode, 7 | 22 | 54);
            let size = match OPCODES[c.opcode as usize].1 {
                None => 2 + 2 * c.args[0] as usize,
                Some(sizes) => 1 + sizes.iter().sum::<usize>(),
            };
            if !ends {
                todo.push(off + size as u16);
            }
            seen.insert(off, c);
        }
        Ok(seen)
    }
}

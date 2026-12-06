//! Decompressed game header (633 bytes) and player slots.
//!
//! Field offsets follow screp v1.14.2.

use crate::container::{Format, HEADER_SIZE, Sections};
use crate::text::{c_bytes, decode, decode_utf8};
use crate::{Error, Result};

/// Player race.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Race {
    Zerg,
    Terran,
    Protoss,
    /// Any other value (unresolved random, or unknown).
    Other(u8),
}

impl Race {
    fn from_id(id: u8) -> Self {
        match id {
            0 => Race::Zerg,
            1 => Race::Terran,
            2 => Race::Protoss,
            other => Race::Other(other),
        }
    }

    /// Single-letter abbreviation used in matchups ("PvZ").
    pub fn letter(self) -> char {
        match self {
            Race::Zerg => 'Z',
            Race::Terran => 'T',
            Race::Protoss => 'P',
            Race::Other(_) => '?',
        }
    }
}

/// Slot types, as stored by the game.
pub mod player_type {
    pub const INACTIVE: u8 = 0;
    pub const COMPUTER: u8 = 1;
    pub const HUMAN: u8 = 2;
}

/// Game types, as stored by the game.
pub mod game_type {
    pub const MELEE: u16 = 0x02;
    pub const FFA: u16 = 0x03;
    pub const ONE_ON_ONE: u16 = 0x04;
    pub const UMS: u16 = 0x0a;
    pub const TOP_VS_BOTTOM: u16 = 0x0f;
}

/// A named player slot.
#[derive(Debug, Clone)]
pub struct Player {
    /// Slot index in the header (0–11).
    pub slot_index: u8,
    /// Simulation slot.
    pub slot_id: u16,
    /// ID the player appears with in the command stream.
    pub id: u8,
    /// Slot type, one of the [`player_type`] constants.
    pub kind: u8,
    pub race: Race,
    pub team: u8,
    pub name: String,
    /// Slot colour (palette index). Only the first eight slots have one.
    pub color: Option<u32>,
}

/// Game header.
#[derive(Debug, Clone)]
pub struct Header {
    /// 0 = StarCraft, 1 = Brood War.
    pub engine: u8,
    /// Game length, in frames.
    pub frames: u32,
    /// Start time, in seconds since the Unix epoch.
    pub start_time: u32,
    pub title: String,
    pub map_width: u16,
    pub map_height: u16,
    pub speed: u8,
    /// One of the [`game_type`] constants.
    pub game_type: u16,
    pub sub_type: u16,
    pub host: String,
    pub map_name: String,
    /// Named players, sorted by team (stable order within a team).
    pub players: Vec<Player>,
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// Decodes the header section and the player slots.
pub fn parse_header(sections: &Sections) -> Result<Header> {
    let h = &sections.header[..];
    if h.len() != HEADER_SIZE {
        return Err(Error::Malformed("wrong header size"));
    }
    let title_raw = c_bytes(&h[0x18..0x18 + 28]);
    let title = match sections.format {
        Format::Legacy => decode(title_raw),
        _ => decode_utf8(title_raw),
    };
    let game_type = u16_at(h, 0x3c);

    // Twelve slots of 36 bytes each.
    let mut players = Vec::with_capacity(12);
    for i in 0..12 {
        let p = &h[0xa1 + i * 36..0xa1 + (i + 1) * 36];
        let header_name = c_bytes(&p[11..36]);
        if header_name.is_empty() {
            continue;
        }
        let kind = p[8];
        let mut name = decode(header_name);
        // Remastered stores long names in a separate table, 96 bytes per slot.
        if let Some(names) = &sections.names
            && kind != player_type::INACTIVE
        {
            let long = c_bytes(&names[i * 96..(i + 1) * 96]);
            if !long.is_empty() {
                name = decode(long);
            }
        }
        players.push(Player {
            slot_index: i as u8,
            slot_id: u16_at(p, 0),
            id: p[4],
            kind,
            race: Race::from_id(p[9]),
            team: p[10],
            name,
            color: (i < 8).then(|| u32_at(h, 0x251 + i * 4)),
        });
    }

    // Same team fixes as screp, so the matchup reads naturally.
    if matches!(game_type, game_type::MELEE | game_type::ONE_ON_ONE) && players.len() == 2 && players[0].team == players[1].team {
        players[0].team = 1;
        players[1].team = 2;
    }
    if game_type == game_type::FFA {
        for (i, p) in players.iter_mut().enumerate() {
            p.team = i as u8 + 1;
        }
    }
    players.sort_by_key(|p| p.team);

    Ok(Header {
        engine: h[0x00],
        frames: u32_at(h, 0x01),
        start_time: u32_at(h, 0x08),
        title,
        map_width: u16_at(h, 0x34),
        map_height: u16_at(h, 0x36),
        speed: h[0x3a],
        game_type,
        sub_type: u16_at(h, 0x3e),
        host: decode(c_bytes(&h[0x48..0x48 + 24])),
        map_name: decode(c_bytes(&h[0x61..0x61 + 26])),
        players,
    })
}

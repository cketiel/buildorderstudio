//! What a map says about itself, and its file on the ladder: the card of each known map.
//!
//! A map file has no field for its author or its version: the author writes them in the description, or
//! nowhere. The file of a ladder map is on the game's own server, at a fixed address that anyone can read.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::MapId;

/// Where the game's server keeps the files of the 1v1 ladder, each named by its MD5.
const LADDER_FILES: &str = "https://scrassets.classic.blizzard.com/maps/S1/matchmaking/1v1/";

/// The card of a map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// Who made it, as its description says; empty when it does not.
    pub author: String,
    /// The author's description; empty when there is none.
    pub description: String,
    /// Its time on the 1v1 ladder, if it has been there.
    pub ladder: Option<LadderFile>,
}

/// A map of the 1v1 ladder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LadderFile {
    /// The first season it was in.
    pub first_season: u16,
    /// The last season it was in, up to the current one.
    pub last_season: u16,
    /// Name of its file.
    pub name: String,
    /// Size of its file, in bytes.
    pub bytes: u32,
    /// MD5 of its file, in lower case hexadecimal: its name on the server.
    md5: String,
}

impl LadderFile {
    /// The address the file is downloaded from.
    pub fn url(&self) -> String {
        format!("{LADDER_FILES}{}.map", self.md5)
    }
}

impl Card {
    /// The card of a map of the [table](crate::Table).
    pub fn of(map: MapId) -> Option<&'static Card> {
        cards().get(&map)
    }
}

/// The latest ladder season the cards know.
pub fn latest_season() -> u16 {
    static LATEST: OnceLock<u16> = OnceLock::new();
    *LATEST.get_or_init(|| cards().values().filter_map(|c| Some(c.ladder.as_ref()?.last_season)).max().unwrap_or(0))
}

fn cards() -> &'static HashMap<MapId, Card> {
    static CARDS: OnceLock<HashMap<MapId, Card>> = OnceLock::new();
    CARDS.get_or_init(|| {
        include_str!("../data/cards.tsv").lines().filter(|l| !l.is_empty() && !l.starts_with('#')).filter_map(card).collect()
    })
}

/// Reads a line of the table.
fn card(line: &str) -> Option<(MapId, Card)> {
    let [id, author, first, last, name, md5, bytes, description] = line.split('\t').collect::<Vec<_>>().try_into().ok()?;
    let ladder = if md5.is_empty() {
        None
    } else {
        Some(LadderFile {
            first_season: first.parse().ok()?,
            last_season: last.parse().ok()?,
            name: name.to_owned(),
            bytes: bytes.parse().ok()?,
            md5: md5.to_owned(),
        })
    };
    Some((
        id.parse().ok()?,
        Card { author: author.to_owned(), description: description.replace("\\n", "\n").replace("\\\\", "\\"), ladder },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Table;

    #[test]
    fn every_known_map_has_its_card() {
        let maps = Table::builtin().maps();
        assert_eq!(cards().len(), maps.len());
        for map in maps {
            let card = Card::of(map.id).unwrap_or_else(|| panic!("{} has no card", map.title));
            assert!(!card.author.contains('\\') && !card.description.contains('\t'), "{}", map.title);
            if let Some(file) = &card.ladder {
                assert!(file.first_season <= file.last_season && file.bytes > 0, "{}", map.title);
                assert!(file.md5.len() == 32 && file.md5.bytes().all(|b| b.is_ascii_hexdigit()), "{}", map.title);
                assert!(file.name.to_ascii_lowercase().ends_with(".scx") || file.name.to_ascii_lowercase().ends_with(".scm"));
            }
        }
        let now = maps.iter().filter(|m| Card::of(m.id).and_then(|c| c.ladder.as_ref()).is_some_and(|l| l.last_season == latest_season()));
        assert_eq!(now.count(), 9);
    }

    #[test]
    fn a_ladder_file_has_a_fixed_address() {
        let fate = Table::builtin().maps().iter().find(|m| m.title == "Colorless Fate 1.1").unwrap();
        let card = Card::of(fate.id).unwrap();
        assert_eq!(card.author, "Waldstein");
        assert_eq!(
            card.ladder.as_ref().unwrap().url(),
            "https://scrassets.classic.blizzard.com/maps/S1/matchmaking/1v1/1a95e7991c66dfd7d8b186a052ae222c.map"
        );
    }
}

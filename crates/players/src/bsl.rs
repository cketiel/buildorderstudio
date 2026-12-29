//! The ranking of the Bombastic Starleague, as its own site shows it.

use std::time::SystemTime;

use replay::header::Race;
use support::json::Value;

use crate::country::Country;
use crate::{AnswerError, count, game, read, time};

/// Where the ranking is: one answer with every player.
pub const RANKING_URL: &str = "https://zk64gelb20.execute-api.us-east-1.amazonaws.com/dev/v1/rankings?type=rating";

/// An active player of the league.
#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    /// The name the league knows them by, unique and fixed.
    pub id: String,
    /// The name they play with.
    pub name: String,
    /// Other names they have played with.
    pub other_names: Vec<String>,
    /// Their race; none for those who play random.
    pub race: Option<Race>,
    /// Where they are from.
    pub country: Option<Country>,
    /// Their rating now.
    pub rating: u32,
    /// The highest rating they have had.
    pub peak: u32,
    /// Games won.
    pub wins: u32,
    /// Games lost.
    pub losses: u32,
    /// What their last match added to the rating, or took from it.
    pub last_change: Option<f64>,
    /// When they last played.
    pub last_played: Option<SystemTime>,
}

/// Reads the ranking: the active players, from first to last.
///
/// # Errors
///
/// [`AnswerError`] when the answer is not the ranking.
pub fn ranking(answer: &[u8]) -> Result<Vec<Player>, AnswerError> {
    let Value::Array(rows) = read(answer)? else { return Err(AnswerError::Unexpected) };
    let mut players: Vec<(u32, Player)> =
        rows.iter().filter(|r| r.get("active") == Some(&Value::Bool(true))).filter_map(|r| Some((count(r, "rank")?, player(r)?))).collect();
    if players.is_empty() {
        return Err(AnswerError::Unexpected);
    }
    players.sort_by_key(|(rank, _)| *rank);
    Ok(players.into_iter().map(|(_, player)| player).collect())
}

fn player(row: &Value) -> Option<Player> {
    let rating = count(row, "rating")?;
    let other_names = match row.get("aka") {
        Some(Value::Array(names)) => names.iter().filter_map(|n| if let Value::String(n) = n { Some(n.clone()) } else { None }).collect(),
        _ => Vec::new(),
    };
    Some(Player {
        id: row.str("playerId")?.to_owned(),
        name: row.str("playerName")?.to_owned(),
        other_names,
        race: row.str("race").and_then(game::race),
        country: row.str("country").and_then(Country::from_code),
        rating,
        peak: count(row, "peak").unwrap_or(rating),
        wins: count(row, "wins").unwrap_or(0),
        losses: count(row, "losses").unwrap_or(0),
        last_change: row.number("lastChange"),
        last_played: row.str("lastPlayedAt").and_then(time::from_iso),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_active_players_are_ranked() {
        let answer = br#"[
            {"rank": 3, "playerId": "c", "playerName": "Third", "race": "RANDOM", "country": "???", "rating": 1999.6, "active": true},
            {"rank": 2, "playerId": "b", "playerName": "Away", "race": "ZERG", "country": "PER", "rating": 2100, "active": false},
            {"rank": 1, "playerId": "a", "playerName": "First", "race": "PROTOSS", "country": "POL", "rating": 2642, "peak": 2662,
             "wins": 278, "losses": 64, "lastChange": -14.1, "lastPlayedAt": "2026-12-20T22:46:51.804659Z", "active": true, "aka": ["1st"]}
        ]"#;
        let players = ranking(answer).unwrap();
        assert_eq!(players.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["First", "Third"]);
        assert_eq!((players[0].race, players[0].wins, players[0].peak), (Some(Race::Protoss), 278, 2662));
        assert_eq!(players[0].other_names, ["1st"]);
        assert!(players[0].last_played.is_some() && players[0].country.is_some());
        assert_eq!((players[1].race, players[1].rating, players[1].peak, players[1].country), (None, 2000, 2000, None));
    }

    #[test]
    fn another_answer_is_an_error() {
        assert!(ranking(b"{\"message\": \"Forbidden\"}").is_err());
        assert!(ranking(b"[]").is_err());
    }
}

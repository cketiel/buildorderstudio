//! `ShieldBattery`: its 1v1 ladder, the games of its players and their replays. All of it is public.

use std::collections::HashMap;
use std::time::{Duration, SystemTime};

use replay::header::Race;
use support::json::Value;

use crate::game::{self, Format, Game, Outcome, Rival, Server};
use crate::{AnswerError, count, percent_encode, read, time, to_whole, whole};

/// Where the 1v1 ladder of the season is: one answer with every player.
pub const LADDER_URL: &str = "https://shieldbattery.net/api/1/ladder/1v1";
/// Where the site keeps the replays; an address elsewhere is not followed.
const REPLAYS: &str = "https://cdn.shieldbattery.net/";

/// Where a player is on the 1v1 ladder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// The name of the account.
    pub name: String,
    /// Place among everyone.
    pub rank: u32,
    /// Matchmaking rating.
    pub rating: u32,
    /// Games won this season.
    pub wins: u32,
    /// Games lost this season.
    pub losses: u32,
    /// The race they play most.
    pub race: Option<Race>,
}

/// The 1v1 ladder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ladder {
    /// The season, as the site names it.
    pub season: String,
    /// The number of the season.
    season_id: Option<u32>,
    /// The players by the name of their account, in lower case.
    standings: HashMap<String, Standing>,
}

impl Ladder {
    /// Reads the ladder.
    ///
    /// # Errors
    ///
    /// [`AnswerError`] when the answer is not a ladder.
    pub fn read(answer: &[u8]) -> Result<Self, AnswerError> {
        let answer = read(answer)?;
        let names = names(&answer);
        let Some(Value::Array(rows)) = answer.get("players") else { return Err(AnswerError::Unexpected) };
        let standing = |row: &Value| {
            let played = |race: &str| count(row, &format!("{race}Wins")).unwrap_or(0) + count(row, &format!("{race}Losses")).unwrap_or(0);
            let races = [(Race::Protoss, played("p")), (Race::Terran, played("t")), (Race::Zerg, played("z"))];
            Some(Standing {
                name: (*names.get(&id(row, "userId")?)?).to_owned(),
                rank: count(row, "rank")?,
                rating: count(row, "rating")?,
                wins: count(row, "wins")?,
                losses: count(row, "losses")?,
                race: races.into_iter().max_by_key(|(_, games)| *games).filter(|(_, games)| *games > 0).map(|(race, _)| race),
            })
        };
        let standings = rows.iter().filter_map(standing).map(|s| (s.name.to_lowercase(), s)).collect();
        let season = answer.get("season");
        Ok(Self {
            season: season.and_then(|s| s.str("name")).unwrap_or_default().to_owned(),
            season_id: season.and_then(|s| count(s, "id")),
            standings,
        })
    }

    /// Where the ladder of the season before is: a season that has just begun has hardly anyone.
    pub fn previous_url(&self) -> Option<String> {
        let previous = self.season_id?.checked_sub(1).filter(|id| *id > 0)?;
        Some(format!("{LADDER_URL}/{previous}"))
    }

    /// The place of an account, if it has played this season.
    pub fn of(&self, account: &str) -> Option<&Standing> {
        self.standings.get(&account.to_lowercase())
    }
}

/// An account, by the number the site gives it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct UserId(u64);

fn id(row: &Value, key: &str) -> Option<UserId> {
    whole(row, key).map(UserId)
}

/// The names of the accounts an answer speaks of.
fn names(answer: &Value) -> HashMap<UserId, &str> {
    match answer.get("users") {
        Some(Value::Array(users)) => users.iter().filter_map(|u| Some((id(u, "id")?, u.str("name")?))).collect(),
        _ => HashMap::new(),
    }
}

/// Some of the games of a player, from the latest on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Page {
    /// The games, the latest first.
    pub games: Vec<Game>,
    /// How many the site sent: the next page starts after them. It looks for a part of the name, so some of them can be
    /// of other players, and are not in `games`.
    pub sent: usize,
    /// When the oldest of those sent was played: every later game of the player has been read.
    pub reached: Option<SystemTime>,
    /// There are more after these.
    pub has_more: bool,
}

/// Some games to ask the site for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    /// The account that played them.
    pub account: String,
    /// Only those of a format.
    pub format: Option<Format>,
    /// How many of them, from the latest on, are not wanted.
    pub skip: usize,
}

impl Query {
    /// Where the games are.
    pub fn url(&self) -> String {
        let format = self.format.map_or(String::new(), |f| format!("&format={}", f.name()));
        format!("https://shieldbattery.net/api/1/games/list?playerName={}&offset={}{format}", percent_encode(&self.account), self.skip)
    }
}

/// Where a game is: its replay's address is good for a day, and is asked for again after that.
pub fn game_url(game: &str) -> String {
    format!("https://shieldbattery.net/api/1/games/{}", percent_encode(game))
}

/// Reads the games of an account.
///
/// # Errors
///
/// [`AnswerError`] when the answer is not a list of games.
pub fn games(answer: &[u8], account: &str) -> Result<Page, AnswerError> {
    let answer = read(answer)?;
    let Some(Value::Array(rows)) = answer.get("games") else { return Err(AnswerError::Unexpected) };
    let names = names(&answer);
    let texts = |list: &str, key: &str, value: &str| -> HashMap<String, String> {
        match answer.get(list) {
            Some(Value::Array(rows)) => rows.iter().filter_map(|r| Some((r.str(key)?.to_owned(), r.str(value)?.to_owned()))).collect(),
            _ => HashMap::new(),
        }
    };
    let (maps, replays) = (texts("maps", "id", "name"), texts("replays", "gameId", "url"));
    let started = |row: &Value| whole(row, "startTime").and_then(time::from_millis);
    let user = names.iter().find(|(_, name)| name.eq_ignore_ascii_case(account)).map(|(id, _)| *id);
    let game = |row: &Value| {
        let user = user?;
        let game_id = row.str("id")?.to_owned();
        let Some(Value::Array(teams)) = row.get("config")?.get("teams") else { return None };
        // Who chose random is known by what they got.
        let played = |player: &Value, who| {
            let got = || result_of(row, who).and_then(|r| r.str("race")).and_then(game::race);
            player.str("race").and_then(game::race).or_else(got)
        };
        let mut race = None;
        let (mut allies, mut rivals) = (Vec::new(), Vec::new());
        let mut plays = false;
        for team in teams.iter().filter_map(|t| if let Value::Array(t) = t { Some(t) } else { None }) {
            let is_own = team.iter().any(|p| id(p, "id") == Some(user));
            plays |= is_own;
            for player in team {
                let Some(who) = id(player, "id") else { continue };
                if who == user {
                    race = played(player, who);
                } else if let Some(name) = names.get(&who) {
                    // Without teams, everyone comes in the same one.
                    let side = if is_own && teams.len() > 1 { &mut allies } else { &mut rivals };
                    side.push(Rival { name: (*name).to_owned(), race: played(player, who) });
                }
            }
        }
        if !plays {
            return None;
        }
        let result = result_of(row, user);
        Some(Game {
            server: Server::ShieldBattery,
            started: started(row),
            map: row.str("mapId").and_then(|m| maps.get(m)).map_or(String::new(), |m| game::plain(m)),
            race,
            allies,
            rivals,
            length: whole(row, "gameLength").filter(|n| *n > 0).map(Duration::from_millis),
            outcome: match result.and_then(|r| r.str("result")) {
                Some("win") => Outcome::Win,
                Some("loss") => Outcome::Loss,
                _ => Outcome::Unknown,
            },
            replay: replays.get(&game_id).filter(|url| url.starts_with(REPLAYS)).cloned(),
            id: game_id,
        })
    };
    let games: Vec<Game> = rows.iter().filter_map(game).collect();
    let reached = rows.iter().filter_map(started).min();
    Ok(Page { games, sent: rows.len(), reached, has_more: answer.get("hasMoreGames") == Some(&Value::Bool(true)) })
}

/// What the site says of a player at the end of a game.
fn result_of(row: &Value, user: UserId) -> Option<&Value> {
    let Value::Array(results) = row.get("results")? else { return None };
    results.iter().find_map(|r| match r {
        Value::Array(pair) => match pair.as_slice() {
            [Value::Number(who), result] if to_whole(*who) == Some(user.0) => Some(result),
            _ => None,
        },
        _ => None,
    })
}

/// Reads where the replay of a game is, from the answer about the game.
///
/// # Errors
///
/// [`AnswerError`] when the answer is not a game with a replay.
pub fn replay(answer: &[u8]) -> Result<String, AnswerError> {
    let answer = read(answer)?;
    let url = answer.get("replay").and_then(|r| r.str("url")).filter(|url| url.starts_with(REPLAYS));
    url.map(str::to_owned).ok_or(AnswerError::Unexpected)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LADDER: &[u8] = br#"{"totalCount": 2, "season": {"id": 11, "name": "2026 - Season 2"},
        "players": [
            {"rank": 1, "userId": 7, "rating": 2618.3, "wins": 163, "losses": 34, "pWins": 162, "pLosses": 34, "rWins": 1},
            {"rank": 2, "userId": 8, "rating": 1500, "wins": 0, "losses": 0}],
        "users": [{"id": 7, "name": "First"}, {"id": 8, "name": "Second"}]}"#;

    #[test]
    fn a_place_is_found_by_the_account() {
        let ladder = Ladder::read(LADDER).unwrap();
        assert_eq!(ladder.season, "2026 - Season 2");
        let first = ladder.of("FIRST").unwrap();
        assert_eq!((first.rank, first.rating, first.wins, first.race), (1, 2618, 163, Some(Race::Protoss)));
        assert_eq!(ladder.of("second").unwrap().race, None);
        assert_eq!(ladder.of("nobody"), None);
        assert_eq!(ladder.previous_url().as_deref(), Some("https://shieldbattery.net/api/1/ladder/1v1/10"));
        assert!(Ladder::read(b"{}").is_err());
    }

    const GAMES: &[u8] = br#"{"games": [
            {"id": "g1", "startTime": 1798468773358, "mapId": "m1", "gameLength": 676536,
             "config": {"teams": [[{"id": 7, "race": "r", "isComputer": false}, {"id": 8, "race": "p", "isComputer": false}]]},
             "results": [[7, {"race": "t", "result": "win"}], [8, {"race": "p", "result": "loss"}]]},
            {"id": "g2", "startTime": 1798460000000, "mapId": "m2", "gameLength": null, "results": null,
             "config": {"teams": [[{"id": 7, "race": "t"}, {"id": 9, "race": "z"}], [{"id": 8, "race": "p"}, {"id": 10, "race": "p"}]]}}],
        "maps": [{"id": "m1", "name": "Masquerade 0.91"}],
        "users": [{"id": 7, "name": "First"}, {"id": 8, "name": "Second"}, {"id": 9, "name": "Third"}, {"id": 10, "name": "Fourth"}],
        "hasMoreGames": true,
        "replays": [{"gameId": "g1", "url": "https://cdn.shieldbattery.net/replays/x.rep?s=1"},
                    {"gameId": "g2", "url": "https://elsewhere.example/x.rep"}]}"#;

    #[test]
    fn games_are_read_from_the_side_of_the_player() {
        let page = games(GAMES, "first").unwrap();
        assert!(page.has_more && page.sent == 2);
        let game = &page.games[0];
        assert_eq!((game.race, game.rival_race(), game.outcome), (Some(Race::Terran), Some(Race::Protoss), Outcome::Win));
        assert_eq!((game.map.as_str(), game.length), ("Masquerade 0.91", Some(Duration::from_millis(676_536))));
        assert_eq!(game.replay.as_deref(), Some("https://cdn.shieldbattery.net/replays/x.rep?s=1"));
        let game = &games(GAMES, "second").unwrap().games[0];
        // The rival chose random, and got Terran.
        assert_eq!((game.outcome, game.rival_race()), (Outcome::Loss, Some(Race::Terran)));
    }

    #[test]
    fn a_game_of_teams_has_no_rival_race_and_a_strange_address_is_not_followed() {
        let game = &games(GAMES, "First").unwrap().games[1];
        assert_eq!((game.rivals.len(), game.rival_race(), game.outcome), (2, None, Outcome::Unknown));
        assert_eq!((game.allies[0].name.as_str(), game.format()), ("Third", Some(Format::TwoVsTwo)));
        assert_eq!((game.replay.as_deref(), game.length), (None, None));
    }

    #[test]
    fn games_of_others_with_a_longer_name_are_left_out() {
        let page = games(GAMES, "Third").unwrap();
        assert_eq!((page.games.len(), page.games[0].id.as_str(), page.sent), (1, "g2", 2));
        let page = games(GAMES, "Fir").unwrap();
        assert_eq!((page.games.len(), page.sent, page.has_more), (0, 2, true));
        assert_eq!(page.reached, time::from_millis(1_798_460_000_000));
    }

    #[test]
    fn an_unknown_account_has_no_games() {
        let page = games(br#"{"games":[],"maps":[],"users":[],"hasMoreGames":false,"replays":[]}"#, "x").unwrap();
        assert_eq!(page, Page::default());
        assert!(games(br#"{"error": "Too Many Requests"}"#, "x").is_err());
    }

    #[test]
    fn the_replay_of_one_game_is_found() {
        assert_eq!(
            replay(br#"{"replay": {"url": "https://cdn.shieldbattery.net/a.rep"}}"#).unwrap(),
            "https://cdn.shieldbattery.net/a.rep"
        );
        assert!(replay(br#"{"game": {}}"#).is_err());
        let query = Query { account: "a b".into(), format: None, skip: 40 };
        assert_eq!(query.url(), "https://shieldbattery.net/api/1/games/list?playerName=a%20b&offset=40");
        let query = Query { format: Some(Format::TwoVsTwo), ..query };
        assert!(query.url().ends_with("&offset=40&format=2v2"));
    }
}

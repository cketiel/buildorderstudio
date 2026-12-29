//! Battle.net, as the running game sees it.
//!
//! While StarCraft: Remastered is open and signed in, it answers questions on this PC (`127.0.0.1`), on a port
//! that changes each time. Asking for one nick of an account gives them all, and its latest games. Where the
//! replay of a game is has to be asked for game by game; the file itself is public.

use std::fmt;
use std::time::Duration;

use replay::header::Race;
use support::json::Value;

use crate::country::Country;
use crate::game::{self, Game, Outcome, Rival, Server};
use crate::{AnswerError, count, percent_encode, read, time};

/// Asked to know whether a port is the game's.
pub const GATEWAYS_PATH: &str = "/web-api/v1/gateway";
/// Where the game keeps the replays; an address elsewhere is not followed.
const REPLAYS: &str = "https://storage.googleapis.com/starcraft-user-uploads-prod/";

/// A gateway of Battle.net: the same nick can belong to someone else on another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Gateway(u8);

impl Gateway {
    /// Every gateway, those with more players first.
    pub const ALL: [Gateway; 5] = [Self(30), Self(10), Self(11), Self(20), Self(45)];

    /// Reads the number Battle.net gives it.
    pub fn from_number(number: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.0 == number)
    }
}

impl fmt::Display for Gateway {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            10 => "U.S. West",
            11 => "U.S. East",
            20 => "Europe",
            30 => "Korea",
            _ => "Asia",
        })
    }
}

/// A nick on a gateway.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Toon {
    /// The nick.
    pub name: String,
    /// The gateway it is on.
    pub gateway: Gateway,
}

impl Toon {
    /// What the game is asked for to know the account of a nick.
    pub fn profile_path(&self) -> String {
        format!("/web-api/v2/aurora-profile-by-toon/{}/{}?request_flags=scr_profile", percent_encode(&self.name), self.gateway.0)
    }
}

/// An account of Battle.net.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Profile {
    /// Every nick it has.
    pub toons: Vec<Toon>,
    /// The country of the account.
    pub country: Option<Country>,
    /// Its standings on the ladder of the season, the highest first.
    pub standings: Vec<Standing>,
    /// The highest rating any of its nicks has had on the ladder.
    pub peak: Option<u32>,
    /// Games finished on Battle.net with any of its nicks, of every kind.
    pub played: u64,
    /// Its latest games, the latest first.
    pub games: Vec<Game>,
}

/// Where a nick is on the ladder of the season.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// The nick.
    pub toon: String,
    /// Matchmaking rating.
    pub rating: u32,
    /// Games won.
    pub wins: u32,
    /// Games lost.
    pub losses: u32,
}

/// The number the game gives the 1v1 ladder.
const MODE_1V1: u32 = 1;

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    match value.get(key) {
        Some(Value::Array(rows)) => rows,
        _ => &[],
    }
}

/// Reads an account; `None` when nobody has that nick.
///
/// # Errors
///
/// [`AnswerError`] when the answer is not an account.
pub fn profile(answer: &[u8]) -> Result<Option<Profile>, AnswerError> {
    let answer = read(answer)?;
    if crate::whole(&answer, "aurora_id").ok_or(AnswerError::Unexpected)? == 0 {
        return Ok(None);
    }
    let toon = |row: &Value| {
        let gateway = count(row, "gateway_id").and_then(|n| Gateway::from_number(u8::try_from(n).ok()?))?;
        Some(Toon { name: row.str("toon")?.to_owned(), gateway })
    };
    let toons: Vec<Toon> = list(&answer, "toons").iter().filter_map(toon).collect();
    let season = count(&answer, "matchmaked_current_season");
    let standing = |row: &Value| {
        let is_now = count(row, "season_id") == season && count(row, "game_mode_id") == Some(MODE_1V1);
        let standing = Standing {
            toon: row.str("toon")?.to_owned(),
            rating: count(row, "rating")?,
            wins: count(row, "wins").unwrap_or(0),
            losses: count(row, "losses").unwrap_or(0),
        };
        (is_now && standing.wins + standing.losses > 0).then_some(standing)
    };
    let mut standings: Vec<Standing> = list(&answer, "matchmaked_stats").iter().filter_map(standing).collect();
    standings.sort_by_key(|s| std::cmp::Reverse(s.rating));
    let country = answer.str("country_code").and_then(Country::from_code);
    let ladder = list(&answer, "matchmaked_stats").iter().filter(|row| count(row, "game_mode_id") == Some(MODE_1V1));
    let peak = ladder.filter_map(|row| count(row, "highest_rating")).max().filter(|rating| *rating > 0);
    let played = list(&answer, "stats").iter().filter_map(|row| row.get("raw")).map(played).sum();
    let games = games(&answer, &toons);
    Ok(Some(Profile { toons, country, standings, peak, played, games }))
}

/// The games a nick has won and lost with every race. The game writes some of its counts as text.
fn played(raw: &Value) -> u64 {
    let keys = ["protoss", "terran", "zerg"].into_iter().flat_map(|race| ["wins", "losses"].map(|end| format!("{race}_{end}_sum")));
    keys.filter_map(|key| crate::whole(raw, &key).or_else(|| raw.str(&key)?.parse().ok())).sum()
}

/// The games of an account: those with their result, and those only their replay is known of.
fn games(answer: &Value, toons: &[Toon]) -> Vec<Game> {
    let is_own = |name: &str| toons.iter().any(|t| t.name.eq_ignore_ascii_case(name));
    // Games are numbered as they are played: that puts in order those without a date.
    let mut games: Vec<(u64, Game)> = list(answer, "game_results").iter().filter_map(|row| result(row, is_own)).collect();
    for row in list(answer, "replays") {
        if let Some((number, game)) = saved(row, is_own)
            && games.iter().all(|(n, g)| *n != number && g.id != game.id)
        {
            games.push((number, game));
        }
    }
    games.sort_by_key(|(number, _)| std::cmp::Reverse(*number));
    games.into_iter().map(|(_, game)| game).filter(|g| !g.rivals.is_empty()).collect()
}

/// A game with its result. Those against the computer have no rivals.
fn result(row: &Value, is_own: impl Fn(&str) -> bool) -> Option<(u64, Game)> {
    let number: u64 = row.str("game_id")?.parse().ok()?;
    let mut own = None;
    let mut rivals = Vec::new();
    for player in list(row, "players") {
        let (Some(name), Some(attributes)) = (player.str("toon").filter(|n| !n.is_empty()), player.get("attributes")) else { continue };
        if attributes.str("type") != Some("player") {
            continue;
        }
        let race = attributes.str("race").and_then(game::race);
        if own.is_none() && is_own(name) {
            own = Some((player, race));
        } else {
            rivals.push(Rival { name: name.to_owned(), race });
        }
    }
    let (player, race) = own?;
    let seconds = race_key(race).and_then(|key| player.get("stats")?.str(&format!("{key}_play_time"))?.parse().ok());
    let guid = row.str("match_guid").filter(|g| !g.is_empty());
    Some((
        number,
        Game {
            server: Server::BattleNet,
            id: guid.map_or_else(|| number.to_string(), str::to_owned),
            started: row.str("create_time").and_then(|t| t.parse::<u64>().ok()?.checked_mul(1000)).and_then(time::from_millis),
            map: row.get("attributes").and_then(|a| a.str("mapName")).map_or(String::new(), game::plain),
            race,
            allies: Vec::new(),
            rivals,
            length: seconds.map(Duration::from_secs),
            outcome: match player.str("result") {
                Some("win") => Outcome::Win,
                Some("loss") => Outcome::Loss,
                _ => Outcome::Unknown,
            },
            replay: None,
        },
    ))
}

fn race_key(race: Option<Race>) -> Option<&'static str> {
    match race? {
        Race::Protoss => Some("protoss"),
        Race::Terran => Some("terran"),
        Race::Zerg => Some("zerg"),
        Race::Other(_) => None,
    }
}

/// A game known only by its replay.
fn saved(row: &Value, is_own: impl Fn(&str) -> bool) -> Option<(u64, Game)> {
    let id = row.str("link").filter(|l| !l.is_empty())?;
    let attributes = row.get("attributes")?;
    let races = attributes.str("replay_player_races").unwrap_or_default();
    let mut race = None;
    let mut rivals = Vec::new();
    let mut is_there = false;
    for (name, played) in attributes.str("replay_player_names")?.split(',').zip(races.split(',').chain(std::iter::repeat(""))) {
        if !is_there && is_own(name) {
            (is_there, race) = (true, game::race(played));
        } else if !name.is_empty() {
            rivals.push(Rival { name: name.to_owned(), race: game::race(played) });
        }
    }
    let game = Game {
        server: Server::BattleNet,
        id: id.to_owned(),
        started: None,
        map: attributes.str("map_title").map_or(String::new(), game::plain),
        race,
        allies: Vec::new(),
        rivals,
        length: None,
        outcome: Outcome::Unknown,
        replay: None,
    };
    // A ladder game is numbered by its name alone: without its result, it is left for last.
    is_there.then(|| (id.parse().unwrap_or(0), game))
}

/// What the game is asked for to know where the replay of a game is.
pub fn match_path(game: &str) -> String {
    format!("/web-api/v1/matchmaker-gameinfo-playerinfo/{}", percent_encode(game))
}

/// Reads where the replay of a game is; `None` when it is not kept any more.
///
/// # Errors
///
/// [`AnswerError`] when the answer is not about a game.
pub fn replay(answer: &[u8]) -> Result<Option<String>, AnswerError> {
    let answer = read(answer)?;
    let Some(Value::Array(replays)) = answer.get("replays") else { return Err(AnswerError::Unexpected) };
    Ok(replays.iter().filter_map(|r| r.str("url")).find(|url| url.starts_with(REPLAYS)).map(str::to_owned))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROFILE: &[u8] = br#"{"aurora_id": 5, "country_code": "KOR", "matchmaked_current_season": 20,
        "toons": [{"toon": "Nick", "gateway_id": 30}, {"toon": "Other]", "gateway_id": 45}, {"toon": "x", "gateway_id": 99}],
        "matchmaked_stats": [
            {"season_id": 20, "game_mode_id": 1, "toon": "Other]", "rating": 1900, "wins": 3, "losses": 1},
            {"season_id": 20, "game_mode_id": 1, "toon": "Nick", "rating": 2500, "highest_rating": 2600, "wins": 30, "losses": 10},
            {"season_id": 18, "game_mode_id": 1, "toon": "Nick", "rating": 2900, "highest_rating": 2950, "wins": 30, "losses": 10}],
        "stats": [{"raw": {"terran_wins_sum": "30", "terran_losses_sum": 12}}, {"raw": {"zerg_wins_sum": 1}}],
        "game_results": [
            {"game_id": "100", "match_guid": "MM-1", "create_time": "1794302229", "attributes": {"mapName": "\u0007R\u0006adeon"},
             "players": [{"toon": "", "attributes": {}, "result": "undecided"},
                {"toon": "Nick", "attributes": {"type": "player", "race": "terran"}, "result": "win", "stats": {"terran_play_time": "628"}},
                {"toon": "Rival", "attributes": {"type": "player", "race": "zerg"}, "result": "loss", "stats": {}}]},
            {"game_id": "300", "match_guid": "", "create_time": "1794309999", "attributes": {"mapName": "Training"},
             "players": [{"toon": "Nick", "attributes": {"type": "player", "race": "terran"}, "result": "draw", "stats": {}},
                {"toon": "Computer", "attributes": {"type": "ai", "race": "zerg"}, "result": "undecided", "stats": {}}]}],
        "replays": [
            {"link": "MM-1", "attributes": {"map_title": "Radeon", "replay_player_names": "Nick,Rival", "replay_player_races": "T,Z"}},
            {"link": "200", "attributes": {"map_title": "Knock", "replay_player_names": "Rival,NICK", "replay_player_races": "P,T"}}]}"#;

    #[test]
    fn an_account_has_every_nick_and_the_season_standings() {
        let profile = profile(PROFILE).unwrap().unwrap();
        assert_eq!(profile.toons.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Nick", "Other]"]);
        assert_eq!(profile.toons[1].gateway.to_string(), "Asia");
        assert_eq!(profile.standings.iter().map(|s| s.rating).collect::<Vec<_>>(), [2500, 1900]);
        assert_eq!((profile.peak, profile.played), (Some(2950), 43));
        assert_eq!(profile.country, Country::from_code("KOR"));
    }

    #[test]
    fn games_come_once_in_order_without_those_against_the_computer() {
        let games = profile(PROFILE).unwrap().unwrap().games;
        assert_eq!(games.iter().map(|g| g.id.as_str()).collect::<Vec<_>>(), ["200", "MM-1"]);
        assert_eq!((games[0].race, games[0].rival_race(), games[0].started), (Some(Race::Terran), Some(Race::Protoss), None));
        assert_eq!((games[1].outcome, games[1].length), (Outcome::Win, Some(Duration::from_secs(628))));
        assert_eq!(games[1].map, "Radeon");
    }

    #[test]
    fn a_nick_of_nobody_is_not_an_error() {
        assert_eq!(profile(br#"{"aurora_id": 0}"#).unwrap(), None);
        assert!(profile(br#"{"error": "Not Authorized"}"#).is_err());
    }

    #[test]
    fn only_the_address_of_the_store_of_replays_is_followed() {
        let answer = br#"{"replays": [{"url": "https://elsewhere.example/a"},
            {"url": "https://storage.googleapis.com/starcraft-user-uploads-prod/S1-replays/1/2/a.replay"}]}"#;
        assert!(replay(answer).unwrap().unwrap().ends_with("a.replay"));
        assert_eq!(replay(br#"{"replays": []}"#).unwrap(), None);
        assert!(replay(b"{}").is_err());
    }

    #[test]
    fn nicks_with_signs_are_asked_for_whole() {
        let toon = Toon { name: "[a]`b".to_owned(), gateway: Gateway::from_number(30).unwrap() };
        assert_eq!(toon.profile_path(), "/web-api/v2/aurora-profile-by-toon/%5Ba%5D%60b/30?request_flags=scr_profile");
    }
}

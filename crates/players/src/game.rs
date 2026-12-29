//! A game a player played, whichever server it was on.

use std::time::{Duration, SystemTime};

use replay::header::Race;

/// Where a game was played.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Server {
    /// `ShieldBattery`.
    ShieldBattery,
    /// Battle.net.
    BattleNet,
}

/// How a game ended for the player it is listed for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// They won.
    Win,
    /// They lost.
    Loss,
    /// Nobody won, or the server does not say.
    Unknown,
}

/// How many played on each side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// One against one.
    OneVsOne,
    /// Two against two.
    TwoVsTwo,
    /// Three against three.
    ThreeVsThree,
    /// Four against four.
    FourVsFour,
}

impl Format {
    /// Every format.
    pub const ALL: [Format; 4] = [Format::OneVsOne, Format::TwoVsTwo, Format::ThreeVsThree, Format::FourVsFour];

    /// Its name, as players write it.
    pub fn name(self) -> &'static str {
        match self {
            Format::OneVsOne => "1v1",
            Format::TwoVsTwo => "2v2",
            Format::ThreeVsThree => "3v3",
            Format::FourVsFour => "4v4",
        }
    }

    /// Players on each side.
    pub fn team_size(self) -> usize {
        match self {
            Format::OneVsOne => 1,
            Format::TwoVsTwo => 2,
            Format::ThreeVsThree => 3,
            Format::FourVsFour => 4,
        }
    }
}

/// Someone else in the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rival {
    /// Their name on the server.
    pub name: String,
    /// The race they played, when the server says it.
    pub race: Option<Race>,
}

/// A game as the server of the player lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    /// Where it was played.
    pub server: Server,
    /// The name the server knows it by.
    pub id: String,
    /// When it started; Battle.net does not say it of some.
    pub started: Option<SystemTime>,
    /// The name of the map, without the colours maps put in theirs.
    pub map: String,
    /// The race of the player it is listed for.
    pub race: Option<Race>,
    /// Those on their side, when the server says who they are.
    pub allies: Vec<Rival>,
    /// Everyone else who played.
    pub rivals: Vec<Rival>,
    /// How long it was.
    pub length: Option<Duration>,
    /// How it ended.
    pub outcome: Outcome,
    /// Where its replay is, when the list already says it.
    pub replay: Option<String>,
}

/// How long Battle.net keeps the replays, as seen in games of every age.
const BATTLENET_KEEPS: Duration = Duration::from_secs(30 * 24 * 60 * 60);

impl Game {
    /// Whether the server still keeps its replay, or may keep it.
    pub fn has_replay(&self, now: SystemTime) -> bool {
        match self.server {
            // The site gives the address with the game, while it keeps it.
            Server::ShieldBattery => self.replay.is_some(),
            Server::BattleNet => {
                let age = self.started.and_then(|started| now.duration_since(started).ok());
                age.is_none_or(|age| age < BATTLENET_KEEPS)
            }
        }
    }

    /// How many played on each side; `None` when the sides are not even. A game whose sides are not known is taken by
    /// how many played.
    pub fn format(&self) -> Option<Format> {
        let (own, others) = (self.allies.len() + 1, self.rivals.len());
        let is_it = |format: &Format| {
            let size = format.team_size();
            (own == size && others == size) || (own == 1 && others + 1 == size * 2)
        };
        Format::ALL.into_iter().find(is_it)
    }

    /// The race of the only rival, in a game of two.
    pub fn rival_race(&self) -> Option<Race> {
        match self.rivals.as_slice() {
            [rival] if self.allies.is_empty() => rival.race,
            _ => None,
        }
    }
}

/// The race a server names, by its first letter.
pub(crate) fn race(name: &str) -> Option<Race> {
    match name.as_bytes().first()?.to_ascii_lowercase() {
        b'p' => Some(Race::Protoss),
        b't' => Some(Race::Terran),
        b'z' => Some(Race::Zerg),
        _ => None,
    }
}

/// A name without the codes that colour it in the game.
pub(crate) fn plain(name: &str) -> String {
    name.chars().filter(|c| !c.is_control() && *c != '\u{fffd}').collect::<String>().trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blank(server: Server) -> Game {
        Game {
            server,
            id: String::new(),
            started: None,
            map: String::new(),
            race: None,
            allies: Vec::new(),
            rivals: Vec::new(),
            length: None,
            outcome: Outcome::Unknown,
            replay: None,
        }
    }

    #[test]
    fn the_colours_of_a_name_are_not_read() {
        assert_eq!(plain("\u{7}R\u{6}a\u{7}d\u{6}e\u{7}o\u{6}n \u{5}1.2"), "Radeon 1.2");
        assert_eq!(plain("컨\u{fffd}"), "컨");
    }

    #[test]
    fn races_are_told_by_their_letter() {
        assert_eq!(
            [race("PROTOSS"), race("t"), race("zerg"), race("random"), race("")],
            [Some(Race::Protoss), Some(Race::Terran), Some(Race::Zerg), None, None]
        );
    }

    #[test]
    fn a_format_needs_even_sides_or_an_even_count() {
        let some = |count| vec![Rival { name: String::new(), race: None }; count];
        let format = |allies, rivals| Game { allies: some(allies), rivals: some(rivals), ..blank(Server::BattleNet) }.format();
        assert_eq!([format(0, 1), format(1, 2), format(2, 3)], [Format::OneVsOne, Format::TwoVsTwo, Format::ThreeVsThree].map(Some));
        assert_eq!([format(0, 3), format(0, 7)], [Format::TwoVsTwo, Format::FourVsFour].map(Some));
        assert_eq!([format(0, 0), format(0, 2), format(1, 1)], [None; 3]);
    }

    #[test]
    fn servers_forget_replays() {
        let day = Duration::from_secs(24 * 60 * 60);
        let now = SystemTime::UNIX_EPOCH + day * 1000;
        let game = |server, days: u32| Game { started: Some(now - day * days), ..blank(server) };
        assert!(game(Server::BattleNet, 22).has_replay(now) && !game(Server::BattleNet, 31).has_replay(now));
        assert!(!game(Server::ShieldBattery, 1).has_replay(now));
        assert!(Game { replay: Some("https://x".into()), ..game(Server::ShieldBattery, 300) }.has_replay(now));
        assert!(Game { started: None, ..game(Server::BattleNet, 0) }.has_replay(now));
    }
}

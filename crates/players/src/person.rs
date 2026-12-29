//! Who is who: the players the program knows and their accounts on each server.
//!
//! The accounts of Battle.net come from Battle.net itself: asking for one nick gives every nick of the account,
//! and one of them carries the name the player is known by; the few accounts without such a nick are marked. Those
//! of `ShieldBattery` are known, or have one of those nicks, or the name of the player.

use std::sync::OnceLock;

use replay::header::Race;

use crate::battlenet::{Gateway, Toon};
use crate::game;

/// An account of Battle.net, by the nicks it had when the table was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// Its nicks; never empty.
    pub toons: Vec<Toon>,
    /// None of its nicks carries the name of the player: it is said to be theirs, and nothing in it confirms it.
    pub is_unconfirmed: bool,
}

/// How an account of `ShieldBattery` is known to be of a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// It is public.
    Known,
    /// It has one of the nicks of their account of Battle.net.
    SameNick,
    /// It has the name and the race of the player: it can be of someone else.
    SameName,
}

/// A known player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// The name they are known by.
    pub nick: String,
    /// Their name in Korean; empty for the players of the league and when it is not known for certain.
    pub name: String,
    /// The name the Bombastic Starleague knows them by; empty for those who are not in it.
    pub league_id: String,
    /// Their race; none for those who play random.
    pub race: Option<Race>,
    /// Their accounts on `ShieldBattery`.
    pub shieldbattery: Vec<String>,
    /// How those accounts are known to be theirs.
    pub basis: Basis,
    /// Their accounts on Battle.net.
    pub battlenet: Vec<Account>,
}

impl Person {
    /// Whether they are one of the Korean professionals.
    pub fn is_korean(&self) -> bool {
        self.league_id.is_empty()
    }

    /// Whether any of their names has a text in it, given in lower case.
    pub fn is_called(&self, text: &str) -> bool {
        let toons = self.battlenet.iter().flat_map(|a| &a.toons).map(|t| &t.name);
        [&self.nick, &self.name].into_iter().chain(&self.shieldbattery).chain(toons).any(|n| n.to_lowercase().contains(text))
    }
}

/// The known players.
pub fn all() -> &'static [Person] {
    static PEOPLE: OnceLock<Vec<Person>> = OnceLock::new();
    PEOPLE.get_or_init(|| {
        include_str!("../data/players.tsv").lines().filter(|l| !l.is_empty() && !l.starts_with('#')).filter_map(person).collect()
    })
}

/// The player of the league with that id.
pub fn of_league(id: &str) -> Option<&'static Person> {
    all().iter().find(|p| !id.is_empty() && p.league_id == id)
}

/// Reads a line of the table. Nicks have no spaces: they separate them, and ` / ` separates accounts.
fn person(line: &str) -> Option<Person> {
    let [nick, name, league_id, race, shieldbattery, basis, battlenet, unconfirmed] =
        line.split('\t').collect::<Vec<_>>().try_into().ok()?;
    let toon = |text: &str| {
        let (gateway, name) = text.split_once(':')?;
        Some(Toon { name: name.to_owned(), gateway: Gateway::from_number(gateway.parse().ok()?)? })
    };
    let accounts = battlenet.split(" / ").filter(|a| !a.is_empty());
    Some(Person {
        nick: nick.to_owned(),
        name: name.to_owned(),
        league_id: league_id.to_owned(),
        race: game::race(race),
        shieldbattery: shieldbattery.split_whitespace().map(str::to_owned).collect(),
        basis: match basis {
            "deduced" => Basis::SameNick,
            "same-name" => Basis::SameName,
            _ => Basis::Known,
        },
        battlenet: accounts
            .map(|a| Some(Account { toons: a.split(' ').map(toon).collect::<Option<_>>()?, is_unconfirmed: unconfirmed == "unconfirmed" }))
            .collect::<Option<_>>()?,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn every_line_of_the_table_is_read() {
        let lines = include_str!("../data/players.tsv").lines().filter(|l| !l.is_empty() && !l.starts_with('#')).count();
        assert_eq!(all().len(), lines);
        assert!(all().iter().all(|p| p.battlenet.iter().all(|a| !a.toons.is_empty())));
        assert!(all().iter().all(|p| !p.nick.is_empty()));
    }

    #[test]
    fn an_account_belongs_to_one_player() {
        let mut seen = HashSet::new();
        for person in all() {
            for account in &person.shieldbattery {
                assert!(seen.insert(account.to_lowercase()), "{account} is twice");
            }
            for toon in person.battlenet.iter().flat_map(|a| &a.toons) {
                assert!(seen.insert(format!("{}:{}", toon.gateway, toon.name.to_lowercase())), "{} is twice", toon.name);
            }
        }
    }

    #[test]
    fn a_player_is_found_by_any_name() {
        let snow = all().iter().find(|p| p.nick == "Snow").unwrap();
        assert!(snow.is_korean() && snow.race == Some(Race::Protoss));
        assert!(snow.is_called("장윤철") && snow.is_called("jangyoonchul") && snow.is_called("by.snow"));
        assert!(!snow.is_called("bisu"));
        assert_eq!(of_league(""), None);
    }
}

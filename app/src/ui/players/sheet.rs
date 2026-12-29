//! What is known of the player whose card is shown: their accounts and the games read so far.

use std::collections::VecDeque;
use std::time::SystemTime;

use players::battlenet::{Gateway, Profile, Toon};
use players::game::{Format, Game, Server};
use players::person::{Basis, Person};
use players::shieldbattery::{Page, Query};
use replay::header::Race;

use crate::services::players::Error;

/// Games on a page.
pub(crate) const GAMES_PER_PAGE: usize = 25;
/// Questions asked in a row to fill a page when a filter leaves few games.
const ASKS_IN_A_ROW: u8 = 4;

/// Something to ask a server for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Ask {
    Page(Query),
    Profile(Toon),
}

/// How far the games of an account have been read.
#[derive(Debug)]
enum State {
    /// To be asked for.
    Waiting,
    Loading,
    Read,
    /// Nobody has that nick.
    Nobody,
    Failed(Error),
}

/// An account and its games.
#[derive(Debug)]
struct Feed {
    account: Account,
    /// The games read, with the date they are ordered by.
    games: Vec<(SystemTime, Game)>,
    state: State,
}

#[derive(Debug)]
enum Account {
    ShieldBattery {
        name: String,
        basis: Basis,
        /// Only these are read: the site is asked for each format apart.
        format: Option<Format>,
        /// Games the site has sent.
        sent: usize,
        /// The date of the oldest of them.
        reached: Option<SystemTime>,
        has_more: bool,
    },
    BattleNet {
        /// The nicks known before asking.
        toons: Vec<Toon>,
        /// None of its nicks carries the name of the player.
        is_unconfirmed: bool,
        /// The nicks to ask for: Battle.net keeps the latest games of each one, not those of the account.
        left: VecDeque<Toon>,
        profile: Option<Profile>,
    },
}

impl Feed {
    fn shieldbattery(name: &str, basis: Basis, format: Option<Format>) -> Self {
        let account = Account::ShieldBattery { name: name.to_owned(), basis, format, sent: 0, reached: None, has_more: false };
        Self { account, games: Vec::new(), state: State::Waiting }
    }

    fn battlenet(toons: Vec<Toon>, is_unconfirmed: bool) -> Self {
        let left = toons.iter().cloned().collect();
        Self { account: Account::BattleNet { toons, is_unconfirmed, left, profile: None }, games: Vec::new(), state: State::Waiting }
    }

    fn server(&self) -> Server {
        match self.account {
            Account::ShieldBattery { .. } => Server::ShieldBattery,
            Account::BattleNet { .. } => Server::BattleNet,
        }
    }

    fn site_account(&self) -> Option<SiteAccount<'_>> {
        match &self.account {
            Account::ShieldBattery { name, basis, .. } => Some(SiteAccount { name, basis: *basis }),
            Account::BattleNet { .. } => None,
        }
    }

    /// Whether its games are of the format chosen, or it has those of all.
    fn has_format(&self, chosen: Option<Format>) -> bool {
        match self.account {
            Account::ShieldBattery { format, .. } => format == chosen,
            Account::BattleNet { .. } => true,
        }
    }

    fn has_more(&self) -> bool {
        matches!(self.account, Account::ShieldBattery { has_more: true, .. })
    }

    /// The nicks of an account of Battle.net: those it has now, or those known.
    fn toons(&self) -> &[Toon] {
        match &self.account {
            Account::BattleNet { profile: Some(profile), .. } => &profile.toons,
            Account::BattleNet { toons, .. } => toons,
            Account::ShieldBattery { .. } => &[],
        }
    }

    /// The date up to which its games have been read; none for Battle.net, which has no more than it gives.
    fn reached(&self) -> Option<SystemTime> {
        if let Account::ShieldBattery { reached, .. } = self.account { reached } else { None }
    }
}

/// Puts dates to the games of an answer. They come in order, and Battle.net leaves some without date: those get the
/// one of the game listed next to them.
fn dated(games: Vec<Game>) -> impl Iterator<Item = (SystemTime, Game)> {
    let mut last = games.iter().find_map(|g| g.started).unwrap_or(SystemTime::UNIX_EPOCH);
    games.into_iter().map(move |game| {
        last = game.started.unwrap_or(last);
        (last, game)
    })
}

/// An account of `ShieldBattery` a player has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct SiteAccount<'a> {
    pub name: &'a str,
    pub basis: Basis,
}

/// A nick on Battle.net, and the gateways it is on.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Nick<'a> {
    pub name: &'a str,
    pub gateways: Vec<Gateway>,
}

/// Which games are shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Filters {
    pub format: Option<Format>,
    /// Only the games of this server.
    pub server: Option<Server>,
    /// Only the games of two against this race.
    pub rival: Option<Race>,
    pub page: usize,
}

impl Default for Filters {
    /// The latest games of two: those that are studied.
    fn default() -> Self {
        Self { format: Some(Format::OneVsOne), server: None, rival: None, page: 0 }
    }
}

impl Filters {
    /// Whether the games shown can have a single rival.
    pub(crate) fn has_duels(self) -> bool {
        matches!(self.format, None | Some(Format::OneVsOne))
    }
}

/// The accounts and games of a player, kept while the program is open.
#[derive(Default, Debug)]
pub(crate) struct Sheet {
    feeds: Vec<Feed>,
    /// It is of whoever has a nick: nobody may have it.
    is_nick: bool,
    pub filters: Filters,
    /// The games of the filters, the latest first.
    games: Vec<Game>,
    asks_left: u8,
}

impl Sheet {
    /// The accounts of a known player.
    pub(crate) fn of_person(person: &Person) -> Self {
        let site = person.shieldbattery.iter().map(|name| Feed::shieldbattery(name, person.basis, Filters::default().format));
        let game = person.battlenet.iter().map(|account| Feed::battlenet(account.toons.clone(), account.is_unconfirmed));
        Self { feeds: site.chain(game).collect(), asks_left: ASKS_IN_A_ROW, ..Self::default() }
    }

    /// The accounts that have a nick, whoever they are of.
    pub(crate) fn of_nick(nick: &str) -> Self {
        let toon = |gateway| Feed::battlenet(vec![Toon { name: nick.to_owned(), gateway }], false);
        let feeds = std::iter::once(Feed::shieldbattery(nick, Basis::Known, Filters::default().format))
            .chain(Gateway::ALL.into_iter().map(toon))
            .collect();
        Self { feeds, is_nick: true, asks_left: ASKS_IN_A_ROW, ..Self::default() }
    }

    pub(crate) fn has_accounts(&self) -> bool {
        !self.feeds.is_empty()
    }

    /// Accounts of `ShieldBattery`, without those nobody has.
    pub(crate) fn site_accounts(&self) -> impl Iterator<Item = SiteAccount<'_>> {
        // An account is in as many feeds as formats have been read.
        let mut accounts: Vec<SiteAccount<'_>> = Vec::new();
        for found in self.feeds.iter().filter_map(Feed::site_account) {
            if accounts.iter().all(|a| a.name != found.name) {
                accounts.push(found);
            }
        }
        let nobody: Vec<_> = self.feeds.iter().filter(|f| matches!(f.state, State::Nobody)).filter_map(Feed::site_account).collect();
        accounts.into_iter().filter(move |a| !nobody.contains(a))
    }

    /// The accounts of Battle.net that answered.
    pub(crate) fn profiles(&self) -> impl Iterator<Item = &Profile> {
        self.feeds.iter().filter_map(|f| match &f.account {
            Account::BattleNet { profile, .. } => profile.as_ref(),
            Account::ShieldBattery { .. } => None,
        })
    }

    /// Whether there is an account of Battle.net, or one may still appear.
    pub(crate) fn has_battlenet(&self) -> bool {
        self.feeds.iter().any(|f| f.server() == Server::BattleNet && !matches!(f.state, State::Nobody))
    }

    /// Whether some account of Battle.net is not known for certain.
    pub(crate) fn is_unconfirmed(&self) -> bool {
        self.feeds.iter().any(|f| matches!(f.account, Account::BattleNet { is_unconfirmed: true, .. }))
    }

    /// Every nick on Battle.net, once.
    pub(crate) fn nicks(&self) -> Vec<Nick<'_>> {
        let mut nicks: Vec<Nick<'_>> = Vec::new();
        for toon in self.feeds.iter().filter(|f| !matches!(f.state, State::Nobody)).flat_map(Feed::toons) {
            match nicks.iter_mut().find(|n| n.name.eq_ignore_ascii_case(&toon.name)) {
                Some(nick) if nick.gateways.contains(&toon.gateway) => {}
                Some(nick) => nick.gateways.push(toon.gateway),
                None => nicks.push(Nick { name: &toon.name, gateways: vec![toon.gateway] }),
            }
        }
        nicks
    }

    /// Whether the replays of Battle.net cannot be asked for: the game is not open.
    pub(crate) fn is_game_closed(&self) -> bool {
        matches!(self.problem(), Some((Server::BattleNet, Error::GameClosed | Error::GameSilent)))
    }

    /// The last page, once every game is known.
    pub(crate) fn last_page(&self) -> Option<usize> {
        (!self.has_more() && !self.is_loading()).then(|| self.games.len().saturating_sub(1) / GAMES_PER_PAGE)
    }

    pub(crate) fn is_loading(&self) -> bool {
        self.feeds.iter().any(|f| matches!(f.state, State::Loading | State::Waiting))
    }

    /// Why the games of some account could not be read, and which server it is of.
    pub(crate) fn problem(&self) -> Option<(Server, &Error)> {
        self.feeds.iter().find_map(|f| if let State::Failed(e) = &f.state { Some((f.server(), e)) } else { None })
    }

    /// Asks again for what failed.
    pub(crate) fn retry(&mut self) {
        for feed in self.feeds.iter_mut().filter(|f| matches!(f.state, State::Failed(_))) {
            feed.state = State::Waiting;
        }
        self.asks_left = ASKS_IN_A_ROW;
    }

    /// What has to be asked for now.
    pub(crate) fn asks(&mut self) -> Vec<Ask> {
        let mut asks = Vec::new();
        for feed in self.feeds.iter_mut().filter(|f| matches!(f.state, State::Waiting)) {
            let ask = match &feed.account {
                Account::ShieldBattery { name, format, sent, .. } => {
                    Ask::Page(Query { account: name.clone(), format: *format, skip: *sent })
                }
                Account::BattleNet { left, .. } => match left.front() {
                    Some(toon) => Ask::Profile(toon.clone()),
                    None => continue,
                },
            };
            feed.state = State::Loading;
            asks.push(ask);
        }
        asks
    }

    /// Takes the games of an account. Returns whether it is one of these.
    pub(crate) fn receive_page(&mut self, query: &Query, result: &mut Option<Result<Page, Error>>) -> bool {
        let is_it = |f: &&mut Feed| {
            matches!(f.state, State::Loading)
                && matches!(&f.account, Account::ShieldBattery { name, format, sent, .. }
                    if *name == query.account && *format == query.format && *sent == query.skip)
        };
        let Some(feed) = self.feeds.iter_mut().find(is_it) else { return false };
        let Some(result) = result.take() else { return false };
        let mut is_empty = false;
        match result {
            Ok(page) => {
                feed.games.extend(dated(page.games));
                if let Account::ShieldBattery { sent, reached, has_more, .. } = &mut feed.account {
                    *sent += page.sent;
                    *reached = page.reached.or(*reached);
                    *has_more = page.has_more && page.sent > 0;
                }
                is_empty = feed.games.is_empty() && !feed.has_more();
                feed.state = if is_empty && query.format.is_none() { State::Nobody } else { State::Read };
            }
            Err(e) => feed.state = State::Failed(e),
        }
        // Without games of a format, only those of all tell whether someone has the nick.
        if self.is_nick && is_empty && query.format.is_some() {
            self.read_format(None);
        }
        self.gather();
        true
    }

    /// Takes an account of Battle.net. `on_site` tells whether `ShieldBattery` has an account with a name: if the
    /// player had none there, the nicks give it. Returns whether the account is one of these.
    pub(crate) fn receive_profile(
        &mut self,
        toon: &Toon,
        result: &mut Option<Result<Option<Profile>, Error>>,
        on_site: impl Fn(&str) -> bool,
    ) -> bool {
        let is_it = |f: &Feed| {
            matches!(f.state, State::Loading) && matches!(&f.account, Account::BattleNet { left, .. } if left.front() == Some(toon))
        };
        let Some(index) = self.feeds.iter().position(is_it) else { return false };
        let Some(result) = result.take() else { return false };
        let is_first = !matches!(self.feeds[index].account, Account::BattleNet { profile: Some(_), .. });
        let mut answer = match result {
            Ok(answer) => answer,
            // An answer that cannot be read does not stop the other nicks.
            Err(Error::Answer(_)) if !is_first => None,
            Err(e) => {
                self.feeds[index].state = State::Failed(e);
                return true;
            }
        };
        // A nick on two gateways can be of the same account.
        if is_first && answer.as_ref().is_some_and(|a| self.profiles().any(|p| p.toons.iter().any(|t| a.toons.contains(t)))) {
            self.feeds.remove(index);
            self.gather();
            return true;
        }
        let games = answer.as_mut().map(|a| std::mem::take(&mut a.games)).unwrap_or_default();
        let feed = &mut self.feeds[index];
        feed.games.extend(dated(games));
        let mut deduced = Vec::new();
        if let Account::BattleNet { left, profile, .. } = &mut feed.account {
            left.pop_front();
            if is_first && let Some(answer) = answer {
                // Those played this season go first: they have the latest games.
                let (now, before): (Vec<&Toon>, Vec<&Toon>) =
                    answer.toons.iter().filter(|t| *t != toon).partition(|t| answer.standings.iter().any(|s| s.toon == t.name));
                *left = now.into_iter().chain(before).cloned().collect();
                deduced = answer.toons.iter().map(|t| t.name.clone()).filter(|n| on_site(n)).collect();
                *profile = Some(answer);
            }
            feed.state = match (left.is_empty(), &profile) {
                (false, _) => State::Waiting,
                (true, Some(_)) => State::Read,
                (true, None) => State::Nobody,
            };
        }
        // If the player had no account on the site, the nicks give it.
        if self.site_accounts().next().is_none() {
            deduced.sort_unstable_by_key(|n| n.to_lowercase());
            deduced.dedup_by_key(|n| n.to_lowercase());
            let format = self.filters.format;
            self.feeds.extend(deduced.iter().map(|name| Feed::shieldbattery(name, Basis::SameNick, format)));
        }
        self.gather();
        true
    }

    /// The date up to which every account has been read: older games wait, since others may go between them.
    fn horizon(&self) -> Option<SystemTime> {
        self.chosen().filter(|f| f.has_more()).filter_map(Feed::reached).max()
    }

    /// The accounts of the server and the format chosen.
    fn chosen(&self) -> impl Iterator<Item = &Feed> {
        self.feeds.iter().filter(|f| self.is_chosen(f))
    }

    fn is_chosen(&self, feed: &Feed) -> bool {
        self.filters.server.is_none_or(|s| s == feed.server()) && feed.has_format(self.filters.format)
    }

    /// Whether a game goes with the filters.
    fn is_wanted(&self, game: &Game) -> bool {
        self.filters.format.is_none_or(|format| game.format() == Some(format))
            && self.filters.rival.is_none_or(|race| game.rival_race() == Some(race))
    }

    /// Makes the accounts of the site ready to read their games of a format, if they are not yet.
    fn read_format(&mut self, format: Option<Format>) {
        let is_there = |feeds: &[Feed], account: &str| {
            feeds.iter().any(|f| matches!(&f.account, Account::ShieldBattery { name, format: f, .. } if name == account && *f == format))
        };
        let missing: Vec<Feed> =
            self.site_accounts().filter(|a| !is_there(&self.feeds, a.name)).map(|a| Feed::shieldbattery(a.name, a.basis, format)).collect();
        self.feeds.extend(missing);
    }

    /// Works out the games to show, and asks for more when the page is not full.
    fn gather(&mut self) {
        let horizon = self.horizon();
        let mut games: Vec<&(SystemTime, Game)> = self
            .chosen()
            .flat_map(|f| &f.games)
            .filter(|(date, game)| horizon.is_none_or(|h| *date >= h) && self.is_wanted(game))
            .collect();
        games.sort_by_key(|(date, _)| std::cmp::Reverse(*date));
        self.games = games.into_iter().map(|(_, game)| game.clone()).collect();
        let is_full = self.games.len() >= (self.filters.page + 1) * GAMES_PER_PAGE;
        if !is_full && self.asks_left > 0 && !self.is_loading() {
            let last = self.feeds.iter().position(|f| self.is_chosen(f) && f.has_more() && f.reached() == horizon);
            if let Some(last) = last
                && matches!(self.feeds[last].state, State::Read)
            {
                self.feeds[last].state = State::Waiting;
                self.asks_left -= 1;
            }
        }
        if !self.is_loading() {
            self.filters.page = self.filters.page.min(self.games.len().saturating_sub(1) / GAMES_PER_PAGE);
        }
    }

    /// Changes the filters or the page.
    pub(crate) fn choose(&mut self, filters: Filters) {
        let rival = filters.rival.filter(|_| filters.has_duels());
        self.filters = Filters { rival, ..filters };
        self.read_format(filters.format);
        self.asks_left = ASKS_IN_A_ROW;
        self.gather();
    }

    /// The games of the page.
    pub(crate) fn shown(&self) -> &[Game] {
        let start = (self.filters.page * GAMES_PER_PAGE).min(self.games.len());
        &self.games[start..self.games.len().min(start + GAMES_PER_PAGE)]
    }

    /// Games read that go with the filters.
    pub(crate) fn count(&self) -> usize {
        self.games.len()
    }

    /// Whether some server has more games.
    pub(crate) fn has_more(&self) -> bool {
        self.chosen().any(Feed::has_more)
    }

    pub(crate) fn has_next(&self) -> bool {
        self.has_more() || self.games.len() > (self.filters.page + 1) * GAMES_PER_PAGE
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use players::game::{Outcome, Rival};

    use super::*;

    fn game(server: Server, minutes: Option<u64>, rival: Race) -> Game {
        Game {
            server,
            id: format!("{server:?}{minutes:?}"),
            started: minutes.map(|m| SystemTime::UNIX_EPOCH + Duration::from_secs(m * 60)),
            map: String::new(),
            race: None,
            allies: Vec::new(),
            rivals: vec![Rival { name: "Rival".into(), race: Some(rival) }],
            length: None,
            outcome: Outcome::Win,
            replay: None,
        }
    }

    const DUELS: Option<Format> = Some(Format::OneVsOne);

    fn query(account: &str, format: Option<Format>, skip: usize) -> Query {
        Query { account: account.into(), format, skip }
    }

    fn page(minutes: impl Iterator<Item = u64>, has_more: bool) -> Page {
        let games: Vec<Game> =
            minutes.map(|m| game(Server::ShieldBattery, Some(m), if m % 2 == 0 { Race::Zerg } else { Race::Terran })).collect();
        Page { sent: games.len(), reached: games.iter().filter_map(|g| g.started).min(), games, has_more }
    }

    fn toon(name: &str) -> Toon {
        Toon { name: name.into(), gateway: Gateway::ALL[0] }
    }

    fn sheet() -> Sheet {
        Sheet {
            feeds: vec![Feed::shieldbattery("a", Basis::Known, DUELS), Feed::battlenet(vec![toon("old"), toon("new")], false)],
            asks_left: 4,
            ..Sheet::default()
        }
    }

    #[test]
    fn games_older_than_what_is_read_wait() {
        let mut sheet = sheet();
        assert_eq!(sheet.asks(), [Ask::Page(query("a", DUELS, 0)), Ask::Profile(toon("old"))]);
        assert_eq!(sheet.asks(), []);
        assert!(sheet.receive_page(&query("a", DUELS, 0), &mut Some(Ok(page((100..130).rev(), true)))));
        assert!(sheet.receive_profile(&toon("old"), &mut Some(Ok(None)), |_| false));
        assert_eq!(sheet.asks(), [Ask::Profile(toon("new"))]);
        let games = vec![
            game(Server::BattleNet, Some(120), Race::Zerg),
            game(Server::BattleNet, None, Race::Zerg),
            game(Server::BattleNet, Some(50), Race::Zerg),
        ];
        let profile = Profile { toons: vec![toon("new")], games, ..Profile::default() };
        assert!(sheet.receive_profile(&toon("new"), &mut Some(Ok(Some(profile))), |_| false));
        // The one of minute 50 waits: the site may have games before it.
        assert_eq!((sheet.count(), sheet.shown().len(), sheet.has_next()), (32, 25, true));
        sheet.choose(Filters { page: 1, ..Filters::default() });
        assert_eq!(sheet.asks(), [Ask::Page(query("a", DUELS, 30))]);
        assert!(sheet.receive_page(&query("a", DUELS, 30), &mut Some(Ok(page((40..60).rev(), false)))));
        assert_eq!((sheet.count(), sheet.shown().len(), sheet.has_more()), (53, 25, false));
    }

    #[test]
    fn a_filter_asks_for_more_until_the_page_is_full() {
        let mut sheet = sheet();
        sheet.asks();
        sheet.receive_profile(&toon("old"), &mut Some(Err(Error::GameClosed)), |_| false);
        sheet.receive_page(&query("a", DUELS, 0), &mut Some(Ok(page((100..140).rev(), true))));
        assert!(sheet.asks().is_empty() && matches!(sheet.problem(), Some((Server::BattleNet, Error::GameClosed))));
        sheet.choose(Filters { server: Some(Server::ShieldBattery), rival: Some(Race::Zerg), ..Filters::default() });
        assert_eq!((sheet.count(), sheet.asks().len()), (20, 1));
        sheet.receive_page(&query("a", DUELS, 40), &mut Some(Ok(page((60..100).rev(), true))));
        assert_eq!((sheet.count(), sheet.asks().len()), (40, 0));
        sheet.retry();
        assert_eq!(sheet.asks().len(), 1);
    }

    #[test]
    fn the_nicks_of_an_account_give_the_one_of_the_site() {
        let mut sheet = Sheet { feeds: vec![Feed::battlenet(vec![toon("x")], false)], ..Sheet::default() };
        sheet.asks();
        let profile = Profile { toons: vec![toon("x"), toon("Same")], ..Profile::default() };
        sheet.receive_profile(&toon("x"), &mut Some(Ok(Some(profile))), |name| name == "Same");
        assert_eq!(sheet.site_accounts().collect::<Vec<_>>(), [SiteAccount { name: "Same", basis: Basis::SameNick }]);
        assert_eq!(sheet.nicks().iter().map(|n| n.name).collect::<Vec<_>>(), ["x", "Same"]);
        assert_eq!(sheet.asks(), [Ask::Profile(toon("Same")), Ask::Page(query("Same", DUELS, 0))]);
    }

    #[test]
    fn every_nick_of_an_account_brings_its_games() {
        let mut sheet = Sheet { feeds: vec![Feed::battlenet(vec![toon("x")], false)], ..Sheet::default() };
        let mut answer = |name: &str, minutes: &[u64]| {
            assert_eq!(sheet.asks(), [Ask::Profile(toon(name))]);
            let games = minutes.iter().map(|m| game(Server::BattleNet, Some(*m), Race::Zerg)).collect();
            let profile = Profile { toons: vec![toon("a"), toon("x"), toon("b")], games, ..Profile::default() };
            assert!(sheet.receive_profile(&toon(name), &mut Some(Ok(Some(profile))), |_| false));
        };
        answer("x", &[5, 1]);
        answer("a", &[]);
        answer("b", &[9, 3]);
        assert_eq!(sheet.asks(), []);
        let minutes = sheet.shown().iter().filter_map(|g| g.started?.duration_since(SystemTime::UNIX_EPOCH).ok());
        assert_eq!(minutes.map(|d| d.as_secs() / 60).collect::<Vec<_>>(), [9, 5, 3, 1]);
        assert!(!sheet.is_loading());
    }

    #[test]
    fn a_nick_of_nobody_leaves_no_accounts() {
        let mut sheet = Sheet::of_nick("nobody");
        assert_eq!(sheet.asks().len(), 6);
        sheet.receive_page(&query("nobody", DUELS, 0), &mut Some(Ok(page(0..0, false))));
        for gateway in Gateway::ALL {
            sheet.receive_profile(&Toon { name: "nobody".into(), gateway }, &mut Some(Ok(None)), |_| true);
        }
        assert_eq!(sheet.asks(), [Ask::Page(query("nobody", None, 0))]);
        sheet.receive_page(&query("nobody", None, 0), &mut Some(Ok(page(0..0, false))));
        assert!(!sheet.is_loading() && !sheet.has_battlenet() && sheet.site_accounts().next().is_none() && sheet.nicks().is_empty());
    }

    #[test]
    fn each_format_is_read_apart_and_kept() {
        let mut sheet = Sheet { feeds: vec![Feed::shieldbattery("a", Basis::Known, DUELS)], asks_left: 4, ..Sheet::default() };
        sheet.asks();
        sheet.receive_page(&query("a", DUELS, 0), &mut Some(Ok(page(0..3, false))));
        let teams = Some(Format::TwoVsTwo);
        sheet.choose(Filters { format: teams, rival: Some(Race::Zerg), ..Filters::default() });
        assert_eq!((sheet.filters.rival, sheet.count()), (None, 0));
        assert_eq!(sheet.asks(), [Ask::Page(query("a", teams, 0))]);
        let mut answer = page(0..1, false);
        let ally = answer.games[0].rivals[0].clone();
        answer.games[0].allies.push(ally.clone());
        answer.games[0].rivals.push(ally);
        sheet.receive_page(&query("a", teams, 0), &mut Some(Ok(answer)));
        assert_eq!((sheet.count(), sheet.site_accounts().count()), (1, 1));
        sheet.choose(Filters::default());
        assert_eq!((sheet.count(), sheet.asks().len()), (3, 0));
    }
}

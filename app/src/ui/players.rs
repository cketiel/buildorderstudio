//! The Players space: the filters in the side bar and, in the place of the documents, a ranking or the card of a
//! player.
//!
//! [`PlayersSpace`] keeps what is searched, chosen and read; [`layout`] places everything, [`hit`] finds what is
//! under the pointer and [`paint_side`] and [`paint_main`] draw it. What is known of a player is in [`sheet`].

mod paint;
mod place;
mod sheet;

use std::collections::HashMap;

use players::battlenet::{Profile, Toon};
use players::bsl;
use players::country::{Country, Region};
use players::game::{Game, Rival, Server};
use players::person::{self, Basis, Person};
use players::shieldbattery::{Page, Query, Standing};
use replay::header::Race;

use crate::i18n::fill;
use crate::services::players::{Error, Rankings};
use crate::strings as s;

pub(crate) use paint::{Shown, paint_main, paint_side};
pub(crate) use place::{Hit, ROW_H, Rects, dragged, hit, layout, thumb};
pub(crate) use sheet::{Ask, Filters, Sheet};

/// Players on a page of the ranking.
const PER_PAGE: usize = 25;
/// Players remembered as seen, and shown in the side bar.
const SEEN_KEPT: usize = 6;

/// The rankings of the space.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Ranking {
    /// The Korean professionals, by their rating on the 1v1 ladder of `ShieldBattery`.
    #[default]
    Korea,
    /// The Bombastic Starleague.
    League,
}

/// Someone who can have a card.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Who {
    Korean(&'static Person),
    /// A player of the league, by the name it knows them by.
    League(String),
    /// Whoever has a nick.
    Nick(String),
}

impl Who {
    /// How the settings remember them.
    pub(crate) fn key(&self) -> String {
        match self {
            Who::Korean(person) => format!("korea:{}", person.nick),
            Who::League(id) => format!("bsl:{id}"),
            Who::Nick(nick) => format!("nick:{nick}"),
        }
    }

    fn of_key(key: &str) -> Option<Self> {
        let (kind, name) = key.split_once(':')?;
        match kind {
            "korea" => person::all().iter().find(|p| p.is_korean() && p.nick == name).map(Who::Korean),
            "bsl" => Some(Who::League(name.to_owned())),
            "nick" => Some(Who::Nick(name.to_owned())),
            _ => None,
        }
    }

    /// The line of the table about them.
    fn person(&self) -> Option<&'static Person> {
        match self {
            Who::Korean(person) => Some(person),
            Who::League(id) => person::of_league(id),
            Who::Nick(_) => None,
        }
    }
}

/// What the ranking says of the accounts of a player on a server.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Accounts {
    None,
    /// They can be of someone else.
    Unconfirmed,
    Known(String),
}

/// A player, as the ranking shows them.
#[derive(Clone, Debug)]
pub(crate) struct Entry {
    pub who: Who,
    /// Place in the ranking; none without a rating.
    place: Option<usize>,
    pub name: String,
    /// Their name in Korean.
    real_name: String,
    country: Option<Country>,
    race: Option<Race>,
    rating: Option<u32>,
    /// The rating is of the season before.
    is_past: bool,
    record: Option<Record>,
    /// What the last match did to the rating.
    change: Option<f64>,
    site: Accounts,
    game: Accounts,
}

/// Games won and lost.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Record {
    wins: u32,
    losses: u32,
}

impl Record {
    fn of(standing: &Standing) -> Self {
        Self { wins: standing.wins, losses: standing.losses }
    }

    /// The share of the games won.
    fn share(self) -> String {
        format!("{:.1} %", f64::from(self.wins) * 100.0 / f64::from((self.wins + self.losses).max(1)))
    }
}

impl std::fmt::Display for Record {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}–{}", self.wins, self.losses)
    }
}

/// What is in the place of the documents.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Main {
    /// The documents.
    #[default]
    Documents,
    Ranking,
    /// The card of the player chosen.
    Card,
}

/// What the Players space shows.
#[derive(Default)]
pub(crate) struct PlayersSpace {
    pub rankings: Rankings,
    /// The rankings are being read or downloaded.
    pub loading: bool,
    /// The rankings have been asked for.
    pub asked: bool,
    pub ranking: Ranking,
    race: Option<Race>,
    region: Option<Region>,
    pub search: String,
    page: usize,
    /// Players that go with what is searched.
    found: usize,
    /// The players of the page.
    shown: Vec<Entry>,
    /// The players seen last.
    seen: Vec<Entry>,
    pub main: Main,
    pub scroll: f32,
    /// The documents took the place of a card.
    was_card: bool,
    /// Where the ranking was scrolled to when a card took its place.
    ranking_scroll: f32,
    selected: Option<Who>,
    sheets: HashMap<String, Sheet>,
    /// The game whose replay is being downloaded.
    pub downloading: Option<String>,
}

/// The accounts of someone on Battle.net, in few words.
fn battlenet_accounts(person: &Person) -> Accounts {
    let t = s::tr();
    match person.battlenet.as_slice() {
        [] => Accounts::None,
        accounts if accounts.iter().any(|a| a.is_unconfirmed) => Accounts::Unconfirmed,
        [_] => Accounts::Known(t.players_account.to_owned()),
        accounts => Accounts::Known(fill(t.players_accounts, &[&accounts.len()])),
    }
}

impl PlayersSpace {
    /// The best place of a player on the ladder of `ShieldBattery`: this season's, or that of the one before.
    fn standing<'a>(&self, accounts: &(impl Iterator<Item = &'a str> + Clone)) -> Option<Placed> {
        let best = |ladder: &'_ players::shieldbattery::Ladder| -> Option<Standing> {
            accounts.clone().filter_map(|name| ladder.of(name)).max_by_key(|s| s.rating).cloned()
        };
        let now = best(&self.rankings.ladder).map(|standing| Placed { standing, is_now: true });
        now.or_else(|| best(&self.rankings.previous).map(|standing| Placed { standing, is_now: false }))
    }

    /// The accounts of someone on `ShieldBattery`, in few words. `figure` is what is said of their place.
    fn site_accounts(&self, person: &Person, figure: impl FnOnce(&Standing) -> String) -> Accounts {
        let Some(first) = person.shieldbattery.first() else { return Accounts::None };
        if person.basis == Basis::SameName {
            return Accounts::Unconfirmed;
        }
        let placed = self.standing(&person.shieldbattery.iter().map(String::as_str)).filter(|p| p.is_now);
        Accounts::Known(placed.map_or_else(|| first.clone(), |p| format!("{} · {}", p.standing.name, figure(&p.standing))))
    }

    fn korean(&self, person: &'static Person) -> Entry {
        let placed = self.standing(&person.shieldbattery.iter().map(String::as_str));
        Entry {
            who: Who::Korean(person),
            place: None,
            name: person.nick.clone(),
            real_name: person.name.clone(),
            country: Some(Country::KOREA),
            race: person.race,
            rating: placed.as_ref().map(|p| p.standing.rating),
            is_past: placed.as_ref().is_some_and(|p| !p.is_now),
            record: placed.as_ref().map(|p| Record::of(&p.standing)),
            change: None,
            site: self.site_accounts(person, |s| fill(s::tr().players_place_number, &[&s.rank])),
            game: battlenet_accounts(person),
        }
    }

    fn of_league(&self, player: &bsl::Player) -> Entry {
        let person = person::of_league(&player.id);
        Entry {
            who: Who::League(player.id.clone()),
            place: None,
            name: player.name.clone(),
            real_name: String::new(),
            country: player.country,
            race: player.race,
            rating: Some(player.rating),
            is_past: false,
            record: Some(Record { wins: player.wins, losses: player.losses }),
            change: player.last_change,
            site: person.map_or(Accounts::None, |p| self.site_accounts(p, |s| s.rating.to_string())),
            game: person.map_or(Accounts::None, battlenet_accounts),
        }
    }

    /// Everyone in the ranking shown, in order.
    fn everyone(&self) -> Vec<Entry> {
        let mut all: Vec<Entry> = match self.ranking {
            Ranking::Korea => person::all().iter().filter(|p| p.is_korean()).map(|p| self.korean(p)).collect(),
            Ranking::League => self.rankings.bsl.iter().map(|p| self.of_league(p)).collect(),
        };
        if self.ranking == Ranking::Korea {
            // The ratings of two seasons are not compared: those of this one go first.
            all.sort_by_key(|e| (e.is_past, std::cmp::Reverse(e.rating), e.name.to_lowercase()));
            all.sort_by_key(|e| e.rating.is_none());
        }
        for (i, entry) in all.iter_mut().enumerate() {
            entry.place = entry.rating.map(|_| i + 1);
        }
        all
    }

    /// A player, as the ranking shows them.
    fn entry_of(&self, who: &Who) -> Option<Entry> {
        match who {
            Who::Korean(person) => Some(self.korean(person)),
            Who::League(_) => self.league_player(who).map(|p| self.of_league(p)),
            Who::Nick(nick) => Some(Entry {
                who: who.clone(),
                place: None,
                name: nick.clone(),
                real_name: String::new(),
                country: None,
                race: None,
                rating: None,
                is_past: false,
                record: None,
                change: None,
                site: Accounts::None,
                game: Accounts::None,
            }),
        }
    }

    fn is_wanted(&self, entry: &Entry, text: &str) -> bool {
        let is_called = || {
            entry.name.to_lowercase().contains(text)
                || entry.who.person().is_some_and(|p| p.is_called(text))
                || self.league_player(&entry.who).is_some_and(|p| p.other_names.iter().any(|n| n.to_lowercase().contains(text)))
        };
        let region = || entry.country.and_then(Country::region);
        self.race.is_none_or(|race| entry.race == Some(race))
            && (self.ranking == Ranking::Korea || self.region.is_none_or(|wanted| region() == Some(wanted)))
            && (text.is_empty() || is_called())
    }

    fn league_player(&self, who: &Who) -> Option<&bsl::Player> {
        match who {
            Who::League(id) => self.rankings.bsl.iter().find(|p| p.id == *id),
            _ => None,
        }
    }

    /// Works out the page again, after a change of what is searched or of the rankings. `seen` are the players seen
    /// last.
    pub(crate) fn rebuild(&mut self, seen: &[String]) {
        let text = self.search.trim().to_lowercase();
        let wanted: Vec<Entry> = self.everyone().into_iter().filter(|e| self.is_wanted(e, &text)).collect();
        self.found = wanted.len();
        self.page = self.page.min(self.last_page());
        self.shown = wanted.into_iter().skip(self.page * PER_PAGE).take(PER_PAGE).collect();
        self.list_seen(seen);
    }

    /// Works out the players seen last.
    pub(crate) fn list_seen(&mut self, seen: &[String]) {
        self.seen = seen.iter().filter_map(|key| self.entry_of(&Who::of_key(key)?)).collect();
    }

    fn last_page(&self) -> usize {
        self.found.saturating_sub(1) / PER_PAGE
    }

    /// Shows the first page of the ranking: something searched has changed.
    pub(crate) fn restart(&mut self, seen: &[String]) {
        self.page = 0;
        self.selected = None;
        self.main = Main::Ranking;
        self.scroll = 0.0;
        self.rebuild(seen);
    }

    pub(crate) fn set_ranking(&mut self, ranking: Ranking, seen: &[String]) {
        self.ranking = ranking;
        (self.race, self.region) = (None, None);
        self.search.clear();
        self.restart(seen);
    }

    pub(crate) fn set_race(&mut self, race: Option<Race>, seen: &[String]) {
        self.race = race;
        self.restart(seen);
    }

    pub(crate) fn set_region(&mut self, region: Option<Region>, seen: &[String]) {
        self.region = region;
        self.restart(seen);
    }

    /// Goes to a page of the ranking. Returns whether that changes it.
    pub(crate) fn turn_to(&mut self, page: usize, seen: &[String]) -> bool {
        let page = page.min(self.last_page());
        let turned = page != self.page;
        if turned {
            self.page = page;
            self.scroll = 0.0;
            self.rebuild(seen);
        }
        turned
    }

    /// Goes some pages of the ranking forward or back, and chooses its first player.
    pub(crate) fn turn(&mut self, by: isize, seen: &[String]) {
        if self.turn_to(self.page.saturating_add_signed(by), seen) {
            self.selected = self.who_at(0);
        }
    }

    /// Gives the place back to the documents.
    pub(crate) fn hide(&mut self) {
        if self.main != Main::Documents {
            self.was_card = self.main == Main::Card;
            self.main = Main::Documents;
        }
    }

    /// Takes the place of the documents again, as it was left.
    pub(crate) fn reopen(&mut self) {
        if self.main == Main::Documents {
            self.main = if self.was_card { Main::Card } else { Main::Ranking };
        }
    }

    /// Shows the ranking, where it was.
    pub(crate) fn show_ranking(&mut self) {
        if self.main == Main::Card {
            self.scroll = self.ranking_scroll;
        }
        self.main = Main::Ranking;
    }

    /// Chooses a player and shows their card.
    pub(crate) fn select(&mut self, who: Who) {
        let sheet = || match &who {
            Who::Nick(nick) => Sheet::of_nick(nick),
            _ => who.person().map_or_else(Sheet::default, Sheet::of_person),
        };
        self.sheets.entry(who.key()).or_insert_with(sheet);
        self.selected = Some(who);
        if self.main == Main::Ranking {
            self.ranking_scroll = self.scroll;
        }
        self.main = Main::Card;
        self.scroll = 0.0;
    }

    /// The player of a row of the ranking.
    pub(crate) fn who_at(&self, row: usize) -> Option<Who> {
        self.shown.get(row).map(|e| e.who.clone())
    }

    /// The player of a row of those seen last, and the ranking they are in.
    pub(crate) fn seen_at(&self, row: usize) -> Option<Who> {
        self.seen.get(row).map(|e| e.who.clone())
    }

    /// The player `by` places after the one chosen, going to another page at the ends.
    pub(crate) fn step(&mut self, by: isize, seen: &[String]) -> Option<Who> {
        let at = self.shown.iter().position(|e| Some(&e.who) == self.selected.as_ref());
        let next = at.map_or(Some(0), |at| at.checked_add_signed(by)).filter(|n| *n < self.shown.len());
        let next = match next {
            Some(next) => next,
            None if by > 0 && self.turn_to(self.page + 1, seen) => 0,
            None if by < 0 && self.page > 0 && self.turn_to(self.page - 1, seen) => self.shown.len().saturating_sub(1),
            None => return None,
        };
        self.who_at(next)
    }

    /// Chooses a player of the ranking without leaving it. Returns their row.
    pub(crate) fn mark(&mut self, who: Who) -> Option<usize> {
        let row = self.shown.iter().position(|e| e.who == who);
        self.selected = Some(who);
        row
    }

    /// The player chosen.
    pub(crate) fn selected(&self) -> Option<&Who> {
        self.selected.as_ref()
    }

    /// Puts the player chosen first among those seen. Returns whether that changes them.
    pub(crate) fn remember(&self, seen: &mut Vec<String>) -> bool {
        let Some(key) = self.selected.as_ref().map(Who::key) else { return false };
        if seen.first() == Some(&key) {
            return false;
        }
        seen.retain(|k| *k != key);
        seen.insert(0, key);
        seen.truncate(SEEN_KEPT);
        true
    }

    /// What is known of the player chosen.
    pub(crate) fn sheet(&self) -> Option<&Sheet> {
        self.sheets.get(&self.selected.as_ref()?.key())
    }

    pub(crate) fn sheet_mut(&mut self) -> Option<&mut Sheet> {
        self.sheets.get_mut(&self.selected.as_ref()?.key())
    }

    /// Forgets the games read, to read them again.
    pub(crate) fn forget(&mut self) {
        self.sheets.clear();
        if let Some(who) = self.selected.clone().filter(|_| self.main == Main::Card) {
            self.select(who);
        }
    }

    pub(crate) fn receive_page(&mut self, query: &Query, result: Result<Page, Error>) {
        let mut result = Some(result);
        for sheet in self.sheets.values_mut() {
            if sheet.receive_page(query, &mut result) {
                return;
            }
        }
    }

    pub(crate) fn receive_profile(&mut self, toon: &Toon, result: Result<Option<Profile>, Error>) {
        let mut result = Some(result);
        let ladder = &self.rankings.ladder;
        for sheet in self.sheets.values_mut() {
            if sheet.receive_profile(toon, &mut result, |name| ladder.of(name).is_some()) {
                return;
            }
        }
    }

    /// The games of the page of the card.
    pub(crate) fn game(&self, index: usize) -> Option<&Game> {
        self.sheet()?.shown().get(index)
    }

    /// What each server says of the player chosen.
    fn boxes(&self) -> Vec<ServerBox> {
        let (Some(who), Some(sheet)) = (&self.selected, self.sheet()) else { return Vec::new() };
        let league = self.league_player(who).map(league_box);
        league.into_iter().chain([self.site_box(sheet), battlenet_box(sheet)]).collect()
    }

    fn site_box(&self, sheet: &Sheet) -> ServerBox {
        let t = s::tr();
        let accounts: Vec<_> = sheet.site_accounts().collect();
        let mut site = ServerBox { nicks: accounts.iter().map(|a| a.name.to_owned()).collect(), ..ServerBox::new("ShieldBattery") };
        let Some(first) = accounts.first() else {
            site.notes.push(t.players_no_account);
            return site;
        };
        if let Some(placed) = self.standing(&accounts.iter().map(|a| a.name)) {
            let record = Record::of(&placed.standing);
            site.figures = vec![
                Figure::new("MMR", placed.standing.rating),
                Figure::new(t.players_place, fill(t.players_place_number, &[&placed.standing.rank])),
                Figure::new(t.players_season, record),
                Figure::new(t.players_wins, record.share()),
            ];
            if !placed.is_now {
                site.notes.push(t.players_past_season);
            }
        } else {
            site.notes.push(t.players_not_this_season);
        }
        match first.basis {
            Basis::SameNick => site.notes.push(t.players_deduced),
            Basis::SameName => site.notes.push(t.players_same_name),
            Basis::Known => {}
        }
        site
    }

    /// The line under the name of the player chosen: what goes before their race, and after it.
    fn subtitle(&self) -> Subtitle {
        let t = s::tr();
        let Some(who) = &self.selected else { return Subtitle::default() };
        let mut line = Subtitle { race: self.entry_of(who).and_then(|e| e.race), ..Subtitle::default() };
        match who {
            Who::Korean(person) => {
                line.country = Some(Country::KOREA);
                let parts = [person.name.as_str(), t.players_korea];
                line.before = parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ");
            }
            Who::League(_) => {
                if let Some(player) = self.league_player(who) {
                    line.country = player.country;
                    if !player.other_names.is_empty() {
                        line.after = fill(t.players_also, &[&player.other_names.join(", ")]);
                    }
                }
            }
            Who::Nick(_) => {
                t.players_any_nick.clone_into(&mut line.before);
                line.country = self.sheet().and_then(|s| s.profiles().find_map(|p| p.country));
            }
        }
        line
    }

    /// The name of the player chosen.
    pub(crate) fn name(&self) -> String {
        match &self.selected {
            Some(who) => self.entry_of(who).map_or_else(String::new, |e| e.name),
            None => String::new(),
        }
    }

    /// Name of the file of the replay of a game: when, who, races and map.
    pub(crate) fn file_name(&self, game: &Game) -> String {
        let letter = |race: Option<Race>| race.map_or(String::new(), |r| format!(" ({})", r.letter()));
        let names = |players: &[Rival]| players.iter().map(|r| format!("{}{}", r.name, letter(r.race))).collect::<Vec<_>>().join(", ");
        let allies = if game.allies.is_empty() { String::new() } else { format!(", {}", names(&game.allies)) };
        let date = game.started.and_then(unix).map_or_else(|| game.id.clone(), s::file_date);
        let name = format!("{date} {}{}{allies} vs {} - {}", self.name(), letter(game.race), names(&game.rivals), game.map);
        let safe: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).take(120).collect();
        format!("{}.rep", safe.trim_end_matches([' ', '.', '-']))
    }
}

/// Where someone is on a ladder.
struct Placed {
    standing: Standing,
    /// It is the ladder of this season.
    is_now: bool,
}

/// The line under a name.
#[derive(Default)]
struct Subtitle {
    country: Option<Country>,
    before: String,
    race: Option<Race>,
    after: String,
}

/// A number and what it is.
struct Figure {
    value: String,
    label: &'static str,
}

impl Figure {
    fn new(label: &'static str, value: impl std::fmt::Display) -> Self {
        Self { label, value: format!("{value}") }
    }
}

/// What a server says of a player.
struct ServerBox {
    title: &'static str,
    figures: Vec<Figure>,
    nicks: Vec<String>,
    notes: Vec<&'static str>,
}

impl ServerBox {
    fn new(title: &'static str) -> Self {
        Self { title, figures: Vec::new(), nicks: Vec::new(), notes: Vec::new() }
    }
}

fn league_box(player: &bsl::Player) -> ServerBox {
    let t = s::tr();
    let mut figures = vec![
        Figure::new(t.players_rating, player.rating),
        Figure::new(t.players_peak, player.peak),
        Figure::new(t.players_record, Record { wins: player.wins, losses: player.losses }),
    ];
    figures.extend(player.last_played.and_then(unix).map(|date| Figure::new(t.players_last_match, s::table_date(date))));
    ServerBox { figures, ..ServerBox::new("BSL") }
}

fn battlenet_box(sheet: &Sheet) -> ServerBox {
    let t = s::tr();
    let mut game = ServerBox { nicks: sheet.nicks().iter().map(|n| n.name.to_owned()).collect(), ..ServerBox::new("Battle.net") };
    if !sheet.has_battlenet() {
        game.notes.push(t.players_no_account);
        return game;
    }
    let profiles: Vec<&Profile> = sheet.profiles().collect();
    let standings = || profiles.iter().flat_map(|p| &p.standings);
    // A nick with few games has no rating yet.
    game.figures.extend(standings().map(|s| s.rating).max().filter(|r| *r > 0).map(|rating| Figure::new("MMR", rating)));
    game.figures.extend(profiles.iter().filter_map(|p| p.peak).max().map(|peak| Figure::new(t.players_peak, peak)));
    if standings().next().is_some() {
        let record = Record { wins: standings().map(|s| s.wins).sum(), losses: standings().map(|s| s.losses).sum() };
        game.figures.push(Figure::new(t.players_season, record));
    } else if !profiles.is_empty() {
        game.notes.push(t.players_not_this_season);
    }
    let played: u64 = profiles.iter().map(|p| p.played).sum();
    if played > 0 {
        game.figures.push(Figure::new(t.players_played, played));
    }
    if sheet.is_unconfirmed() {
        game.notes.push(t.players_unconfirmed);
    }
    game
}

/// Seconds since 1970.
fn unix(date: std::time::SystemTime) -> Option<u64> {
    date.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs())
}

/// The name of a server.
fn server_name(server: Server) -> &'static str {
    match server {
        Server::ShieldBattery => "ShieldBattery",
        Server::BattleNet => "Battle.net",
    }
}

#[cfg(test)]
mod tests {
    use players::shieldbattery::Ladder;

    use super::*;

    fn space() -> PlayersSpace {
        let rows: Vec<String> = (1..=60)
            .map(|i| {
                let race = if i % 2 == 0 { "ZERG" } else { "TERRAN" };
                format!(r#"{{"rank": {i}, "playerId": "id{i}", "playerName": "P{i}", "race": "{race}", "country": "PER", "rating": {}, "active": true, "aka": ["Old{i}"]}}"#, 3000 - i)
            })
            .collect();
        let bsl = bsl::ranking(format!("[{}]", rows.join(",")).as_bytes()).unwrap();
        let ladder = Ladder::read(
            br#"{"season": {"id": 11, "name": "Now"}, "users": [{"id": 1, "name": "jangyoonchul"}],
                "players": [{"userId": 1, "rank": 1, "rating": 2600, "wins": 3, "losses": 1, "pWins": 4}]}"#,
        )
        .unwrap();
        let mut space = PlayersSpace { rankings: Rankings { bsl, ladder, ..Rankings::default() }, ..PlayersSpace::default() };
        space.rebuild(&[]);
        space
    }

    fn names(space: &PlayersSpace) -> Vec<&str> {
        space.shown.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn koreans_go_by_their_rating_and_those_without_one_after() {
        let space = space();
        assert_eq!((space.shown[0].name.as_str(), space.shown[0].place, space.shown[0].rating), ("Snow", Some(1), Some(2600)));
        assert!(space.shown[1].place.is_none());
        assert!(space.shown.len() <= PER_PAGE);
    }

    #[test]
    fn the_league_has_pages_filters_and_old_names() {
        let mut space = space();
        space.set_ranking(Ranking::League, &[]);
        assert_eq!((space.shown.len(), space.last_page()), (25, 2));
        assert!(space.turn_to(2, &[]) && !space.turn_to(3, &[]));
        assert_eq!((names(&space).first(), space.shown.len()), (Some(&"P51"), 10));
        space.set_race(Some(Race::Zerg), &[]);
        assert_eq!((space.found, space.shown[0].place), (30, Some(2)));
        space.set_region(Some(Region::Europe), &[]);
        assert_eq!(space.found, 0);
        space.set_region(Some(Region::SouthAmerica), &[]);
        space.search = "old44".into();
        space.restart(&[]);
        assert_eq!(names(&space), ["P44"]);
    }

    #[test]
    fn players_seen_are_remembered_once() {
        let mut space = space();
        let mut seen = vec!["bsl:gone".to_owned(), "bsl:id7".to_owned()];
        space.select(Who::League("id9".into()));
        assert!(space.remember(&mut seen) && !space.remember(&mut seen));
        assert_eq!(seen, ["bsl:id9", "bsl:gone", "bsl:id7"]);
        space.set_ranking(Ranking::League, &seen);
        assert_eq!(space.seen.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["P9", "P7"]);
        assert_eq!(Who::of_key("korea:Snow").map(|w| w.key()).as_deref(), Some("korea:Snow"));
    }

    #[test]
    fn stepping_goes_on_to_the_next_page() {
        let mut space = space();
        space.set_ranking(Ranking::League, &[]);
        space.select(Who::League("id25".into()));
        let next = space.step(1, &[]);
        assert_eq!((next.as_ref().map(Who::key).as_deref(), space.page), (Some("bsl:id26"), 1));
        space.mark(next.unwrap());
        assert_eq!((space.step(-1, &[]).map(|w| w.key()).as_deref(), space.page), (Some("bsl:id25"), 0));
        space.mark(Who::League("id1".into()));
        assert_eq!(space.step(-1, &[]), None);
    }

    #[test]
    fn the_ranking_is_where_it_was_after_a_card() {
        let mut space = space();
        space.restart(&[]);
        space.scroll = 90.0;
        space.select(Who::League("id3".into()));
        space.select(Who::League("id4".into()));
        assert_eq!((space.main, space.scroll), (Main::Card, 0.0));
        space.hide();
        space.hide();
        space.reopen();
        assert_eq!(space.main, Main::Card);
        space.show_ranking();
        assert_eq!((space.main, space.scroll), (Main::Ranking, 90.0));
    }

    #[test]
    fn the_season_before_goes_after_this_one() {
        let mut space = space();
        space.rankings.previous = Ladder::read(
            br#"{"season": {"id": 10, "name": "Before"}, "users": [{"id": 1, "name": "lightkr"}],
                "players": [{"userId": 1, "rank": 1, "rating": 2900, "wins": 3, "losses": 1, "pWins": 4}]}"#,
        )
        .unwrap();
        space.rebuild(&[]);
        assert_eq!(names(&space)[..2], ["Snow", "Light"]);
        assert!(space.shown[1].is_past && space.shown[1].place == Some(2) && space.shown[2].rating.is_none());
        assert_eq!(space.shown[0].record.map(|r| (r.to_string(), r.share())), Some(("3–1".into(), "75.0 %".into())));
    }

    #[test]
    fn a_file_name_has_no_forbidden_characters() {
        let mut space = space();
        space.select(Who::Nick("a?b".into()));
        let game = Game {
            server: Server::BattleNet,
            id: "MM-1".into(),
            started: None,
            map: "Map: 1.0".into(),
            race: Some(Race::Zerg),
            allies: Vec::new(),
            rivals: vec![players::game::Rival { name: "x|y".into(), race: None }],
            length: None,
            outcome: players::game::Outcome::Unknown,
            replay: None,
        };
        assert_eq!(space.file_name(&game), "MM-1 a_b (Z) vs x_y - Map_ 1.0.rep");
    }
}

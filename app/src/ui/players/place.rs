//! Where everything of the Players space goes, and what is under the pointer.

use std::time::SystemTime;

use players::country::Region;
use players::game::{Format, Server};
use replay::header::Race;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use super::{Figure, Main, PER_PAGE, PlayersSpace, Ranking, ServerBox, server_name};
use crate::i18n::fill;
use crate::platform::gfx::{Gfx, rect};
use crate::services::players::Error;
use crate::strings as s;
use crate::ui::flow::{Down, Flow, contains};
use crate::ui::shell::{race_name, wrap};
use crate::ui::table::{Column, Side, TITLES_H, Table};

/// Height of a player in the ranking, and of a game.
pub(crate) const ROW_H: f32 = 29.0;
const GAME_H: f32 = 33.0;
/// The side bar: room at its sides, the choice of ranking, the titles of the filters and those seen last.
const SIDE_MARGIN: f32 = 12.0;
const SEGMENT_H: f32 = 34.0;
const LABEL_H: f32 = 20.0;
const LABEL_GAP: f32 = 16.0;
const SEEN_H: f32 = 28.0;
/// Heights of the buttons.
const CHIP_H: f32 = 24.0;
const BUTTON_H: f32 = 28.0;
const SMALL_BUTTON_H: f32 = 23.0;
const PAGER_H: f32 = 27.0;
/// Room for the race in a button.
pub(super) const CHIP_ICON: f32 = 22.0;
/// Room around the main part, and its widest contents.
const MARGIN: f32 = 24.0;
const WIDEST: f32 = 1360.0;
const SCROLL_W: f32 = 8.0;
/// The part of the main part left to the splitter of the side bar.
const EDGE: f32 = 3.0;
/// The top of the ranking and of a card.
const TITLE_H: f32 = 32.0;
const HEAD_H: f32 = 68.0;
/// Radius of the circle with the initial of a player.
pub(super) const HEAD_RADIUS: f32 = 34.0;
/// A box: the least it needs, its room inside, and the heights of what it has.
const BOX_MIN: f32 = 250.0;
const BOX_MARGIN: f32 = 14.0;
const BOX_TITLE_H: f32 = 30.0;
const FIGURE_H: f32 = 40.0;
const NICK_H: f32 = 20.0;
const GAP: f32 = 12.0;
pub(super) const LINE_H: f32 = 18.0;

/// What can be clicked in the space.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Hit {
    Ranking(Ranking),
    Race(Option<Race>),
    Region(Option<Region>),
    /// A player seen lately.
    Seen(usize),
    /// Downloads the rankings again, or reads the games again.
    Update,
    /// A player of the ranking.
    Row(usize),
    /// Looks for the nick written.
    Find,
    /// A page of the ranking.
    Page(usize),
    Scrollbar,
    /// Goes back to the ranking.
    Back,
    /// A nick on Battle.net: tells its gateway.
    Nick(usize),
    /// The games of a format, or of all.
    Format(Option<Format>),
    /// The games of a server, or of all.
    Server(Option<Server>),
    /// The games against a race, or against all.
    Rival(Option<Race>),
    /// A page of the games.
    Games(usize),
    /// Opens the replay of a game of the page.
    Open(usize),
    /// Saves the replay of a game of the page.
    Keep(usize),
    /// Asks again for what failed.
    Retry,
    /// Looks for the name of the player on both servers.
    FindName,
    /// The rest of the space.
    Rest,
}

impl Hit {
    /// Whether the pointer is a hand over it.
    pub(crate) fn is_button(self) -> bool {
        !matches!(self, Hit::Scrollbar | Hit::Rest | Hit::Nick(_))
    }

    /// Whether a second click in a row does it again: the others change what is under the pointer.
    pub(crate) fn repeats(self) -> bool {
        matches!(self, Hit::Page(_) | Hit::Games(_) | Hit::Scrollbar)
    }
}

/// A button with a text, and a race before it.
pub(super) struct Chip {
    pub hit: Hit,
    pub race: Option<Race>,
    pub text: String,
    pub at: D2D_RECT_F,
    pub is_on: bool,
    /// It does nothing now, as the page before the first.
    pub is_off: bool,
}

/// A button to place.
struct Offer {
    hit: Hit,
    race: Option<Race>,
    text: String,
    is_on: bool,
}

/// The columns of a ranking.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum RankColumn {
    Place,
    Player,
    RealName,
    Country,
    Rating,
    Games,
    Change,
    Wins,
    Record,
    Site,
    Game,
}

/// The columns of the games.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum GameColumn {
    Date,
    Server,
    Map,
    Rival,
    Length,
    Result,
    Replay,
}

/// What the side bar shows.
#[derive(Default)]
pub(super) struct SideRects {
    pub at: D2D_RECT_F,
    /// The choice of ranking.
    pub segment: Vec<Chip>,
    pub labels: Vec<Label>,
    pub chips: Vec<Chip>,
    pub seen: Vec<D2D_RECT_F>,
}

/// The title of some filters.
pub(super) struct Label {
    pub text: &'static str,
    pub at: D2D_RECT_F,
}

/// The ranking, with the scroll applied.
pub(super) struct RankingRects {
    pub title: D2D_RECT_F,
    pub update: Chip,
    pub table: Table<RankColumn>,
    /// Said in the place of the rows.
    pub nobody: Option<Vec<String>>,
    pub nobody_at: D2D_RECT_F,
    pub pager: Option<Pager>,
    pub note: Option<D2D_RECT_F>,
    pub find: Option<Chip>,
}

/// The buttons of the pages, and what the page shows.
pub(super) struct Pager {
    pub text: String,
    pub text_at: D2D_RECT_F,
    pub chips: Vec<Chip>,
}

/// A figure in its place.
pub(super) struct PlacedFigure {
    pub figure: Figure,
    pub at: D2D_RECT_F,
}

/// A nick in its place.
pub(super) struct PlacedNick {
    pub name: String,
    pub at: D2D_RECT_F,
}

/// A box of a server in its place.
pub(super) struct PlacedBox {
    pub title: &'static str,
    pub at: D2D_RECT_F,
    pub figures: Vec<PlacedFigure>,
    pub nicks: Vec<PlacedNick>,
    pub notes: Vec<String>,
    pub notes_top: f32,
    /// Its nicks tell their gateway.
    has_gateways: bool,
    bottom: f32,
}

/// Something to say over the games.
pub(super) struct Notice {
    pub lines: Vec<String>,
    pub at: D2D_RECT_F,
    pub button: Chip,
}

/// What can be done with the replay of a game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ReplayState {
    Kept,
    /// The server does not keep it any more.
    Gone,
    /// It has to be asked to StarCraft, which is not open.
    GameClosed,
}

/// The buttons of a game.
pub(super) struct GameButtons {
    pub open: D2D_RECT_F,
    pub keep: D2D_RECT_F,
    pub state: ReplayState,
}

/// The games of a card.
pub(super) struct GamesRects {
    pub title: D2D_RECT_F,
    pub chips: Vec<Chip>,
    pub table: Table<GameColumn>,
    pub buttons: Vec<GameButtons>,
    /// Said under the games, or in their place.
    pub status: &'static str,
    pub status_at: D2D_RECT_F,
    /// Goes on looking when none of those read goes with the filters.
    pub older: Option<Chip>,
    pub pager: Option<Pager>,
}

/// The card of a player, with the scroll applied.
pub(super) struct CardRects {
    pub back: Chip,
    pub update: Chip,
    pub head: D2D_RECT_F,
    pub boxes: Vec<PlacedBox>,
    pub notice: Option<Notice>,
    pub games: Option<GamesRects>,
}

pub(super) enum MainRects {
    Ranking(Box<RankingRects>),
    Card(Box<CardRects>),
}

/// Where everything goes.
#[derive(Default)]
pub(crate) struct Rects {
    pub(super) side: Option<SideRects>,
    /// The place of the documents.
    pub(super) area: D2D_RECT_F,
    pub(super) main: Option<MainRects>,
    /// How tall the main part is, seen or not.
    height: f32,
}

impl Rects {
    pub(crate) fn area(&self) -> D2D_RECT_F {
        self.area
    }

    /// Whether the wheel over a point moves the main part.
    pub(crate) fn scrolls_at(&self, x: f32, y: f32) -> bool {
        self.main.is_some() && contains(&self.area, x, y)
    }

    /// The scroll closest to `scroll` with which a row of the ranking is seen whole, under the titles.
    pub(crate) fn scroll_to_row(&self, row: usize, scroll: f32) -> f32 {
        let Some(MainRects::Ranking(ranking)) = &self.main else { return scroll };
        let Some(at) = ranking.table.rows.get(row) else { return scroll };
        let above = self.area.top + TITLES_H - at.top;
        let below = at.bottom - self.area.bottom;
        scroll - above.max(0.0) + below.max(0.0)
    }
}

fn chip_width(g: &Gfx, text: &str, race: Option<Race>) -> f32 {
    let icon = if race.is_some() { CHIP_ICON } else { 0.0 };
    g.measure(text, &g.fonts.small) + 22.0 + icon
}

fn place(g: &Gfx, flow: &mut Flow, chips: &mut Vec<Chip>, offers: impl IntoIterator<Item = Offer>) {
    for Offer { hit, race, text, is_on } in offers {
        let at = flow.next(chip_width(g, &text, race));
        chips.push(Chip { hit, race, text, at, is_on, is_off: false });
    }
}

/// A button on its own.
fn button(g: &Gfx, hit: Hit, text: String, (left, top): (f32, f32), height: f32) -> Chip {
    let width = g.measure(&text, &g.fonts.body) + 24.0;
    Chip { hit, race: None, text, at: rect(left, top, left + width, top + height), is_on: false, is_off: false }
}

const RACES: [Option<Race>; 4] = [None, Some(Race::Protoss), Some(Race::Terran), Some(Race::Zerg)];

fn region_label(region: Option<Region>) -> &'static str {
    let t = s::tr();
    match region {
        None => t.players_world,
        Some(Region::Europe) => t.players_europe,
        Some(Region::NorthAmerica) => t.players_north_america,
        Some(Region::SouthAmerica) => t.players_south_america,
    }
}

/// Places the filters in the side bar and, in `area`, what is shown in the place of the documents.
pub(crate) fn layout(g: &Gfx, space: &mut PlayersSpace, side: Option<(D2D_RECT_F, D2D_RECT_F)>, area: Option<D2D_RECT_F>) -> Rects {
    let mut rects = Rects { side: side.map(|(segment, filters)| side_rects(g, space, segment, filters)), ..Rects::default() };
    let Some(area) = area else { return rects };
    rects.area = area;
    let put = |space: &PlayersSpace| {
        let left = area.left + MARGIN;
        let down = Down { left, right: (area.right - MARGIN).min(left + WIDEST), y: area.top + 16.0 - space.scroll };
        let (main, bottom) = match space.main {
            Main::Documents => return None,
            Main::Ranking => ranking_rects(g, space, down),
            Main::Card => card_rects(g, space, down)?,
        };
        Some((main, bottom + MARGIN - area.top + space.scroll))
    };
    let Some((main, height)) = put(space) else { return rects };
    let scroll = space.scroll.clamp(0.0, (height - (area.bottom - area.top)).max(0.0));
    let is_right = scroll.to_bits() == space.scroll.to_bits();
    space.scroll = scroll;
    rects.height = height;
    rects.main = if is_right { Some(main) } else { put(space).map(|(main, _)| main) };
    rects
}

fn side_rects(g: &Gfx, space: &PlayersSpace, segment: D2D_RECT_F, filters: D2D_RECT_F) -> SideRects {
    let t = s::tr();
    let half = (segment.right - segment.left) / 2.0;
    let choice = |i: usize, ranking, text: &str| {
        let left = segment.left + i as f32 * half;
        let at = rect(left, segment.top, left + half, segment.top + SEGMENT_H);
        Chip { hit: Hit::Ranking(ranking), race: None, text: text.to_owned(), at, is_on: space.ranking == ranking, is_off: false }
    };
    let mut side = SideRects {
        at: filters,
        segment: vec![choice(0, Ranking::Korea, t.players_korean), choice(1, Ranking::League, "BSL")],
        ..SideRects::default()
    };
    let mut down = Down { left: filters.left + SIDE_MARGIN, right: filters.right - SIDE_MARGIN, y: filters.top };
    let mut group = |side: &mut SideRects, text, offers: Vec<Offer>| {
        down.take(LABEL_GAP - 8.0);
        side.labels.push(Label { text, at: down.take(LABEL_H) });
        down.take(4.0);
        let mut flow = Flow::new((down.left, down.right), down.y, CHIP_H, 5.0);
        place(g, &mut flow, &mut side.chips, offers);
        down.y = flow.bottom() + 8.0;
    };
    if space.ranking == Ranking::League {
        let regions = std::iter::once(None).chain(Region::ALL.into_iter().map(Some));
        let regions = regions.map(|region| Offer {
            hit: Hit::Region(region),
            race: None,
            text: region_label(region).to_owned(),
            is_on: space.region == region,
        });
        group(&mut side, t.players_region, regions.collect());
    }
    let races = RACES.map(|race| Offer {
        hit: Hit::Race(race),
        race,
        text: race.map_or(t.players_all, race_name).to_owned(),
        is_on: space.race == race,
    });
    group(&mut side, t.players_race, races.into());
    if !space.seen.is_empty() {
        down.take(LABEL_GAP - 8.0);
        side.labels.push(Label { text: t.players_seen, at: down.take(LABEL_H) });
        down.take(2.0);
        side.seen = space.seen.iter().map(|_| rect(filters.left, down.y, filters.right, down.take(SEEN_H).bottom)).collect();
    }
    side
}

/// The columns of the ranking shown.
fn rank_columns(ranking: Ranking) -> Vec<Column<RankColumn>> {
    use RankColumn as C;
    use Side::{Left, Right};

    let t = s::tr();
    let column = |kind, title, side, width, share, drop| Column { kind, title, side, width, share, drop };
    let place = column(C::Place, "#", Right, 46.0, 0.0, None);
    let player = column(C::Player, t.players_col_player, Left, 160.0, 1.6, None);
    let site = |width| column(C::Site, "ShieldBattery", Left, width, 1.4, Some(2));
    let game = column(C::Game, "Battle.net", Left, 160.0, 1.0, Some(3));
    match ranking {
        Ranking::Korea => vec![
            place,
            player,
            column(C::RealName, t.players_col_name, Left, 126.0, 1.0, Some(4)),
            column(C::Rating, "MMR", Right, 72.0, 0.4, None),
            column(C::Games, t.players_col_games, Right, 82.0, 0.4, Some(1)),
            column(C::Wins, t.players_col_wins, Right, 86.0, 0.4, None),
            column(C::Site, "", Left, 14.0, 0.2, Some(2)),
            site(180.0),
            game,
        ],
        Ranking::League => vec![
            place,
            player,
            column(C::Country, t.players_col_country, Left, 84.0, 0.6, Some(4)),
            column(C::Rating, "Rating", Right, 76.0, 0.4, None),
            column(C::Change, t.players_col_change, Right, 112.0, 0.4, Some(1)),
            column(C::Record, t.players_col_record, Right, 92.0, 0.4, None),
            column(C::Site, "", Left, 14.0, 0.2, Some(2)),
            site(180.0),
            game,
        ],
    }
}

/// Why there are no rows.
fn why_nobody(space: &PlayersSpace) -> String {
    let t = s::tr();
    match &space.rankings.problem {
        _ if space.ranking == Ranking::Korea || !space.rankings.bsl.is_empty() => t.players_none.to_owned(),
        _ if space.loading => t.players_loading.to_owned(),
        Some(problem) => fill(t.players_ranking_problem, &[problem]),
        None => t.players_empty.to_owned(),
    }
}

fn ranking_rects(g: &Gfx, space: &PlayersSpace, mut down: Down) -> (MainRects, f32) {
    let t = s::tr();
    let mut title = down.take(TITLE_H);
    let update = update_button(g, title);
    title.right = update.at.left - GAP;
    down.take(8.0);
    let table = Table::new(rank_columns(space.ranking), (down.left, down.right), down.y, space.shown.len(), ROW_H);
    down.y = table.at.bottom;
    let nobody = space.shown.is_empty().then(|| wrap(g, &why_nobody(space), down.right - down.left - 20.0, &g.fonts.body));
    let nobody_at = down.take(nobody.as_ref().map_or(0.0, |lines| lines.len() as f32 * LINE_H + 20.0));
    down.take(12.0);
    let first = space.page * PER_PAGE;
    let text = fill(t.players_range, &[&(first + space.shown.len().min(1)), &(first + space.shown.len()), &space.found]);
    let pager = (space.found > 0).then(|| pager(g, down.take(PAGER_H), text, Hit::Page, space.page, Some(space.last_page())));
    let note = space.shown.iter().any(|e| e.is_past).then(|| {
        down.take(8.0);
        down.take(LINE_H)
    });
    let nick = space.search.trim();
    let find = (!nick.is_empty()).then(|| {
        down.take(if space.found > 0 { 12.0 } else { 0.0 });
        let line = down.take(BUTTON_H);
        button(g, Hit::Find, fill(t.players_find, &[&nick]), (line.left, line.top), BUTTON_H)
    });
    (MainRects::Ranking(Box::new(RankingRects { title, update, table, nobody, nobody_at, pager, note, find })), down.y)
}

/// The button at the end of the first line; its icon goes in the room of a race.
fn update_button(g: &Gfx, line: D2D_RECT_F) -> Chip {
    let text = s::tr().players_update.to_owned();
    let width = g.measure(&text, &g.fonts.small) + 20.0 + CHIP_ICON;
    let at = rect(line.right - width, line.top + 3.0, line.right, line.top + 3.0 + CHIP_H + 2.0);
    Chip { hit: Hit::Update, race: None, text, at, is_on: false, is_off: false }
}

/// The buttons that go to other pages. Without `last`, there are more than those known.
fn pager(g: &Gfx, line: D2D_RECT_F, text: String, hit: fn(usize) -> Hit, page: usize, last: Option<usize>) -> Pager {
    let t = s::tr();
    let mut x = line.left;
    let mut chips = Vec::new();
    let mut put = |x: &mut f32, text: &str, to: Option<usize>| {
        let width = g.measure(text, &g.fonts.small) + 22.0;
        chips.push(Chip {
            hit: to.map_or(Hit::Rest, hit),
            race: None,
            text: text.to_owned(),
            at: rect(*x, line.top, *x + width, line.bottom),
            is_on: false,
            is_off: to.is_none(),
        });
        *x += width + 6.0;
    };
    let before = page.checked_sub(1);
    put(&mut x, "«", before.map(|_| 0));
    put(&mut x, t.players_previous, before);
    let width = g.measure(&text, &g.fonts.body) + 16.0;
    let text_at = rect(x, line.top, x + width, line.bottom);
    x += width + 6.0;
    let has_next = last.is_none_or(|last| page < last);
    put(&mut x, t.players_next, has_next.then_some(page + 1));
    put(&mut x, "»", last.filter(|_| has_next));
    Pager { text, text_at, chips }
}

/// What to say over the games, and the button that does something about it.
struct Warning {
    text: String,
    hit: Hit,
    label: String,
}

fn warning(space: &PlayersSpace) -> Option<Warning> {
    let t = s::tr();
    let sheet = space.sheet()?;
    if !sheet.has_accounts() {
        let label = fill(t.players_find, &[&space.name()]);
        return Some(Warning { text: t.players_unknown.to_owned(), hit: Hit::FindName, label });
    }
    let (server, problem) = sheet.problem()?;
    let text = match problem {
        Error::GameClosed | Error::GameSilent => problem.to_string(),
        _ => fill(t.players_server_problem, &[&server_name(server), problem]),
    };
    Some(Warning { text, hit: Hit::Retry, label: t.players_retry.to_owned() })
}

/// Places what a server says in a box of a width; its height comes after, with those next to it.
fn place_box(g: &Gfx, server: ServerBox, (left, top): (f32, f32), width: f32) -> PlacedBox {
    let inside = (left + BOX_MARGIN, left + width - BOX_MARGIN);
    let mut y = top + BOX_TITLE_H + 6.0;
    let mut figures = Vec::new();
    if !server.figures.is_empty() {
        let mut flow = Flow::new(inside, y, FIGURE_H, 20.0);
        for figure in server.figures {
            let width = g.measure(&figure.value, &g.fonts.figure).max(g.measure(figure.label, &g.fonts.small)).ceil() + 2.0;
            figures.push(PlacedFigure { figure, at: flow.next(width) });
        }
        y = flow.bottom() + 6.0;
    }
    let mut nicks = Vec::new();
    if !server.nicks.is_empty() {
        let mut flow = Flow::new(inside, y, NICK_H, 4.0);
        for name in server.nicks {
            let at = flow.next(g.measure(&name, &g.fonts.mono).ceil() + 18.0);
            nicks.push(PlacedNick { name, at });
        }
        y = flow.bottom() + 6.0;
    }
    let notes: Vec<String> = server.notes.iter().flat_map(|note| wrap(g, note, inside.1 - inside.0, &g.fonts.small)).collect();
    let bottom = y + notes.len() as f32 * LINE_H + 8.0;
    let at = rect(left, top, left + width, bottom);
    PlacedBox { title: server.title, at, figures, nicks, notes, notes_top: y, has_gateways: server.title == "Battle.net", bottom }
}

fn card_rects(g: &Gfx, space: &PlayersSpace, mut down: Down) -> Option<(MainRects, f32)> {
    let sheet = space.sheet()?;
    let t = s::tr();
    let line = down.take(TITLE_H);
    let update = update_button(g, line);
    let width = g.measure(t.players_back, &g.fonts.small) + 24.0;
    let back = rect(line.left, update.at.top, line.left + width, update.at.bottom);
    let back = Chip { hit: Hit::Back, race: None, text: t.players_back.to_owned(), at: back, is_on: false, is_off: false };
    down.take(8.0);
    let head = down.take(HEAD_H);
    down.take(16.0);

    // As many boxes side by side as fit, as tall as the tallest.
    let mut boxes = space.boxes();
    let room = down.right - down.left + GAP;
    let columns = (room / (BOX_MIN + GAP)).floor().clamp(1.0, boxes.len().max(1) as f32);
    let width = room / columns - GAP;
    let mut placed: Vec<PlacedBox> = Vec::new();
    while !boxes.is_empty() {
        let rest = boxes.split_off(boxes.len().min(columns as usize));
        let top = down.y;
        let row = boxes.into_iter().enumerate().map(|(i, b)| place_box(g, b, (down.left + i as f32 * (width + GAP), top), width));
        let mut row: Vec<PlacedBox> = row.collect();
        let bottom = row.iter().map(|b| b.bottom).fold(top, f32::max);
        for b in &mut row {
            b.at.bottom = bottom;
        }
        placed.append(&mut row);
        down.y = bottom + GAP;
        boxes = rest;
    }
    down.take(8.0);

    let notice = warning(space).map(|Warning { text, hit, label }| {
        // The button goes at the end of the text.
        let mut button = button(g, hit, label, (0.0, 0.0), BUTTON_H);
        let button_w = button.at.right;
        let lines = wrap(g, &text, down.right - down.left - button_w - 44.0, &g.fonts.body);
        let at = down.take((lines.len() as f32 * LINE_H).max(BUTTON_H) + 20.0);
        let (right, middle) = (at.right - 12.0, f32::midpoint(at.top, at.bottom));
        button.at = rect(right - button_w, middle - BUTTON_H / 2.0, right, middle + BUTTON_H / 2.0);
        down.take(16.0);
        Notice { lines, at, button }
    });
    let games = sheet.has_accounts().then(|| games_rects(g, sheet, &mut down));
    Some((MainRects::Card(Box::new(CardRects { back, update, head, boxes: placed, notice, games })), down.y))
}

fn games_rects(g: &Gfx, sheet: &super::Sheet, down: &mut Down) -> GamesRects {
    let t = s::tr();
    let title_w = g.measure(t.players_recent, &g.fonts.figure) + 16.0;
    let title = rect(down.left, down.y, down.left + title_w, down.y + CHIP_H);
    let mut flow = Flow::new((down.left, down.right), down.y, CHIP_H, 5.0);
    flow.next(title_w);
    let mut chips = Vec::new();
    let formats = Format::ALL.into_iter().map(Some).chain([None]).map(|format| Offer {
        hit: Hit::Format(format),
        race: None,
        text: format.map_or(t.players_all, Format::name).to_owned(),
        is_on: sheet.filters.format == format,
    });
    place(g, &mut flow, &mut chips, formats);
    flow.x += GAP;
    let servers = [None, Some(Server::ShieldBattery), Some(Server::BattleNet)].map(|server| Offer {
        hit: Hit::Server(server),
        race: None,
        text: server.map_or(t.players_any_server, server_name).to_owned(),
        is_on: sheet.filters.server == server,
    });
    place(g, &mut flow, &mut chips, servers);
    flow.x += GAP;
    let races = RACES.map(|race| Offer {
        hit: Hit::Rival(race),
        race,
        text: race.map_or(t.players_any_race, |_| t.players_versus).to_owned(),
        is_on: sheet.filters.rival == race,
    });
    if sheet.filters.has_duels() {
        place(g, &mut flow, &mut chips, races);
    }
    down.y = flow.bottom() + 8.0;

    let small = |text: &str| g.measure(text, &g.fonts.small);
    let keep_w = small(t.players_keep) + 20.0;
    let open_w = small(t.players_open) + 26.0;
    let replay_w = (keep_w + open_w + 26.0).max(small(t.players_replay_closed) + 24.0);
    let games = sheet.shown();
    let table = Table::new(game_columns(replay_w), (down.left, down.right), down.y, games.len(), GAME_H);
    down.y = table.at.bottom;
    let now = SystemTime::now();
    let buttons = games.iter().zip(&table.rows).map(|(game, row)| {
        let top = row.top + (GAME_H - SMALL_BUTTON_H) / 2.0;
        let keep = rect(row.right - 10.0 - keep_w, top, row.right - 10.0, top + SMALL_BUTTON_H);
        let state = if !game.has_replay(now) {
            ReplayState::Gone
        } else if game.server == Server::BattleNet && sheet.is_game_closed() {
            ReplayState::GameClosed
        } else {
            ReplayState::Kept
        };
        GameButtons { open: rect(keep.left - 6.0 - open_w, top, keep.left - 6.0, keep.bottom), keep, state }
    });
    let buttons = buttons.collect();
    let status = match () {
        () if sheet.is_loading() => t.players_loading_games,
        () if games.is_empty() && sheet.has_more() => t.players_none_so_far,
        () if games.is_empty() => t.players_no_games,
        () => "",
    };
    let status_at = down.take(if status.is_empty() { 0.0 } else { GAME_H });
    down.take(12.0);
    let pager = (!games.is_empty()).then(|| {
        let first = sheet.filters.page * super::sheet::GAMES_PER_PAGE;
        let more = if sheet.has_more() { "+" } else { "" };
        let text = fill(t.players_range, &[&(first + 1), &(first + games.len()), &format!("{}{more}", sheet.count())]);
        // While games are being read, there is no telling whether there is another page.
        let last = if sheet.is_loading() { Some(sheet.filters.page) } else { sheet.last_page() };
        pager(g, down.take(PAGER_H), text, Hit::Games, sheet.filters.page, last)
    });
    let older = (games.is_empty() && sheet.has_more() && !sheet.is_loading()).then(|| {
        let line = down.take(BUTTON_H);
        button(g, Hit::Games(sheet.filters.page), t.players_older.to_owned(), (line.left + 10.0, line.top), BUTTON_H)
    });
    GamesRects { title, chips, table, buttons, status, status_at, older, pager }
}

fn game_columns(replay_w: f32) -> Vec<Column<GameColumn>> {
    use GameColumn as C;
    use Side::{Left, Right};

    let t = s::tr();
    let column = |kind, title, side, width, share, drop| Column { kind, title, side, width, share, drop };
    vec![
        column(C::Date, t.players_col_date, Left, 108.0, 0.4, None),
        column(C::Server, t.players_col_server, Left, 108.0, 0.3, Some(3)),
        column(C::Map, t.players_col_map, Left, 140.0, 0.8, Some(1)),
        column(C::Rival, t.players_col_rival, Left, 158.0, 3.0, None),
        column(C::Length, t.players_col_length, Right, 78.0, 0.2, Some(2)),
        column(C::Result, t.players_col_result, Left, 82.0, 0.3, None),
        column(C::Replay, t.players_replay_title, Right, replay_w, 0.0, None),
    ]
}

/// Thumb of the scroll bar, if it is needed.
pub(crate) fn thumb(space: &PlayersSpace, r: &Rects) -> Option<D2D_RECT_F> {
    let height = r.area.bottom - r.area.top;
    if r.main.is_none() || r.height <= height + 0.5 {
        return None;
    }
    let size = (height * height / r.height).max(24.0);
    let at = r.area.top + (height - size) * space.scroll / (r.height - height);
    Some(rect(r.area.right - SCROLL_W, at, r.area.right - 2.0, at + size))
}

/// The scroll for a thumb moved `dy` from where it was with scroll `from`.
pub(crate) fn dragged(space: &PlayersSpace, r: &Rects, from: f32, dy: f32) -> f32 {
    let height = r.area.bottom - r.area.top;
    let track = thumb(space, r).map_or(1.0, |t| height - (t.bottom - t.top));
    from + dy * (r.height - height) / track.max(1.0)
}

/// What is under the pointer.
pub(crate) fn hit(space: &PlayersSpace, r: &Rects, x: f32, y: f32) -> Option<Hit> {
    let on = |chip: &&Chip| !chip.is_off && contains(&chip.at, x, y);
    if let Some(side) = &r.side {
        if let Some(chip) = side.segment.iter().find(on) {
            return Some(chip.hit);
        }
        if contains(&side.at, x, y) && x < side.at.right - EDGE {
            let seen = || side.seen.iter().position(|b| contains(b, x, y)).map(Hit::Seen);
            return Some(side.chips.iter().find(on).map(|c| c.hit).or_else(seen).unwrap_or(Hit::Rest));
        }
    }
    // The splitter of the side bar goes a little over the main part.
    let main = r.main.as_ref().filter(|_| contains(&r.area, x, y) && x >= r.area.left + EDGE)?;
    if x >= r.area.right - SCROLL_W - 2.0 && thumb(space, r).is_some() {
        return Some(Hit::Scrollbar);
    }
    let found = match main {
        MainRects::Ranking(ranking) => {
            let chips = std::iter::once(&ranking.update).chain(ranking.pager.iter().flat_map(|p| &p.chips)).chain(&ranking.find);
            // The titles cover the rows that go under them.
            let is_covered = contains(&ranking.table.titles(r.area), x, y);
            let row = || ranking.table.rows.iter().position(|b| !is_covered && contains(b, x, y)).map(Hit::Row);
            chips.into_iter().find(on).map(|c| c.hit).or_else(row)
        }
        MainRects::Card(card) => card_hit(card, r.area, x, y),
    };
    Some(found.unwrap_or(Hit::Rest))
}

fn card_hit(card: &CardRects, area: D2D_RECT_F, x: f32, y: f32) -> Option<Hit> {
    let on = |chip: &&Chip| !chip.is_off && contains(&chip.at, x, y);
    let games = card.games.as_ref();
    if games.is_some_and(|games| contains(&games.table.titles(area), x, y)) {
        return None;
    }
    let chips = [&card.back, &card.update].into_iter().chain(card.notice.as_ref().map(|n| &n.button));
    let chips = chips.chain(games.into_iter().flat_map(|g| g.chips.iter().chain(&g.older).chain(g.pager.iter().flat_map(|p| &p.chips))));
    let nick = || {
        let nicks = card.boxes.iter().filter(|b| b.has_gateways).flat_map(|b| &b.nicks);
        nicks.into_iter().position(|n| contains(&n.at, x, y)).map(Hit::Nick)
    };
    let button = || {
        let mut kept = games?.buttons.iter().enumerate().filter(|(_, b)| b.state == ReplayState::Kept);
        kept.find_map(|(i, b)| match () {
            () if contains(&b.open, x, y) => Some(Hit::Open(i)),
            () if contains(&b.keep, x, y) => Some(Hit::Keep(i)),
            () => None,
        })
    };
    chips.into_iter().find(on).map(|c| c.hit).or_else(nick).or_else(button)
}

impl CardRects {
    /// The place of a nick of Battle.net.
    pub(super) fn nick(&self, index: usize) -> Option<D2D_RECT_F> {
        self.boxes.iter().filter(|b| b.has_gateways).flat_map(|b| &b.nicks).nth(index).map(|n| n.at)
    }
}

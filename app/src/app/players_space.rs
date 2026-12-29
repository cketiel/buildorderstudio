//! The Players space: choosing a player, reading their games and opening their replays.

use std::path::PathBuf;

use players::game::Game;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

use crate::i18n::fill;
use crate::services::players::{self as service, News, Purpose, Refresh, Window};
use crate::settings::Panel;
use crate::strings as s;
use crate::ui::players::{self as space, Ask, Filters, Hit, Main, Ranking, Who};

use super::{App, Deferred, Drag, Focus, contains};

/// Timer that asks for the games of the player chosen: going quickly over the list asks for nobody's.
pub(crate) const PLAYERS_TIMER: usize = 2;
const PLAYERS_WAIT_MS: u32 = 350;
/// Pixels a notch of the wheel moves the ranking and the card.
const WHEEL_STEP: f32 = 3.0 * space::ROW_H;

impl App {
    fn window(&self) -> Window {
        Window::new(self.hwnd)
    }

    /// Whether a ranking or a card is in the place of the documents.
    pub(super) fn players_shown(&self) -> bool {
        self.settings.panel == Panel::Players && self.players.main != Main::Documents
    }

    fn player_card_shown(&self) -> bool {
        self.settings.panel == Panel::Players && self.players.main == Main::Card
    }

    /// Gets the space ready and shows it: the rankings are read once, and downloaded when they are old. With the
    /// program just started nothing is downloaded: nobody has asked for it.
    pub(super) fn open_players(&mut self, is_start: bool) {
        self.players.reopen();
        self.players.rebuild(&self.settings.players_seen);
        let is_old = self.players.rankings.date.is_none();
        if !self.players.loading && (is_old || !self.players.asked) {
            self.load_rankings(if is_start { Refresh::Never } else { Refresh::IfOld });
            self.players.asked = !is_start;
        }
    }

    fn load_rankings(&mut self, refresh: Refresh) {
        self.players.loading = true;
        service::load_rankings(self.window(), refresh);
        self.invalidate();
    }

    /// Downloads the rankings again, and forgets the games read.
    pub(super) fn refresh_players(&mut self) {
        if !self.players.loading {
            self.players.asked = true;
            self.load_rankings(Refresh::Always);
        }
        self.players.forget();
        self.ask_soon();
        self.relayout();
    }

    /// Places the parts of the space.
    pub(super) fn layout_players(&mut self) {
        if self.settings.panel != Panel::Players {
            self.players_rects = space::Rects::default();
            return;
        }
        let area = self.players_shown().then_some(self.shell.viewer);
        let side = self.shell.segment.zip(self.shell.filters);
        self.players_rects = space::layout(&self.gfx, &mut self.players, side, area);
    }

    /// What is under the pointer in the space.
    pub(super) fn players_hit(&self) -> Option<Hit> {
        let (x, y) = self.mouse;
        if self.settings.panel != Panel::Players || self.shell.splitter.is_some_and(|s| contains(&s, x, y)) {
            return None;
        }
        space::hit(&self.players, &self.players_rects, x, y)
    }

    fn select_player(&mut self, who: Who) {
        self.commit_field();
        self.players.select(who);
        self.player_chosen();
    }

    /// Chooses the first player found, or looks for the nick written when there is none.
    pub(super) fn find_player(&mut self) {
        let nick = self.players.search.trim().to_owned();
        if !nick.is_empty() {
            let who = self.players.who_at(0).unwrap_or(Who::Nick(nick));
            self.select_player(who);
        }
    }

    /// Remembers the player chosen and, in a moment, asks for their games.
    fn player_chosen(&mut self) {
        if self.players.remember(&mut self.settings.players_seen) {
            self.settings.save();
            self.players.list_seen(&self.settings.players_seen);
        }
        self.ask_soon();
        self.relayout();
    }

    fn ask_soon(&self) {
        // SAFETY: `self.hwnd` is our window.
        unsafe {
            SetTimer(Some(self.hwnd), PLAYERS_TIMER, PLAYERS_WAIT_MS, None);
        }
    }

    /// Asks for what the card shown lacks.
    pub(crate) fn ask_for_games(&mut self) {
        // SAFETY: `self.hwnd` is our window.
        unsafe {
            let _ = KillTimer(Some(self.hwnd), PLAYERS_TIMER);
        }
        if !self.player_card_shown() {
            return;
        }
        let window = self.window();
        for ask in self.players.sheet_mut().map(space::Sheet::asks).unwrap_or_default() {
            match ask {
                Ask::Page(query) => service::load_page(window, query),
                Ask::Profile(toon) => service::load_profile(window, toon),
            }
        }
        self.relayout();
    }

    pub(super) fn players_click(&mut self, hit: Hit) -> Option<Deferred> {
        self.search_focused = false;
        self.focus = Focus::Tree;
        let seen = &self.settings.players_seen;
        match hit {
            Hit::Ranking(ranking) => self.players.set_ranking(ranking, seen),
            Hit::Race(race) => self.players.set_race(race, seen),
            Hit::Region(region) => self.players.set_region(region, seen),
            Hit::Page(page) => {
                self.players.turn_to(page, seen);
            }
            Hit::Update => self.refresh_players(),
            Hit::Back => self.players.show_ranking(),
            Hit::Seen(row) => {
                let who = self.players.seen_at(row)?;
                let ranking = match who {
                    Who::Korean(_) => Ranking::Korea,
                    Who::League(_) => Ranking::League,
                    Who::Nick(_) => self.players.ranking,
                };
                if ranking != self.players.ranking {
                    self.players.set_ranking(ranking, seen);
                }
                self.select_player(who);
            }
            Hit::Row(row) => {
                let who = self.players.who_at(row)?;
                self.select_player(who);
            }
            Hit::Find => {
                let nick = self.players.search.trim().to_owned();
                self.select_player(Who::Nick(nick));
            }
            Hit::FindName => {
                let nick = self.players.name();
                self.select_player(Who::Nick(nick));
            }
            Hit::Scrollbar => self.players_scrollbar()?,
            Hit::Format(format) => self.choose_games(|filters| Filters { format, page: 0, ..filters }),
            Hit::Server(server) => self.choose_games(|filters| Filters { server, page: 0, ..filters }),
            Hit::Rival(rival) => self.choose_games(|filters| Filters { rival, page: 0, ..filters }),
            Hit::Games(page) => self.choose_games(|filters| Filters { page, ..filters }),
            Hit::Retry => {
                self.players.sheet_mut()?.retry();
                self.ask_for_games();
            }
            Hit::Open(index) => return self.open_game(index),
            Hit::Keep(index) => return self.keep_game(index),
            Hit::Nick(_) | Hit::Rest => {}
        }
        self.relayout();
        None
    }

    /// Changes the filters or the page of the games.
    fn choose_games(&mut self, change: impl FnOnce(Filters) -> Filters) {
        if let Some(sheet) = self.players.sheet_mut() {
            sheet.choose(change(sheet.filters));
        }
        self.ask_for_games();
    }

    // --- The replays ------------------------------------------------------------------

    /// Opens the replay of a game of the card.
    fn open_game(&mut self, index: usize) -> Option<Deferred> {
        let game = self.players.game(index)?.clone();
        let name = self.players.file_name(&game);
        self.fetch_game(game, service::replays_folder().join(name), Purpose::Open);
        None
    }

    /// Asks where to save the replay of a game of the card.
    fn keep_game(&mut self, index: usize) -> Option<Deferred> {
        if self.players.downloading.is_some() {
            return None;
        }
        let game = self.players.game(index)?.clone();
        let name = self.players.file_name(&game);
        Some(Deferred::ReplaySaveDialog(Box::new(game), self.settings.replays_dir(), name))
    }

    /// Downloads the replay of a game of the card; [`service::WM_PLAYERS`] reports the end.
    pub(crate) fn fetch_game(&mut self, game: Game, path: PathBuf, purpose: Purpose) {
        if self.players.downloading.is_none() {
            self.players.downloading = Some(game.id.clone());
            service::load_replay(self.window(), game, path, purpose);
            self.invalidate();
        }
    }

    /// Something asked for has arrived.
    pub(crate) fn players_news(&mut self) -> Option<Deferred> {
        let t = s::tr();
        let mut next = None;
        for news in service::take_news() {
            match news {
                News::Rankings(rankings) => {
                    self.players.loading = false;
                    self.players.rankings = *rankings;
                    self.players.rebuild(&self.settings.players_seen);
                    if let Some(problem) = &self.players.rankings.problem {
                        let notice = fill(t.players_ranking_problem, &[problem]);
                        self.set_notice(notice);
                    }
                }
                News::Page { query, result } => self.players.receive_page(&query, result),
                News::Profile { toon, result } => self.players.receive_profile(&toon, result),
                News::Replay { purpose, result } => {
                    self.players.downloading = None;
                    match (result, purpose) {
                        (Ok(path), Purpose::Open) => self.open(&path.to_string_lossy()),
                        (Ok(path), Purpose::Keep) => {
                            self.set_notice(fill(t.players_kept, &[&path.display()]));
                            self.refresh_explorer();
                        }
                        (Err(e), _) => {
                            next = Some(Deferred::Message(t.players_replay_title.to_owned(), fill(t.players_replay_problem, &[&e])));
                        }
                    }
                }
            }
        }
        // What has arrived can lead to more questions: another nick, or a page that is not full.
        self.ask_for_games();
        self.relayout();
        next
    }

    // --- The wheel, the scroll bars and the keyboard ------------------------------------

    fn scroll_players(&mut self, to: f32) {
        self.players.scroll = to;
        self.layout_players();
        self.update_hover();
        self.invalidate();
    }

    fn players_scrollbar(&mut self) -> Option<()> {
        let thumb = space::thumb(&self.players, &self.players_rects)?;
        let (y, scroll) = (self.mouse.1, self.players.scroll);
        if y >= thumb.top && y <= thumb.bottom {
            self.start_drag(Drag::PlayersThumb { from: (y, scroll) });
        } else {
            let area = self.players_rects.area();
            let page = (area.bottom - area.top) * 0.9;
            self.scroll_players(scroll + if y < thumb.top { -page } else { page });
        }
        Some(())
    }

    /// The thumb of a scroll bar was dragged from `y0`, where the scroll was `scroll`.
    pub(super) fn drag_players(&mut self, (y0, scroll): (f32, f32)) {
        self.scroll_players(space::dragged(&self.players, &self.players_rects, scroll, self.mouse.1 - y0));
    }

    /// The wheel over the space. Returns whether it was over it.
    pub(super) fn players_wheel(&mut self, notches: f32) -> bool {
        let (x, y) = self.mouse;
        let is_over = self.settings.panel == Panel::Players && self.players_rects.scrolls_at(x, y);
        if is_over {
            self.scroll_players(self.players.scroll - notches * WHEEL_STEP);
        }
        is_over
    }

    /// Goes to the player before or after the one chosen: to their row in the ranking, or to their card.
    fn step_player(&mut self, by: isize) {
        let Some(who) = self.players.step(by, &self.settings.players_seen) else { return };
        if self.players.main == Main::Card {
            self.players.select(who);
            self.player_chosen();
        } else if let Some(row) = self.players.mark(who) {
            self.layout_players();
            self.players.scroll = self.players_rects.scroll_to_row(row, self.players.scroll);
            self.relayout();
        }
    }

    /// Goes to another page: of the games in a card, or of the ranking.
    fn turn_page(&mut self, by: isize) {
        if self.players.main == Main::Card {
            let can = |sheet: &space::Sheet| if by < 0 { sheet.filters.page > 0 } else { sheet.has_next() && !sheet.is_loading() };
            if self.players.sheet().is_some_and(can) {
                self.choose_games(|filters| Filters { page: filters.page.saturating_add_signed(by), ..filters });
            }
        } else {
            self.players.turn(by, &self.settings.players_seen);
            self.relayout();
        }
    }

    /// Keys of the space. Returns whether the key was used: no key goes to the document behind it.
    pub(super) fn players_key(&mut self, key: VIRTUAL_KEY) -> bool {
        if !self.players_shown() {
            return false;
        }
        match key {
            VK_UP => self.step_player(-1),
            VK_DOWN => self.step_player(1),
            VK_LEFT | VK_PRIOR => self.turn_page(-1),
            VK_RIGHT | VK_NEXT => self.turn_page(1),
            VK_RETURN if self.players.main == Main::Ranking => {
                if let Some(who) = self.players.selected().cloned() {
                    self.select_player(who);
                }
            }
            VK_ESCAPE if self.players.main == Main::Card => {
                self.players.show_ranking();
                self.relayout();
            }
            VK_ESCAPE if !self.docs.is_empty() => {
                self.focus = Focus::Viewer;
                self.hide_card();
            }
            _ => {}
        }
        true
    }
}

//! Draws the Players space.

use players::battlenet::Gateway;
use players::game::{Game, Outcome, Rival};
use replay::header::Race;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::DirectWrite::IDWriteTextFormat;

use super::place::{
    CHIP_ICON, CardRects, Chip, GameButtons, GameColumn, GamesRects, HEAD_RADIUS, LINE_H, MainRects, Pager, PlacedBox, RankColumn,
    RankingRects, ReplayState,
};
use super::{Accounts, Entry, Hit, PlayersSpace, Ranking, Rects, Who, server_name, thumb, unix};
use crate::platform::gfx::{Gfx, Painter, rect, rgba};
use crate::strings as s;
use crate::ui::shell::{ICON_REFRESH, paint_tip, race_icon, race_name};
use crate::ui::table::{Side, Table};
use crate::ui::theme::{
    ACCENT, BG, BORDER, BUTTON, CARD, CARD_HOVER, CHOSEN, DANGER, FAINT, MUTED, PANEL, RACE_COLORS, ROW_LINE, SUCCESS, TEXT, WARNING, WHITE,
};
use crate::ui::view::centered;

/// Size of the icon of a race in a table and in a button.
const RACE_SIZE: f32 = 20.0;

/// Everything needed to draw the space for one frame.
pub(crate) struct Shown<'a> {
    pub space: &'a PlayersSpace,
    pub rects: &'a Rects,
    pub hover: Option<Hit>,
    /// The space has the keyboard.
    pub focused: bool,
}

fn inset(b: D2D_RECT_F) -> D2D_RECT_F {
    rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5)
}

fn color_of(race: Option<Race>) -> u32 {
    match race {
        Some(Race::Protoss) => RACE_COLORS[0],
        Some(Race::Terran) => RACE_COLORS[1],
        Some(Race::Zerg) => RACE_COLORS[2],
        _ => MUTED,
    }
}

/// The icon of a race, from `x` on in a line.
fn paint_race(p: &Painter<'_>, g: &Gfx, race: Option<Race>, x: f32, line: D2D_RECT_F) {
    let middle = f32::midpoint(line.top, line.bottom);
    if let Some(race) = race {
        race_icon(p, g, race, color_of(Some(race)), (x + RACE_SIZE / 2.0, middle), RACE_SIZE, 1.0);
    } else {
        p.circle(x + RACE_SIZE / 2.0, middle, 1.5, rgba(MUTED, 1.0));
    }
}

/// A button; `radius` tells the filters, which are round, from the rest.
fn paint_chip(p: &Painter<'_>, g: &Gfx, chip: &Chip, hover: Option<Hit>, radius: f32) {
    let pointed = !chip.is_off && hover == Some(chip.hit);
    let alpha = if chip.is_off { 0.35 } else { 1.0 };
    let (ground, border) = if chip.is_on { (CHOSEN, ACCENT) } else { (if pointed { CARD_HOVER } else { CARD }, BORDER) };
    p.fill_round(chip.at, radius, rgba(ground, alpha));
    p.stroke_round(inset(chip.at), radius, rgba(border, alpha), 1.0);
    let ink = match () {
        () if chip.is_on => WHITE,
        () if pointed || radius < 10.0 => TEXT,
        () => MUTED,
    };
    let mut text = chip.at;
    if let Some(race) = chip.race {
        // «vs» goes before the race, and the name of the race after it.
        let is_after = chip.text == s::tr().players_versus;
        let x = if is_after { chip.at.right - 9.0 - RACE_SIZE } else { chip.at.left + 8.0 };
        paint_race(p, g, Some(race), x, chip.at);
        if is_after {
            text.right -= CHIP_ICON;
        } else {
            text.left += CHIP_ICON;
        }
    }
    if chip.hit == Hit::Update {
        p.text(ICON_REFRESH, &g.fonts.icons, rect(chip.at.left + 8.0, chip.at.top, chip.at.left + 26.0, chip.at.bottom), rgba(ink, alpha));
        text.left += CHIP_ICON;
    }
    p.text(&chip.text, &g.fonts.small_center, text, rgba(ink, alpha));
}

/// Height of each of the two lines with the names of a game of teams.
const TEAM_LINE_H: f32 = 15.0;
/// Width of a flag, and of its room.
const FLAG_W: f32 = 20.0;
const FLAG_ROOM: f32 = FLAG_W + 7.0;

/// A word in a frame.
fn paint_tag(p: &Painter<'_>, g: &Gfx, text: &str, (left, middle): (f32, f32)) -> f32 {
    let right = left + g.measure(text, &g.fonts.small) + 16.0;
    let at = rect(left, middle - 9.0, right, middle + 9.0);
    p.stroke_round(inset(at), 9.0, rgba(BORDER, 1.0), 1.0);
    p.text(text, &g.fonts.small_center, at, rgba(MUTED, 1.0));
    right
}

// --- The side bar ---------------------------------------------------------------------

/// Draws the choice of ranking, the filters and the players seen last.
pub(crate) fn paint_side(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>) {
    let Some(side) = &v.rects.side else { return };
    let (f, t) = (&g.fonts, s::tr());
    for chip in &side.segment {
        if chip.is_on {
            p.fill_round(chip.at, 7.0, rgba(CHOSEN, 1.0));
        } else if v.hover == Some(chip.hit) {
            p.fill_round(chip.at, 7.0, rgba(CARD_HOVER, 1.0));
        }
        p.text(&chip.text, &f.body_center, chip.at, rgba(if chip.is_on { WHITE } else { MUTED }, 1.0));
    }
    if let [first, .., last] = side.segment.as_slice() {
        let whole = rect(first.at.left, first.at.top, last.at.right, last.at.bottom);
        p.stroke_round(inset(whole), 7.0, rgba(BORDER, 1.0), 1.0);
    }
    for chip in side.segment.iter().filter(|c| c.is_on) {
        p.stroke_round(inset(chip.at), 7.0, rgba(ACCENT, 1.0), 1.0);
    }
    p.clip(side.at);
    for label in &side.labels {
        p.text(&label.text.to_uppercase(), &f.section, label.at, rgba(MUTED, 1.0));
    }
    for chip in &side.chips {
        paint_chip(p, g, chip, v.hover, 12.0);
    }
    for (i, (at, entry)) in side.seen.iter().zip(&v.space.seen).enumerate() {
        if v.hover == Some(Hit::Seen(i)) {
            p.fill(*at, rgba(CARD_HOVER, 1.0));
        }
        let kind = match entry.who {
            Who::Korean(_) => t.players_korean,
            Who::League(_) => "BSL",
            Who::Nick(_) => "Nick",
        };
        let (left, right) = (at.left + 12.0, at.right - 14.0);
        paint_race(p, g, entry.race, left, *at);
        let kind_w = g.measure(kind, &f.small) + 8.0;
        p.text(&entry.name, &f.body, rect(left + RACE_SIZE + 8.0, at.top, right - kind_w, at.bottom), rgba(TEXT, 1.0));
        p.text(kind, &f.small_right, rect(right - kind_w, at.top, right, at.bottom), rgba(MUTED, 1.0));
    }
    p.unclip();
}

// --- The main part --------------------------------------------------------------------

/// Draws the ranking or the card, in the place of the documents.
pub(crate) fn paint_main(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>) {
    let area = v.rects.area;
    p.clip(area);
    p.fill(area, rgba(BG, 1.0));
    match &v.rects.main {
        Some(MainRects::Ranking(ranking)) => paint_ranking(p, g, v, ranking),
        Some(MainRects::Card(card)) => paint_card(p, g, v, card),
        None => {}
    }
    if let Some(b) = thumb(v.space, v.rects) {
        p.fill_round(b, 3.0, rgba(if v.hover == Some(Hit::Scrollbar) { MUTED } else { BORDER }, 1.0));
    }
    p.unclip();
}

/// The titles of a table, over the rows that go under them.
fn paint_titles<C: Copy>(p: &Painter<'_>, g: &Gfx, table: &Table<C>, area: D2D_RECT_F) {
    let at = table.titles(area);
    p.fill(at, rgba(BG, 1.0));
    for column in &table.columns {
        let font = if column.side == Side::Right { &g.fonts.section_right } else { &g.fonts.section };
        p.text(column.title, font, column.cell(at), rgba(MUTED, 1.0));
    }
    p.fill(rect(at.left, at.bottom - 1.0, at.right, at.bottom), rgba(BORDER, 1.0));
}

fn paint_pager(p: &Painter<'_>, g: &Gfx, pager: &Pager, hover: Option<Hit>) {
    for chip in &pager.chips {
        paint_chip(p, g, chip, hover, 6.0);
    }
    p.text(&pager.text, &g.fonts.body_center, pager.text_at, rgba(MUTED, 1.0));
}

fn paint_ranking(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, r: &RankingRects) {
    let (f, t, space) = (&g.fonts, s::tr(), v.space);
    let (title, about) = match space.ranking {
        Ranking::Korea => (t.players_korea_title, t.players_korea_about),
        Ranking::League => (t.players_bsl_title, t.players_bsl_about),
    };
    p.text(title, &f.title, r.title, rgba(TEXT, 1.0));
    let age = space.rankings.date.map(|date| crate::i18n::fill(t.players_updated, &[&s::age(date.elapsed().unwrap_or_default())]));
    let state = if space.loading { Some(t.players_loading.to_owned()) } else { age };
    let about = std::iter::once(about.to_owned()).chain(state).collect::<Vec<_>>().join(" · ");
    let left = r.title.left + g.measure(title, &f.title) + 12.0;
    p.text(&about, &f.body, rect(left, r.title.top + 3.0, r.title.right, r.title.bottom), rgba(MUTED, 1.0));
    paint_chip(p, g, &r.update, v.hover, 13.0);

    for (i, (row, entry)) in r.table.rows.iter().zip(&space.shown).enumerate() {
        if row.bottom < v.rects.area.top || row.top > v.rects.area.bottom {
            continue;
        }
        if space.selected.as_ref() == Some(&entry.who) {
            p.fill(*row, if v.focused { rgba(ACCENT, 0.20) } else { rgba(CARD_HOVER, 1.0) });
        } else if v.hover == Some(Hit::Row(i)) {
            p.fill(*row, rgba(CARD_HOVER, 1.0));
        }
        p.fill(rect(row.left, row.bottom - 1.0, row.right, row.bottom), rgba(ROW_LINE, 1.0));
        for column in &r.table.columns {
            // The empty column between the figures and the accounts.
            if !column.title.is_empty() {
                paint_rank_cell(p, g, entry, column.kind, column.cell(*row));
            }
        }
    }
    paint_titles(p, g, &r.table, v.rects.area);
    for (i, line) in r.nobody.iter().flatten().enumerate() {
        let top = r.nobody_at.top + 10.0 + i as f32 * LINE_H;
        p.text(line, &f.body, rect(r.nobody_at.left + 10.0, top, r.nobody_at.right, top + LINE_H), rgba(MUTED, 1.0));
    }
    if let Some(pager) = &r.pager {
        paint_pager(p, g, pager, v.hover);
    }
    if let Some(note) = r.note {
        p.text(t.players_past_note, &f.small, note, rgba(MUTED, 1.0));
    }
    if let Some(find) = &r.find {
        paint_chip(p, g, find, v.hover, 6.0);
    }
}

fn paint_rank_cell(p: &Painter<'_>, g: &Gfx, entry: &Entry, column: RankColumn, at: D2D_RECT_F) {
    let f = &g.fonts;
    // A figure, or a dash when it is not known.
    let figure = |value: Option<String>, font: &IDWriteTextFormat, color: u32| match value {
        Some(value) => p.text(&value, font, at, rgba(color, 1.0)),
        None => p.text("—", &f.body_right, at, rgba(FAINT, 1.0)),
    };
    let ink = if entry.is_past { FAINT } else { TEXT };
    let accounts = |accounts: &Accounts| match accounts {
        Accounts::None => {}
        Accounts::Unconfirmed => {
            paint_tag(p, g, s::tr().players_to_confirm, (at.left, f32::midpoint(at.top, at.bottom)));
        }
        Accounts::Known(text) => p.text(text, &f.body, at, rgba(MUTED, 1.0)),
    };
    match column {
        RankColumn::Place => figure(entry.place.map(|place| place.to_string()), &f.body_right, MUTED),
        RankColumn::Player => {
            paint_race(p, g, entry.race, at.left, at);
            p.text(&entry.name, &f.bold, rect(at.left + RACE_SIZE + 8.0, at.top, at.right, at.bottom), rgba(TEXT, 1.0));
        }
        RankColumn::RealName => {
            if let Some(country) = entry.country {
                p.flag(country, (at.left, f32::midpoint(at.top, at.bottom)), FLAG_W);
            }
            p.text(&entry.real_name, &f.body, rect(at.left + FLAG_ROOM, at.top, at.right, at.bottom), rgba(TEXT, 1.0));
        }
        RankColumn::Country => {
            if let Some(country) = entry.country {
                if p.flag(country, (at.left, f32::midpoint(at.top, at.bottom)), FLAG_W) {
                    p.text(&country.to_string(), &f.small, rect(at.left + FLAG_ROOM, at.top, at.right, at.bottom), rgba(MUTED, 1.0));
                } else {
                    paint_tag(p, g, &country.to_string(), (at.left, f32::midpoint(at.top, at.bottom)));
                }
            }
        }
        RankColumn::Rating => figure(entry.rating.map(|r| r.to_string()), &f.bold_right, ink),
        RankColumn::Games => figure(entry.record.map(|r| (r.wins + r.losses).to_string()), &f.body_right, ink),
        RankColumn::Wins => figure(entry.record.map(super::Record::share), &f.body_right, ink),
        RankColumn::Record => figure(entry.record.map(|r| r.to_string()), &f.body_right, ink),
        RankColumn::Change => {
            let (sign, color) = if entry.change.is_some_and(|c| c < 0.0) { ("▼", DANGER) } else { ("▲", SUCCESS) };
            figure(entry.change.map(|c| format!("{sign} {:.1}", c.abs())), &f.body_right, color);
        }
        RankColumn::Site => accounts(&entry.site),
        RankColumn::Game => accounts(&entry.game),
    }
}

// --- The card -------------------------------------------------------------------------

fn paint_card(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, r: &CardRects) {
    let Some(sheet) = v.space.sheet() else { return };
    paint_chip(p, g, &r.back, v.hover, 13.0);
    paint_chip(p, g, &r.update, v.hover, 13.0);
    paint_head(p, g, v, r.head);
    for b in &r.boxes {
        paint_box(p, g, b);
    }
    if let Some(notice) = &r.notice {
        p.fill_round(notice.at, 8.0, rgba(WARNING, 0.10));
        p.stroke_round(inset(notice.at), 8.0, rgba(WARNING, 0.6), 1.0);
        let first = f32::midpoint(notice.at.top, notice.at.bottom) - notice.lines.len() as f32 * LINE_H / 2.0;
        for (i, line) in notice.lines.iter().enumerate() {
            let top = first + i as f32 * LINE_H;
            p.text(line, &g.fonts.body, rect(notice.at.left + 16.0, top, notice.button.at.left, top + LINE_H), rgba(TEXT, 1.0));
        }
        paint_button(p, g, &notice.button.text, notice.button.at, true, v.hover == Some(notice.button.hit));
    }
    if let Some(games) = &r.games {
        paint_games(p, g, v, games, sheet.shown());
    }
    if let Some(Hit::Nick(i)) = v.hover
        && let (Some(at), Some(nick)) = (r.nick(i), sheet.nicks().get(i))
    {
        let gateways: Vec<String> = nick.gateways.iter().map(|g| gateway_name(*g)).collect();
        paint_tip(p, g, &gateways.join(", "), (f32::midpoint(at.left, at.right), at.bottom + 4.0));
    }
}

/// The name of a gateway, in the language of the program.
fn gateway_name(gateway: Gateway) -> String {
    match gateway.to_string().as_str() {
        "Korea" => s::tr().players_korea.to_owned(),
        "Europe" => s::tr().players_europe.to_owned(),
        other => other.to_owned(),
    }
}

fn paint_head(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, head: D2D_RECT_F) {
    let f = &g.fonts;
    let (name, line) = (v.space.name(), v.space.subtitle());
    let (x, y) = (head.left + HEAD_RADIUS, head.top + HEAD_RADIUS);
    let color = color_of(line.race);
    p.circle(x, y, HEAD_RADIUS, rgba(CARD_HOVER, 1.0));
    p.ring(x, y, HEAD_RADIUS - 0.5, rgba(color, 0.8), 1.0);
    let initial: String = name.chars().find(|c| c.is_alphanumeric()).into_iter().flat_map(char::to_uppercase).collect();
    centered(p, g, &initial, &f.heading, rect(head.left, head.top, x + HEAD_RADIUS, y + HEAD_RADIUS), rgba(color, 1.0));
    let left = x + HEAD_RADIUS + 16.0;
    p.text(&name, &f.heading, rect(left, head.top + 4.0, head.right, head.top + 38.0), rgba(TEXT, 1.0));

    let under = rect(left, head.top + 39.0, head.right, head.top + 61.0);
    let mut x = left;
    let write = |x: &mut f32, text: &str| {
        p.text(text, &f.body, rect(*x, under.top, under.right, under.bottom), rgba(MUTED, 1.0));
        *x += g.measure(text, &f.body);
    };
    if let Some(country) = line.country {
        let has_flag = p.flag(country, (x, f32::midpoint(under.top, under.bottom)), FLAG_W);
        if has_flag {
            x += FLAG_ROOM;
        }
        // Without its flag, or anything else that says the country, its code.
        if !has_flag || line.before.is_empty() {
            write(&mut x, &country.to_string());
            x += 10.0;
        }
    }
    if !line.before.is_empty() {
        write(&mut x, &line.before);
        x += 10.0;
    }
    if let Some(race) = line.race {
        paint_race(p, g, Some(race), x, under);
        x += RACE_SIZE + 6.0;
        write(&mut x, race_name(race));
        x += 10.0;
    }
    if !line.after.is_empty() {
        write(&mut x, &format!("· {}", line.after));
    }
}

fn paint_box(p: &Painter<'_>, g: &Gfx, b: &PlacedBox) {
    let f = &g.fonts;
    p.fill_round(b.at, 9.0, rgba(CARD, 1.0));
    p.stroke_round(inset(b.at), 9.0, rgba(BORDER, 1.0), 1.0);
    let (left, right) = (b.at.left + 14.0, b.at.right - 14.0);
    p.text(b.title, &f.bold, rect(left, b.at.top + 8.0, right, b.at.top + 30.0), rgba(TEXT, 1.0));
    for figure in &b.figures {
        let at = figure.at;
        p.text(&figure.figure.value, &f.figure, rect(at.left, at.top, at.right, at.top + 23.0), rgba(TEXT, 1.0));
        p.text(figure.figure.label, &f.small, rect(at.left, at.top + 22.0, at.right, at.bottom), rgba(MUTED, 1.0));
    }
    for nick in &b.nicks {
        p.stroke_round(inset(nick.at), 10.0, rgba(BORDER, 1.0), 1.0);
        p.text(&nick.name, &f.mono_center, nick.at, rgba(TEXT, 1.0));
    }
    for (i, line) in b.notes.iter().enumerate() {
        let top = b.notes_top + i as f32 * LINE_H;
        p.text(line, &f.small, rect(left, top, right, top + LINE_H), rgba(MUTED, 1.0));
    }
}

fn paint_button(p: &Painter<'_>, g: &Gfx, text: &str, b: D2D_RECT_F, is_main: bool, pointed: bool) {
    if is_main {
        p.fill_round(b, 6.0, rgba(BUTTON, 1.0));
        if pointed {
            p.fill_round(b, 6.0, rgba(WHITE, 0.12));
        }
    } else {
        p.fill_round(b, 6.0, rgba(if pointed { CARD_HOVER } else { PANEL }, 1.0));
        p.stroke_round(inset(b), 6.0, rgba(BORDER, 1.0), 1.0);
    }
    p.text(text, &g.fonts.small_center, b, rgba(if is_main { WHITE } else { TEXT }, 1.0));
}

fn paint_games(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, r: &GamesRects, games: &[Game]) {
    let f = &g.fonts;
    p.text(s::tr().players_recent, &f.figure, r.title, rgba(TEXT, 1.0));
    for chip in &r.chips {
        paint_chip(p, g, chip, v.hover, 12.0);
    }
    for (i, ((row, game), buttons)) in r.table.rows.iter().zip(games).zip(&r.buttons).enumerate() {
        if row.bottom < v.rects.area.top || row.top > v.rects.area.bottom {
            continue;
        }
        p.fill(rect(row.left, row.bottom - 1.0, row.right, row.bottom), rgba(ROW_LINE, 1.0));
        for column in &r.table.columns {
            let at = column.cell(*row);
            if column.kind == GameColumn::Replay {
                paint_replay(p, g, v, (i, buttons), game, at);
            } else {
                paint_game_cell(p, g, game, column.kind, at);
            }
        }
    }
    paint_titles(p, g, &r.table, v.rects.area);
    if !r.status.is_empty() {
        let at = r.status_at;
        p.text(r.status, &f.body, rect(at.left + 10.0, at.top, at.right, at.bottom), rgba(MUTED, 1.0));
    }
    if let Some(older) = &r.older {
        paint_chip(p, g, older, v.hover, 6.0);
    }
    if let Some(pager) = &r.pager {
        paint_pager(p, g, pager, v.hover);
    }
}

fn paint_game_cell(p: &Painter<'_>, g: &Gfx, game: &Game, column: GameColumn, at: D2D_RECT_F) {
    let (f, t) = (&g.fonts, s::tr());
    let write = |text: &str, font: &IDWriteTextFormat, color: u32| p.text(text, font, at, rgba(color, 1.0));
    match column {
        GameColumn::Date => match game.started.and_then(unix) {
            Some(date) => write(&s::table_date(date), &f.body, MUTED),
            None => write("—", &f.body, FAINT),
        },
        GameColumn::Server => write(server_name(game.server), &f.body, TEXT),
        GameColumn::Map => write(&game.map, &f.body, TEXT),
        GameColumn::Rival => {
            // In a game of teams, the race of everyone; when the sides are not known, only that of the player.
            let has_sides = !game.allies.is_empty();
            let races = |players: &[Rival]| players.iter().map(|r| r.race).collect::<Vec<_>>();
            let own: Vec<_> = std::iter::once(game.race).chain(races(&game.allies)).collect();
            let others = if has_sides { races(&game.rivals) } else { vec![game.rival_race()] };
            let mut x = at.left;
            for race in own {
                paint_race(p, g, race, x, at);
                x += RACE_SIZE + 2.0;
            }
            p.text(t.players_versus, &f.small_center, rect(x, at.top, x + 22.0, at.bottom), rgba(MUTED, 1.0));
            x += 24.0;
            for race in others {
                paint_race(p, g, race, x, at);
                x += RACE_SIZE + 2.0;
            }
            let names = |players: &[Rival]| players.iter().map(|r| r.name.as_str()).collect::<Vec<_>>().join(", ");
            let left = (x + 5.0).min(at.right);
            if has_sides {
                // The rivals over the allies.
                let middle = f32::midpoint(at.top, at.bottom);
                p.text(&names(&game.rivals), &f.small, rect(left, middle - TEAM_LINE_H, at.right, middle), rgba(TEXT, 1.0));
                let allies = crate::i18n::fill(t.players_with, &[&names(&game.allies)]);
                p.text(&allies, &f.small, rect(left, middle, at.right, middle + TEAM_LINE_H), rgba(MUTED, 1.0));
            } else {
                p.text(&names(&game.rivals), &f.body, rect(left, at.top, at.right, at.bottom), rgba(TEXT, 1.0));
            }
        }
        GameColumn::Length => match game.length.map(|l| l.as_secs()) {
            Some(seconds) => write(&format!("{}:{:02}", seconds / 60, seconds % 60), &f.body_right, TEXT),
            None => write("—", &f.body_right, FAINT),
        },
        GameColumn::Result => match game.outcome {
            Outcome::Win => write(t.players_win, &f.body, SUCCESS),
            Outcome::Loss => write(t.players_loss, &f.body, DANGER),
            Outcome::Unknown => write("—", &f.body, FAINT),
        },
        GameColumn::Replay => {}
    }
}

fn paint_replay(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, (index, b): (usize, &GameButtons), game: &Game, at: D2D_RECT_F) {
    let t = s::tr();
    match b.state {
        ReplayState::Gone => p.text(t.players_replay_gone, &g.fonts.small_right, at, rgba(FAINT, 1.0)),
        ReplayState::GameClosed => p.text(t.players_replay_closed, &g.fonts.small_right, at, rgba(MUTED, 1.0)),
        ReplayState::Kept if v.space.downloading.as_ref() == Some(&game.id) => {
            p.text(t.players_downloading, &g.fonts.small_right, at, rgba(MUTED, 1.0));
        }
        ReplayState::Kept => {
            paint_button(p, g, t.players_open, b.open, true, v.hover == Some(Hit::Open(index)));
            paint_button(p, g, t.players_keep, b.keep, false, v.hover == Some(Hit::Keep(index)));
        }
    }
}

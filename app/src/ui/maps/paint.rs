//! Draws the Maps space.

use maps::Terrain;
use replay::position::TILE_SIZE;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use super::place::{Block, Chip, Info, LINE_H, ListRects, MainRects, MapColumn, SheetRects, Step};
use super::{Entry, Hit, MapsSpace, Order, Rects, thumb};
use crate::platform::gfx::{Gfx, Painter, PictureKey, rect, rgba};
use crate::services::game_art::GameArt;
use crate::strings as s;
use crate::ui::map_view::{self, DistanceChoice, Projection};
use crate::ui::shell::paint_tip;
use crate::ui::table::{Side, Table};
use crate::ui::theme::{ACCENT, BG, BORDER, BUTTON, CARD, CARD_HOVER, CHOSEN, FAINT, MAP_VOID, MUTED, PANEL, ROW_LINE, TEXT, WHITE};
use crate::ui::view::centered;

/// Radius of a start location over a picture.
const START_RADIUS: f32 = 9.5;
/// Side of the picture of a map in the table and among those seen lately.
const SMALL: f32 = 32.0;

/// Everything needed to draw the space for one frame.
pub(crate) struct Shown<'a> {
    pub space: &'a MapsSpace,
    pub rects: &'a Rects,
    pub hover: Option<Hit>,
    pub mouse: (f32, f32),
    /// The space has the keyboard.
    pub focused: bool,
    pub distances: DistanceChoice,
    pub art: &'a GameArt,
}

fn inset(b: D2D_RECT_F) -> D2D_RECT_F {
    rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5)
}

/// A filter, or what the maps are sorted by.
fn paint_chip(p: &Painter<'_>, g: &Gfx, chip: &Chip, hover: Option<Hit>) {
    let pointed = hover == Some(chip.hit);
    let (ground, border) = if chip.is_on { (CHOSEN, ACCENT) } else { (if pointed { CARD_HOVER } else { CARD }, BORDER) };
    p.fill_round(chip.at, 12.0, rgba(ground, 1.0));
    p.stroke_round(inset(chip.at), 12.0, rgba(border, 1.0), 1.0);
    let ink = match () {
        () if chip.is_on => WHITE,
        () if pointed => TEXT,
        () => MUTED,
    };
    let Some(count) = &chip.count else {
        return p.text(&chip.text, &g.fonts.small_center, chip.at, rgba(ink, 1.0));
    };
    let inside = rect(chip.at.left + 10.0, chip.at.top, chip.at.right - 10.0, chip.at.bottom);
    p.text(&chip.text, &g.fonts.small, inside, rgba(ink, 1.0));
    p.text(count, &g.fonts.small_right, inside, rgba(ink, 0.65));
}

/// A button; the main one is filled.
fn paint_button(p: &Painter<'_>, g: &Gfx, chip: &Chip, hover: Option<Hit>, is_main: bool) {
    let pointed = !chip.is_off && hover == Some(chip.hit);
    let alpha = if chip.is_off { 0.4 } else { 1.0 };
    if is_main {
        p.fill_round(chip.at, 7.0, rgba(BUTTON, alpha));
        if pointed {
            p.fill_round(chip.at, 7.0, rgba(WHITE, 0.12));
        }
    } else {
        p.fill_round(chip.at, 7.0, rgba(if pointed { CARD_HOVER } else { CARD }, alpha));
        p.stroke_round(inset(chip.at), 7.0, rgba(BORDER, alpha), 1.0);
    }
    p.text(&chip.text, &g.fonts.body_center, chip.at, rgba(if is_main { WHITE } else { TEXT }, alpha));
}

/// The place of a map in a square: whole and in its middle.
fn fitted(entry: &Entry, square: D2D_RECT_F) -> D2D_RECT_F {
    let (width, height) = (f32::from(entry.map.width), f32::from(entry.map.height));
    let scale = (square.right - square.left) / width.max(height) / 2.0;
    let (x, y) = (f32::midpoint(square.left, square.right), f32::midpoint(square.top, square.bottom));
    rect(x - width * scale, y - height * scale, x + width * scale, y + height * scale)
}

/// A map from above: with the game's graphics when they are here, with the average colour of each tile until then.
fn paint_picture(p: &Painter<'_>, art: &GameArt, entry: &Entry, at: D2D_RECT_F) {
    let map = entry.map;
    let make = || Terrain::of_known(map);
    let tile = (at.right - at.left) / f32::from(map.width) * p.scale();
    if art.has_small() {
        let level = GameArt::small_level(tile);
        p.picture(PictureKey::Map { map: map.id, level }, at, 1.0, || art.small_picture(&make(), level));
    } else {
        p.terrain_of(map.id, at, make);
    }
}

/// Its small picture, for a row.
fn paint_small(p: &Painter<'_>, entry: &Entry, (left, middle): (f32, f32)) {
    let square = rect(left, middle - SMALL / 2.0, left + SMALL, middle + SMALL / 2.0);
    p.terrain_of(entry.map.id, fitted(entry, square), || Terrain::of_known(entry.map));
}

// --- The side bar ---------------------------------------------------------------------

/// Draws the filters and the maps seen lately.
pub(crate) fn paint_side(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>) {
    let Some(side) = &v.rects.side else { return };
    p.clip(side.at);
    for label in &side.labels {
        p.text(&label.text, &g.fonts.section, label.at, rgba(MUTED, 1.0));
    }
    for chip in &side.chips {
        paint_chip(p, g, chip, v.hover);
    }
    for (i, (at, &entry)) in side.seen.iter().zip(&v.space.seen).enumerate() {
        let entry = &v.space.entries[entry];
        if v.hover == Some(Hit::Seen(i)) {
            p.fill_round(*at, 5.0, rgba(CARD_HOVER, 1.0));
        }
        paint_small(p, entry, (at.left + 4.0, f32::midpoint(at.top, at.bottom)));
        p.text(&entry.name, &g.fonts.body, rect(at.left + SMALL + 13.0, at.top, at.right - 4.0, at.bottom), rgba(TEXT, 1.0));
    }
    p.unclip();
}

// --- The main part --------------------------------------------------------------------

/// Draws the maps found or the one open, in the place of the documents.
pub(crate) fn paint_main(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>) {
    p.clip(v.rects.area);
    p.fill(v.rects.area, rgba(BG, 1.0));
    match &v.rects.main {
        Some(MainRects::List(list)) => paint_list(p, g, v, list),
        Some(MainRects::Sheet(sheet)) => paint_sheet(p, g, v, sheet),
        None => {}
    }
    if let Some(b) = thumb(v.space, v.rects) {
        p.fill_round(b, 3.0, rgba(if v.hover == Some(Hit::Scrollbar) { MUTED } else { BORDER }, 1.0));
    }
    p.unclip();
}

fn paint_list(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, r: &ListRects) {
    let (f, t) = (&g.fonts, s::tr());
    p.text(t.panel_maps, &f.title, r.title, rgba(TEXT, 1.0));
    p.text(&r.count.text, &f.body, r.count.at, rgba(MUTED, 1.0));
    if let Some(sort) = &r.sort {
        p.text(&sort.text, &f.body, sort.at, rgba(MUTED, 1.0));
    }
    for chip in &r.chips {
        paint_chip(p, g, chip, v.hover);
    }
    paint_segment(p, g, &r.segment, v.hover);

    let window = v.rects.window;
    p.clip(window);
    if let Some(at) = r.nothing {
        p.text(t.maps_none, &f.body, at, rgba(MUTED, 1.0));
    }
    for heading in &r.headings {
        p.text(&heading.text, &f.section, heading.at, rgba(MUTED, 1.0));
    }
    let is_seen = |b: &D2D_RECT_F| b.bottom > window.top && b.top < window.bottom;
    for card in r.cards.iter().filter(|card| is_seen(&card.at)) {
        let entry = &v.space.entries[card.entry];
        let is_marked = v.focused && v.space.marked == Some(card.entry);
        let pointed = v.hover == Some(Hit::Map(card.entry));
        p.fill_round(card.at, 8.0, rgba(if pointed { CARD_HOVER } else { CARD }, 1.0));
        let picture = rect(card.picture.left + 1.0, card.picture.top + 1.0, card.picture.right - 1.0, card.picture.bottom);
        p.fill(picture, rgba(MAP_VOID, 1.0));
        let at = fitted(entry, picture);
        paint_picture(p, v.art, entry, at);
        paint_starts(p, g, entry, at);
        let (x, right, top) = (card.at.left + 10.0, card.at.right - 8.0, card.picture.bottom + 7.0);
        p.text(&entry.name, &f.bold, rect(x, top, right, top + 20.0), rgba(TEXT, 1.0));
        p.text(entry.author(), &f.small, rect(x, top + 20.0, right, top + 38.0), rgba(MUTED, 1.0));
        p.text(&entry.summary(), &f.small, rect(x, top + 38.0, right, top + 56.0), rgba(MUTED, 1.0));
        let (edge, width) = if is_marked { (ACCENT, 2.0) } else { (if pointed { ACCENT } else { BORDER }, 1.0) };
        p.stroke_round(inset(card.at), 8.0, rgba(edge, 1.0), width);
    }
    if let Some(table) = &r.table {
        paint_table(p, g, v, table, window);
    }
    p.unclip();
}

/// The start locations over a picture, with their hours.
fn paint_starts(p: &Painter<'_>, g: &Gfx, entry: &Entry, at: D2D_RECT_F) {
    let scale = (at.right - at.left) / (f32::from(entry.map.width) * TILE_SIZE as f32);
    let view = Projection { left: at.left, top: at.top, scale };
    for base in &entry.map.bases {
        let (x, y) = (view.x(base.main.x as f32), view.y(base.main.y as f32));
        paint_hour(p, g, base.clock, (x, y));
        p.ring(x, y, START_RADIUS, rgba(WHITE, 1.0), 1.0);
    }
}

fn paint_hour(p: &Painter<'_>, g: &Gfx, clock: u8, (x, y): (f32, f32)) {
    p.circle(x, y, START_RADIUS, rgba(MUTED, 1.0));
    let b = rect(x - START_RADIUS, y - START_RADIUS, x + START_RADIUS, y + START_RADIUS);
    centered(p, g, &clock.to_string(), &g.fonts.badge, b, rgba(BG, 1.0));
}

/// Buttons joined in one, of which one is on.
fn paint_segment(p: &Painter<'_>, g: &Gfx, chips: &[Chip], hover: Option<Hit>) {
    let [first, .., last] = chips else { return };
    let whole = rect(first.at.left, first.at.top, last.at.right, last.at.bottom);
    p.fill_round(whole, 7.0, rgba(CARD, 1.0));
    for chip in chips {
        if chip.is_on || hover == Some(chip.hit) {
            p.fill_round(chip.at, 7.0, rgba(if chip.is_on { CHOSEN } else { CARD_HOVER }, 1.0));
        }
        p.text(&chip.text, &g.fonts.body_center, chip.at, rgba(if chip.is_on { WHITE } else { TEXT }, 1.0));
    }
    p.stroke_round(inset(whole), 7.0, rgba(BORDER, 1.0), 1.0);
    for chip in chips.iter().filter(|chip| chip.is_on) {
        p.stroke_round(inset(chip.at), 7.0, rgba(ACCENT, 1.0), 1.0);
    }
}

fn paint_table(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, table: &Table<MapColumn>, window: D2D_RECT_F) {
    let f = &g.fonts;
    for (row, &index) in table.rows.iter().zip(&v.space.found) {
        if row.bottom < window.top || row.top > window.bottom {
            continue;
        }
        if v.focused && v.space.marked == Some(index) {
            p.fill(*row, rgba(ACCENT, 0.20));
        } else if v.hover == Some(Hit::Map(index)) {
            p.fill(*row, rgba(CARD_HOVER, 1.0));
        }
        p.fill(rect(row.left, row.bottom - 1.0, row.right, row.bottom), rgba(ROW_LINE, 1.0));
        for column in &table.columns {
            paint_cell(p, g, &v.space.entries[index], column.kind, column.cell(*row));
        }
    }
    let titles = table.titles(window);
    p.fill(titles, rgba(BG, 1.0));
    for column in &table.columns {
        let is_sorted = column.kind == MapColumn::By(v.space.order);
        let is_pointed = matches!(column.kind, MapColumn::By(order) if v.hover == Some(Hit::Sort(order)));
        let arrow = match () {
            () if !is_sorted => "",
            () if v.space.is_reversed => " ▼",
            () => " ▲",
        };
        let font = if column.side == Side::Right { &f.section_right } else { &f.section };
        let ink = if is_sorted || is_pointed { TEXT } else { MUTED };
        p.text(&format!("{}{arrow}", column.title), font, column.cell(titles), rgba(ink, 1.0));
    }
    p.fill(rect(titles.left, titles.bottom - 1.0, titles.right, titles.bottom), rgba(BORDER, 1.0));
}

fn paint_cell(p: &Painter<'_>, g: &Gfx, entry: &Entry, column: MapColumn, at: D2D_RECT_F) {
    let f = &g.fonts;
    // A figure, or a dash when there is none.
    let figure = |value: Option<String>| match value {
        Some(value) => p.text(&value, &f.body_right, at, rgba(TEXT, 1.0)),
        None => p.text("—", &f.body_right, at, rgba(FAINT, 1.0)),
    };
    match column {
        MapColumn::Picture => paint_small(p, entry, (at.left, f32::midpoint(at.top, at.bottom))),
        MapColumn::By(Order::Name | Order::Ladder) => p.text(&entry.name, &f.bold, at, rgba(TEXT, 1.0)),
        MapColumn::By(Order::Author) => p.text(&entry.card.author, &f.body, at, rgba(MUTED, 1.0)),
        MapColumn::By(Order::Players) => figure(Some(entry.map.bases.len().to_string())),
        MapColumn::By(Order::Size) => figure(Some(entry.size())),
        MapColumn::By(Order::Tileset) => p.text(entry.tileset, &f.body, at, rgba(TEXT, 1.0)),
        MapColumn::By(Order::Seasons) => figure(entry.seasons()),
        MapColumn::By(Order::Near) => figure(entry.near_tiles(1)),
    }
}

// --- An open map ----------------------------------------------------------------------

fn paint_sheet(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, r: &SheetRects) {
    let (f, space) = (&g.fonts, v.space);
    let (Some(entry), Some(inp)) = (space.opened(), space.input(v.distances)) else { return };
    p.text(&entry.name, &f.title, r.name, rgba(TEXT, 1.0));
    p.text(&entry.subtitle(), &f.small, r.subtitle, rgba(MUTED, 1.0));
    for chip in &r.chips {
        paint_button(p, g, chip, v.hover, chip.hit == Hit::Download);
    }
    if let Some(position) = &r.position {
        p.text(&position.text, &f.body_center, position.at, rgba(MUTED, 1.0));
    }

    let shown = map_view::Shown {
        scene: inp.scene,
        state: inp.state,
        rects: &r.map,
        layers: inp.layers,
        distances: inp.distances,
        visible: inp.visible,
        chosen: inp.chosen,
        hover: if let Some(Hit::OnMap(hit)) = v.hover { Some(hit) } else { None },
        mouse: v.mouse,
        art: v.art,
    };
    p.clip(r.under);
    map_view::paint_canvas(p, g, &shown);
    p.stroke_round(inset(r.map.canvas), 0.0, rgba(BORDER, 1.0), 1.0);
    p.fill_round(r.column, 8.0, rgba(PANEL, 1.0));
    paint_tabs(p, g, v, r);
    p.clip(v.rects.window);
    map_view::paint_form(p, g, &shown);
    if let Some(info) = &r.info {
        paint_info(p, g, v, info);
    }
    p.unclip();
    p.stroke_round(inset(r.column), 8.0, rgba(BORDER, 1.0), 1.0);
    p.unclip();
    map_view::paint_help(p, g, &shown);
    paint_button_help(p, g, v, r);
}

/// What the buttons without words, or that need more, do.
fn paint_button_help(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, r: &SheetRects) {
    let t = s::tr();
    let text = match v.hover {
        Some(Hit::Go(Step::Previous)) => t.maps_previous,
        Some(Hit::Go(Step::Next)) => t.maps_next,
        Some(Hit::OpenTab) => t.maps_open_tip,
        _ => return,
    };
    if let Some(chip) = r.chips.iter().find(|chip| Some(chip.hit) == v.hover) {
        paint_tip(p, g, text, (f32::midpoint(chip.at.left, chip.at.right), chip.at.bottom + 5.0));
    }
}

fn paint_tabs(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, r: &SheetRects) {
    let Some(first) = r.tabs.first() else { return };
    p.fill(rect(r.column.left, first.at.bottom - 1.0, r.column.right, first.at.bottom), rgba(BORDER, 1.0));
    for tab in &r.tabs {
        let ink = if tab.is_on || v.hover == Some(tab.hit) { TEXT } else { MUTED };
        p.text(&tab.text, &g.fonts.body_center, tab.at, rgba(ink, 1.0));
        if tab.is_on {
            p.fill(rect(tab.at.left, tab.at.bottom - 2.0, tab.at.right, tab.at.bottom), rgba(ACCENT, 1.0));
        }
    }
}

fn paint_info(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, info: &Info) {
    let f = &g.fonts;
    let lines = |lines: &[String], font, (left, top, right): (f32, f32, f32), ink: u32| {
        for (i, line) in lines.iter().enumerate() {
            let top = top + i as f32 * LINE_H;
            p.text(line, font, rect(left, top, right, top + LINE_H), rgba(ink, 1.0));
        }
    };
    let frame = |at: D2D_RECT_F| {
        p.fill_round(at, 7.0, rgba(CARD, 1.0));
        p.stroke_round(inset(at), 7.0, rgba(BORDER, 1.0), 1.0);
    };
    for (block, at) in &info.blocks {
        match block {
            Block::Heading(text) => p.text(&text.to_uppercase(), &f.section, *at, rgba(MUTED, 1.0)),
            Block::Framed(words) => {
                frame(*at);
                lines(words, &f.small, (at.left + 12.0, at.top + 9.0, at.right - 8.0), TEXT);
            }
            Block::Address(words) => {
                frame(*at);
                lines(words, &f.small, (at.left + 12.0, at.top + 9.0, at.right - 8.0), ACCENT);
            }
            Block::Words(words) => lines(words, &f.body, (at.left, at.top, at.right), TEXT),
            Block::Fact { label, lines: value } => {
                p.text(label, &f.body, rect(at.left, at.top, at.right, at.top + LINE_H), rgba(MUTED, 1.0));
                lines(value, &f.body, (at.left + info.label_w, at.top, at.right), TEXT);
            }
            Block::Place { clock, name, at: place } => {
                paint_hour(p, g, *clock, (at.left + START_RADIUS, f32::midpoint(at.top, at.bottom)));
                p.text(name, &f.body, rect(at.left + 28.0, at.top, at.right, at.bottom), rgba(TEXT, 1.0));
                p.text(&format!("[{}, {}]", place.x, place.y), &f.body_right, *at, rgba(MUTED, 1.0));
            }
        }
    }
    if let Some(copy) = &info.copy {
        paint_button(p, g, copy, v.hover, false);
    }
}

//! The side bar: the file tree, the lists of the panels and the details box.

use std::path::Path;

use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::DirectWrite::IDWriteTextFormat;

use crate::platform::gfx::{Gfx, Painter, rect, rgba};
use crate::services::library::RowKind;
use crate::settings::Panel;
use crate::strings as s;
use crate::ui::explorer::{self, Kind};
use crate::ui::theme::{ACCENT, BG, BORDER, CARD, CARD_HOVER, DANGER, FAINT, FOLDER, MUTED, PANEL, PURPLE, SUCCESS, TEXT, WARNING};
use crate::ui::view::centered;
use crate::ui::{maps, players};

use super::{
    DetailButton, Details, Hit, ICON_ADD_STUDY, ICON_BUILD_ORDER, ICON_CHANGE_FOLDER, ICON_CHEVRON_DOWN, ICON_CHEVRON_RIGHT, ICON_COLLAPSE,
    ICON_DOWNLOAD, ICON_EXPORT, ICON_FOLDER, ICON_FOLDER_OPEN, ICON_HIDE, ICON_LINK, ICON_NEW, ICON_NEW_STUDY, ICON_NEW_WINDOW, ICON_OPEN,
    ICON_REFRESH, ICON_REPLAY, ICON_SEARCH, ICON_STUDY, ICON_SUGGEST, Rects, SIDE_HEAD_H, SideButton, State, TREE_SCROLL_W, kind_icon,
    race_icon,
};

/// Thumb of the tree's scroll bar, if the tree needs scrolling.
pub(crate) fn tree_thumb(r: &Rects, rows: usize, scroll: f32) -> Option<D2D_RECT_F> {
    let view = r.tree.bottom - r.tree.top;
    let content = rows as f32 * explorer::ROW_H;
    if content <= view + 0.5 {
        return None;
    }
    let size = (view * view / content).max(24.0);
    let at = r.tree.top + (view - size) * scroll / (content - view);
    Some(rect(r.tree.right - TREE_SCROLL_W, at, r.tree.right - 2.0, at + size))
}

/// Side bar: header, tree (or study placeholder) and details.
pub(super) fn paint_sidebar(p: &Painter, g: &Gfx, st: &State, side: D2D_RECT_F) {
    let f = &g.fonts;
    let r = st.rects;
    let t = s::tr();
    p.fill(side, rgba(PANEL, 1.0));
    let title = match st.panel {
        Panel::Explorer => t.panel_explorer,
        Panel::Study => t.panel_study,
        Panel::Database => t.panel_database,
        Panel::Maps => t.panel_maps,
        Panel::Players => t.panel_players,
    };
    let buttons_left = r.side_buttons.iter().map(|(_, b)| b.left).fold(side.right, f32::min);
    p.text(
        &title.to_uppercase(),
        &f.section,
        rect(side.left + 14.0, side.top, buttons_left - 4.0, side.top + SIDE_HEAD_H),
        rgba(MUTED, 1.0),
    );
    for &(b, br) in &r.side_buttons {
        let on = st.hover == Some(Hit::SideButton(b));
        if on {
            p.fill_round(br, 5.0, rgba(CARD_HOVER, 1.0));
        }
        let icon = match b {
            SideButton::ChangeFolder => ICON_CHANGE_FOLDER,
            SideButton::Refresh => ICON_REFRESH,
            SideButton::CollapseAll => ICON_COLLAPSE,
            SideButton::Hide => ICON_HIDE,
            SideButton::StudyNew => ICON_NEW_STUDY,
            SideButton::StudyOpen => ICON_OPEN,
            SideButton::StudyAdd | SideButton::DbAddMine => ICON_NEW,
            SideButton::StudyExport => ICON_EXPORT,
            SideButton::DbDownload => ICON_DOWNLOAD,
            SideButton::DbAddToStudy => ICON_ADD_STUDY,
            SideButton::DbSuggest => ICON_SUGGEST,
        };
        p.text(icon, &f.icons, br, rgba(if on { TEXT } else { MUTED }, 1.0));
    }

    match st.panel {
        Panel::Explorer => paint_tree(p, g, st),
        Panel::Study if !st.study_open => {
            let tr = r.tree;
            p.text(ICON_STUDY, &f.icons_big, rect(tr.left, tr.top + 40.0, tr.right, tr.top + 80.0), rgba(FAINT, 1.0));
            p.text(t.study_none, &f.small_center, rect(tr.left + 12.0, tr.top + 84.0, tr.right - 12.0, tr.top + 104.0), rgba(MUTED, 1.0));
            paint_wrapped(p, g, t.study_hint, rect(tr.left + 16.0, tr.top + 108.0, tr.right - 16.0, tr.top + 190.0));
        }
        Panel::Study => paint_list(p, g, st),
        Panel::Database => {
            let head = side.top + SIDE_HEAD_H;
            p.text(st.db_summary, &f.small, rect(side.left + 14.0, head, side.right - 12.0, head + 22.0), rgba(FAINT, 1.0));
            paint_search(p, g, st, t.db_search_hint);
            paint_list(p, g, st);
        }
        Panel::Maps => {
            paint_search(p, g, st, t.maps_search_hint);
            maps::paint_side(p, g, st.maps);
        }
        Panel::Players => {
            paint_search(p, g, st, t.players_search_hint);
            players::paint_side(p, g, st.players);
        }
    }

    if let (Some(d), Some(details)) = (r.details, st.details) {
        paint_details(p, g, st, d, details);
    }
}

/// The search box over a list.
fn paint_search(p: &Painter, g: &Gfx, st: &State, hint: &str) {
    let (f, r) = (&g.fonts, st.rects);
    if let Some(sr) = r.search {
        let on = st.search_focused || st.hover == Some(Hit::Search);
        p.fill_round(sr, 5.0, rgba(BG, 1.0));
        p.stroke_round(
            rect(sr.left + 0.5, sr.top + 0.5, sr.right - 0.5, sr.bottom - 0.5),
            5.0,
            rgba(if st.search_focused { ACCENT } else { BORDER }, if on { 1.0 } else { 0.8 }),
            1.0,
        );
        p.text(ICON_SEARCH, &f.icons, rect(sr.left + 6.0, sr.top, sr.left + 26.0, sr.bottom), rgba(FAINT, 1.0));
        let inner = rect(sr.left + 30.0, sr.top, sr.right - 8.0, sr.bottom);
        if st.search.is_empty() && !st.search_focused {
            p.text(hint, &f.small, inner, rgba(FAINT, 1.0));
        } else {
            let caret = if st.search_focused { "|" } else { "" };
            p.text(&format!("{}{caret}", st.search), &f.body, inner, rgba(TEXT, 1.0));
        }
    }
}

/// Small centred text that wraps over several lines.
pub(crate) fn paint_wrapped(p: &Painter, g: &Gfx, text: &str, r: D2D_RECT_F) {
    paint_wrapped_in(p, g, text, r, &g.fonts.small_center, FAINT);
}

/// Like [`paint_wrapped`], with its own format and colour. A `\n` starts a
/// new line.
pub(crate) fn paint_wrapped_in(p: &Painter, g: &Gfx, text: &str, r: D2D_RECT_F, format: &IDWriteTextFormat, color: u32) {
    let lines = wrap(g, text, r.right - r.left, &g.fonts.small);
    for (i, l) in lines.iter().enumerate() {
        let y = r.top + i as f32 * 17.0;
        if y + 17.0 > r.bottom {
            break;
        }
        p.text(l, format, rect(r.left, y, r.right, y + 17.0), rgba(color, 1.0));
    }
}

/// Splits a text into lines that fit a width, between words. A `\n` starts a new line.
pub(crate) fn wrap(g: &Gfx, text: &str, width: f32, format: &IDWriteTextFormat) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for paragraph in text.split('\n') {
        let start = lines.len();
        for word in paragraph.split(' ') {
            let in_paragraph = lines.len() > start;
            match lines.last_mut() {
                Some(l) if in_paragraph && g.measure(&format!("{l} {word}"), format) <= width => {
                    l.push(' ');
                    l.push_str(word);
                }
                _ => lines.push(word.to_owned()),
            }
        }
    }
    lines
}

/// The folder tree.
pub(super) fn paint_tree(p: &Painter, g: &Gfx, st: &State) {
    let f = &g.fonts;
    let r = st.rects;
    let ex = st.explorer;
    let tr = r.tree;
    p.clip(tr);
    let first = (ex.scroll / explorer::ROW_H) as usize;
    let count = ((tr.bottom - tr.top) / explorer::ROW_H) as usize + 2;
    for (row, &n) in ex.rows.iter().enumerate().skip(first).take(count) {
        let node = ex.node(n);
        let y = tr.top + row as f32 * explorer::ROW_H - ex.scroll;
        let line = rect(tr.left, y, tr.right, y + explorer::ROW_H);
        if ex.selected == Some(n) {
            p.fill(line, if st.tree_focused { rgba(ACCENT, 0.24) } else { rgba(CARD_HOVER, 1.0) });
            if st.tree_focused {
                p.fill(rect(line.left, line.top, line.left + 2.0, line.bottom), rgba(ACCENT, 1.0));
            }
        } else if st.hover == Some(Hit::Row(row)) {
            p.fill(line, rgba(CARD, 1.0));
        }
        let x = tr.left + 8.0 + f32::from(node.depth) * explorer::INDENT;
        if node.kind == Kind::Folder {
            let chevron = if node.expanded { ICON_CHEVRON_DOWN } else { ICON_CHEVRON_RIGHT };
            p.text(chevron, &f.icons, rect(x, y, x + 14.0, y + explorer::ROW_H), rgba(MUTED, 1.0));
        }
        let (icon, color) = kind_icon(node.kind, node.expanded);
        p.text(icon, &f.icons, rect(x + 15.0, y, x + 33.0, y + explorer::ROW_H), rgba(color, 1.0));
        let font = if n == 0 { &f.bold } else { &f.body };
        p.text(&node.name, font, rect(x + 38.0, y, tr.right - 10.0, y + explorer::ROW_H), rgba(TEXT, 1.0));
    }
    let t = s::tr();
    let note = if !ex.exists() {
        Some(s::explorer_missing(&ex.root().display().to_string()))
    } else if ex.child_count(0) == 0 {
        Some(t.explorer_empty.to_owned())
    } else {
        None
    };
    if let Some(note) = note {
        // Below the rows: the library's root may follow the replays folder.
        let top = tr.top + ex.rows.len() as f32 * explorer::ROW_H - ex.scroll + 12.0;
        paint_wrapped(p, g, &note, rect(tr.left + 16.0, top, tr.right - 16.0, top + 108.0));
    }
    p.unclip();
    if let Some(th) = tree_thumb(r, ex.rows.len(), ex.scroll) {
        let strong = st.hover == Some(Hit::TreeScrollbar);
        p.fill_round(th, 3.0, rgba(if strong { MUTED } else { BORDER }, 1.0));
    }
}

/// Rows of the Study or Database panel.
pub(super) fn paint_list(p: &Painter, g: &Gfx, st: &State) {
    let f = &g.fonts;
    let r = st.rects;
    let tr = r.tree;
    p.clip(tr);
    let first = (st.list_scroll / explorer::ROW_H) as usize;
    let count = ((tr.bottom - tr.top) / explorer::ROW_H) as usize + 2;
    for (i, row) in st.list.iter().enumerate().skip(first).take(count) {
        let y = tr.top + i as f32 * explorer::ROW_H - st.list_scroll;
        let line = rect(tr.left, y, tr.right, y + explorer::ROW_H);
        if st.list_selected == Some(i) {
            p.fill(line, if st.tree_focused { rgba(ACCENT, 0.24) } else { rgba(CARD_HOVER, 1.0) });
            if st.tree_focused {
                p.fill(rect(line.left, line.top, line.left + 2.0, line.bottom), rgba(ACCENT, 1.0));
            }
        } else if st.hover == Some(Hit::Row(i)) && row.kind != RowKind::Note {
            p.fill(line, rgba(CARD, 1.0));
        }
        let x = tr.left + 8.0 + f32::from(row.depth) * explorer::INDENT;
        let open = match row.kind {
            RowKind::Folder { open } | RowKind::Group { open } => Some(open),
            _ => None,
        };
        if let Some(open) = open {
            let chevron = if open { ICON_CHEVRON_DOWN } else { ICON_CHEVRON_RIGHT };
            p.text(chevron, &f.icons, rect(x, y, x + 14.0, y + explorer::ROW_H), rgba(MUTED, 1.0));
        }
        let (icon, color, alpha) = match row.kind {
            RowKind::StudyRoot => (ICON_STUDY, PURPLE, 1.0),
            RowKind::Folder { open } => (if open { ICON_FOLDER_OPEN } else { ICON_FOLDER }, FOLDER, 1.0),
            RowKind::Group { .. } => ("", FOLDER, 1.0),
            RowKind::Entry { replay, own, found } => {
                let icon = if !own && found {
                    ICON_LINK
                } else if replay {
                    ICON_REPLAY
                } else {
                    ICON_BUILD_ORDER
                };
                (icon, if replay { ACCENT } else { SUCCESS }, if found { 1.0 } else { 0.45 })
            }
            RowKind::DbEntry { official } => (ICON_BUILD_ORDER, if official { SUCCESS } else { WARNING }, 1.0),
            RowKind::Note => ("", FAINT, 1.0),
        };
        if row.kind == RowKind::Note {
            paint_wrapped(p, g, &row.text, rect(tr.left + 16.0, y + 8.0, tr.right - 16.0, y + 80.0));
            continue;
        }
        let tx = if icon.is_empty() { x + 18.0 } else { x + 38.0 };
        if !icon.is_empty() {
            p.text(icon, &f.icons, rect(x + 15.0, y, x + 33.0, y + explorer::ROW_H), rgba(color, alpha));
        }
        let font = if matches!(row.kind, RowKind::StudyRoot | RowKind::Group { .. }) { &f.bold } else { &f.body };
        let sub_w = if row.sub.is_empty() { 0.0 } else { (g.measure(&row.sub, &f.small) + 12.0).min((tr.right - tx) * 0.5) };
        p.text(&row.text, font, rect(tx, y, tr.right - 10.0 - sub_w, y + explorer::ROW_H), rgba(TEXT, alpha));
        if sub_w > 0.0 {
            p.text(&row.sub, &f.small_right, rect(tr.right - 10.0 - sub_w, y, tr.right - 12.0, y + explorer::ROW_H), rgba(FAINT, 1.0));
        }
    }
    p.unclip();
    if let Some(th) = tree_thumb(r, st.list.len(), st.list_scroll) {
        let strong = st.hover == Some(Hit::TreeScrollbar);
        p.fill_round(th, 3.0, rgba(if strong { MUTED } else { BORDER }, 1.0));
    }
}

/// Details of the selected file, with the button that opens it.
pub(super) fn paint_details(p: &Painter, g: &Gfx, st: &State, d: D2D_RECT_F, details: &Details) {
    let f = &g.fonts;
    let t = s::tr();
    p.fill(rect(d.left, d.top, d.right, d.top + 1.0), rgba(BORDER, 1.0));
    let (x0, x1) = (d.left + 14.0, d.right - 12.0);
    let line = |i: f32| d.top + 10.0 + i * 20.0;
    let (name, kind) = match details {
        Details::File { name, kind, .. } => (name, *kind),
        Details::Error { name, .. } => (name, Kind::of_file(Path::new(name)).unwrap_or(Kind::Replay)),
        Details::Folder { name, .. } => (name, Kind::Folder),
        Details::Study { name, .. } => (name, Kind::Study),
        Details::Map { name, .. } => (name, Kind::Map),
        Details::Entry { name, .. } => (name, Kind::BuildOrder),
    };
    let (icon, color) = kind_icon(kind, false);
    p.text(icon, &f.icons, rect(x0 - 2.0, line(0.0), x0 + 16.0, line(1.0)), rgba(color, 1.0));
    p.text(name, &f.bold, rect(x0 + 22.0, line(0.0), x1, line(1.0)), rgba(TEXT, 1.0));
    let mut can_open = false;
    match details {
        Details::File { map, summary, date, players, .. } => {
            can_open = true;
            p.text(map, &f.small, rect(x0, line(1.0), x1, line(2.0)), rgba(MUTED, 1.0));
            p.text(summary, &f.small, rect(x0, line(2.0), x1, line(3.0)), rgba(MUTED, 1.0));
            p.text(date, &f.small_right, rect(x0, line(2.0), x1, line(3.0)), rgba(FAINT, 1.0));
            for (i, crate::ui::view::PlayerLabel { name: pname, race, color: pc }) in players.iter().take(2).enumerate() {
                let y = line(3.0 + i as f32);
                p.circle(x0 + 4.0, y + 10.0, 4.0, rgba(*pc, 1.0));
                p.text(pname, &f.body, rect(x0 + 14.0, y, x1 - 64.0, y + 20.0), rgba(TEXT, 1.0));
                race_icon(p, g, *race, *pc, (x1 - 10.0, y + 10.0), 22.0, 1.0);
            }
            if players.len() > 2 {
                let more = s::more_players(players.len() - 2);
                p.text(&more, &f.small, rect(x0, line(5.0) - 2.0, x1, line(6.0) - 2.0), rgba(FAINT, 1.0));
            }
        }
        Details::Folder { count, .. } => {
            p.text(&s::folder_count(*count), &f.small, rect(x0, line(1.0), x1, line(2.0)), rgba(MUTED, 1.0));
        }
        Details::Study { lines, .. } | Details::Entry { lines, .. } | Details::Map { lines, .. } => {
            can_open = true;
            for (i, l) in lines.iter().take(5).enumerate() {
                p.text(
                    l,
                    &f.small,
                    rect(x0, line(1.0 + i as f32), x1, line(2.0 + i as f32)),
                    rgba(if i == 0 { MUTED } else { FAINT }, 1.0),
                );
            }
        }
        Details::Error { message, .. } => {
            p.text(message, &f.small, rect(x0, line(1.0), x1, line(2.0)), rgba(DANGER, 1.0));
        }
    }
    if !can_open {
        return;
    }
    for &(b, br) in &st.rects.detail_buttons {
        let on = st.hover == Some(Hit::Details(b));
        match b {
            DetailButton::Open => {
                p.fill_round(br, 6.0, rgba(ACCENT, if on { 1.0 } else { 0.85 }));
                centered(p, g, t.open_button, &f.bold, br, rgba(BG, 1.0));
            }
            DetailButton::NewWindow => {
                p.fill_round(br, 6.0, rgba(if on { CARD_HOVER } else { CARD }, 1.0));
                p.stroke_round(rect(br.left + 0.5, br.top + 0.5, br.right - 0.5, br.bottom - 0.5), 6.0, rgba(BORDER, 1.0), 1.0);
                p.text(ICON_NEW_WINDOW, &f.icons, br, rgba(if on { TEXT } else { MUTED }, 1.0));
            }
        }
    }
}

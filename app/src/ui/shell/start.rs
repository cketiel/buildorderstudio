//! The start page shown when no document is open.

use std::path::Path;

use crate::platform::gfx::{Gfx, Painter, rect, rgba};
use crate::strings as s;
use crate::ui::explorer::Kind;
use crate::ui::theme::{ACCENT, BG, BORDER, CARD, CARD_HOVER, DANGER, FAINT, FOLDER, MUTED, PURPLE, SUCCESS, TEXT};

use super::{Hit, ICON_BUILD_ORDER, ICON_FOLDER, ICON_NEW, ICON_REPLAY, ICON_STUDY, Input, Rects, State, kind_icon};

/// Actions of the start page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum StartItem {
    OpenReplay,
    Browse,
    NewBuildOrder,
    OpenStudy,
    NewStudy,
}

impl StartItem {
    const ALL: [StartItem; 5] =
        [StartItem::OpenReplay, StartItem::Browse, StartItem::NewBuildOrder, StartItem::OpenStudy, StartItem::NewStudy];

    pub(super) fn card(self, replays: &Path) -> StartCard {
        let t = s::tr();
        let (title, hint, icon) = match self {
            StartItem::OpenReplay => (t.start_open, t.start_open_hint.into(), ICON_REPLAY),
            StartItem::Browse => (t.start_browse, replays.display().to_string(), ICON_FOLDER),
            StartItem::NewBuildOrder => (t.start_new_bo, t.start_new_bo_hint.into(), ICON_BUILD_ORDER),
            StartItem::OpenStudy => (t.start_open_study, t.start_open_study_hint.into(), ICON_STUDY),
            StartItem::NewStudy => (t.start_new_study, t.start_new_study_hint.into(), ICON_NEW),
        };
        StartCard { title, hint, icon }
    }
}

/// What a start card says.
pub(super) struct StartCard {
    title: &'static str,
    hint: String,
    icon: &'static str,
}

/// Positions of the start page: recent files on the left, actions on the right.
pub(super) fn start_page(inp: &Input, r: &mut Rects) {
    let d = r.doc;
    let w = (d.right - d.left - 64.0).clamp(300.0, 900.0);
    let left = d.left + ((d.right - d.left - w) / 2.0).max(24.0);
    let top = d.top + 120.0;
    let col = (w - 40.0) / 2.0;
    for i in 0..inp.recent {
        let y = top + 36.0 + i as f32 * 48.0;
        if y + 44.0 > d.bottom - 40.0 {
            break;
        }
        r.recent.push((i, rect(left, y, left + col, y + 44.0)));
    }
    let x = left + col + 40.0;
    for (i, item) in StartItem::ALL.into_iter().enumerate() {
        let y = top + 36.0 + i as f32 * 64.0;
        r.start.push((item, rect(x, y, x + col, y + 56.0)));
    }
}

/// Start page: what to do when nothing is open.
pub(super) fn paint_start(p: &Painter, g: &Gfx, st: &State) {
    let f = &g.fonts;
    let t = s::tr();
    let r = st.rects;
    let d = r.doc;
    p.fill(d, rgba(BG, 1.0));
    let Some(&(_, first)) = r.start.first() else { return };
    let col_w = first.right - first.left;
    let right_x = first.left;
    let left_x = right_x - 40.0 - col_w;
    let top = first.top - 36.0;
    p.text(s::APP_NAME, &f.title, rect(left_x, top - 92.0, d.right - 20.0, top - 62.0), rgba(TEXT, 1.0));
    p.text(t.start_subtitle, &f.body, rect(left_x, top - 62.0, d.right - 20.0, top - 40.0), rgba(MUTED, 1.0));
    if let Some(e) = st.error {
        p.text(e, &f.small, rect(left_x, top - 34.0, d.right - 20.0, top - 14.0), rgba(DANGER, 1.0));
    }

    // Recent files.
    p.text(t.start_recent, &f.section, rect(left_x, top, left_x + col_w, top + 24.0), rgba(MUTED, 1.0));
    if st.recent.is_empty() {
        p.text(t.start_recent_empty, &f.small, rect(left_x, top + 36.0, left_x + col_w, top + 56.0), rgba(FAINT, 1.0));
    }
    for &(i, b) in &r.recent {
        let Some(path) = st.recent.get(i) else { continue };
        if st.hover == Some(Hit::Recent(i)) {
            p.fill_round(b, 6.0, rgba(CARD_HOVER, 1.0));
        }
        let kind = Kind::of_file(path).unwrap_or(Kind::Replay);
        let (icon, color) = kind_icon(kind, false);
        p.text(icon, &f.icons_big, rect(b.left + 4.0, b.top, b.left + 36.0, b.bottom), rgba(color, 1.0));
        let name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let folder = path.parent().map_or(String::new(), |d| d.display().to_string());
        p.text(&name, &f.bold, rect(b.left + 42.0, b.top + 4.0, b.right - 8.0, b.top + 24.0), rgba(TEXT, 1.0));
        p.text(&folder, &f.small, rect(b.left + 42.0, b.top + 23.0, b.right - 8.0, b.top + 40.0), rgba(FAINT, 1.0));
    }

    // Actions.
    p.text(t.start_begin, &f.section, rect(right_x, top, right_x + col_w, top + 24.0), rgba(MUTED, 1.0));
    for &(item, b) in &r.start {
        let on = st.hover == Some(Hit::Start(item));
        p.fill_round(b, 8.0, rgba(if on { CARD_HOVER } else { CARD }, 1.0));
        p.stroke_round(
            rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5),
            8.0,
            rgba(if on { ACCENT } else { BORDER }, if on { 0.6 } else { 1.0 }),
            1.0,
        );
        let StartCard { title, hint, icon } = item.card(st.replays_dir);
        let alpha = 1.0;
        let icon_color = match item {
            StartItem::OpenReplay => ACCENT,
            StartItem::Browse => FOLDER,
            StartItem::NewBuildOrder => SUCCESS,
            _ => PURPLE,
        };
        p.text(icon, &f.icons_big, rect(b.left + 8.0, b.top, b.left + 48.0, b.bottom), rgba(icon_color, alpha));
        p.text(title, &f.bold, rect(b.left + 54.0, b.top + 8.0, b.right - 12.0, b.top + 28.0), rgba(TEXT, alpha));
        p.text(&hint, &f.small, rect(b.left + 54.0, b.top + 28.0, b.right - 12.0, b.top + 46.0), rgba(MUTED, alpha));
    }
    let bottom = r.start.last().map_or(top, |(_, b)| b.bottom).max(r.recent.last().map_or(top, |(_, b)| b.bottom));
    p.text(t.start_drop, &f.small, rect(left_x, bottom + 28.0, d.right - 20.0, bottom + 48.0), rgba(FAINT, 1.0));
}

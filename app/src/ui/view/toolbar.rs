//! The toolbar: its buttons, their labels and how they group when room is short.

use replay::build_order::{BuildOrder, MS_PER_FRAME};

use crate::platform::gfx::{Gfx, rect};
use crate::strings as s;
use crate::ui::layout::{self, Options, Orientation, ViewMode};
use crate::ui::menu::Menu;

use super::{Action, Button, FileInfo, Filter, PLAYERS_Y, TITLE_Y, TOOLBAR_H, TOOLBAR_Y, race_name};

/// Button text.
pub(super) fn label(a: Action, o: &Options, doc: Option<&BuildOrder>) -> String {
    let t = s::tr();
    match a {
        Action::View(ViewMode::Common) => t.view_common.into(),
        Action::View(ViewMode::Separate) => t.view_separate.into(),
        Action::Orientation(Orientation::Vertical) => "↕".into(),
        Action::Orientation(Orientation::Horizontal) => "↔".into(),
        Action::Toggle(Filter::Workers) => t.filter_workers.into(),
        Action::Toggle(Filter::Units) => t.filter_units.into(),
        Action::Toggle(Filter::Buildings) => t.filter_buildings.into(),
        Action::Toggle(Filter::Research) => t.filter_research.into(),
        Action::Toggle(Filter::Cancelled) => t.filter_cancelled.into(),
        Action::Toggle(Filter::Failed) => t.filter_failed.into(),
        Action::Durations => t.view_durations.into(),
        Action::TimeLimit => match (o.step_limit, doc) {
            // Following a step limit, the time it reaches.
            (n, Some(d)) if n > 0 => s::time_limit(o.reach(d).map_or(0, |f| (f * MS_PER_FRAME).div_ceil(1000))),
            _ => s::time_limit(o.time_limit),
        },
        Action::ZoomOut => "−".into(),
        Action::ZoomIn => "+".into(),
        Action::ZoomReset => s::zoom(o.zoom),
        Action::Player(i) => doc.and_then(|d| d.players.get(i)).map_or(String::new(), |p| p.player.name.clone()),
        Action::Save => t.btn_save.into(),
        Action::SaveAs => t.btn_save_as.into(),
        Action::Print => t.btn_print.into(),
        Action::AddOpponent => t.btn_add_opponent.into(),
        Action::CloseVariation => format!("\u{2039} {}", t.var_main),
        // Drop-down buttons that group controls when the toolbar is short of room.
        Action::Menu(Menu::Filters) => {
            let on = [o.workers, o.units, o.buildings, o.research, o.cancelled, o.failed].iter().filter(|&&b| b).count();
            format!("{}  {on}/6  ▾", t.filters)
        }
        Action::Menu(_) => {
            let view = if o.mode == ViewMode::Common { t.view_common } else { t.view_separate };
            let arrow = if o.orientation == Orientation::Vertical { "↕" } else { "↔" };
            format!("{view} {arrow}  ▾")
        }
    }
}

/// Tells whether a button shows as active.
///
/// `shown` is the view actually displayed: with more than two visible players
/// the common view is not possible and the separate one is shown instead.
pub(super) fn active(a: Action, o: &Options, shown: ViewMode) -> bool {
    match a {
        Action::View(m) => shown == m,
        Action::Orientation(or) => o.orientation == or,
        Action::Toggle(Filter::Workers) => o.workers,
        Action::Toggle(Filter::Units) => o.units,
        Action::Toggle(Filter::Buildings) => o.buildings,
        Action::Toggle(Filter::Research) => o.research,
        Action::Toggle(Filter::Cancelled) => o.cancelled,
        Action::Toggle(Filter::Failed) => o.failed,
        Action::Durations => o.durations,
        Action::TimeLimit => o.time_limit != 0 || o.step_limit != 0,
        Action::Player(i) => o.visible.get(i).copied().unwrap_or(true),
        _ => false,
    }
}

/// Width taken by the shape drawn before a button's text.
pub(super) fn glyph_room(a: Action) -> f32 {
    match a {
        Action::Toggle(f) if f != Filter::Cancelled && f != Filter::Failed => 16.0,
        Action::Durations => 18.0,
        _ => 0.0,
    }
}

/// A toolbar button in a [`Plan`].
pub(super) struct Slot {
    action: Action,
    width: f32,
    /// Room after it.
    gap: f32,
    /// Shows only its shape.
    compact: bool,
}

/// Toolbar buttons for one grouping step, and the widths of the zoom buttons.
pub(super) struct Plan {
    slots: Vec<Slot>,
    zoom: [f32; 3],
}

/// Positions the header buttons for the viewer width.
///
/// Every control is always there. When the toolbar is short of room it
/// groups them, in steps: first the filters go into a drop-down button, then
/// the durations button keeps only its shape, then the view and orientation
/// go into another drop-down and the zoom narrows.
///
/// It runs when the size, the language or the replay changes, not on every
/// frame.
pub(crate) fn toolbar(g: &Gfx, doc: Option<&BuildOrder>, o: &Options, width: f32, info: FileInfo) -> Vec<Button> {
    let mut out = Vec::new();
    let Some(doc) = doc else { return out };
    let f = &g.fonts;
    let chip = |a: Action| g.measure(&label(a, o, Some(doc)), &f.body) + 24.0 + glyph_room(a);
    // Fixed width (the widest of its labels in the active language), so the
    // button does not jump when the limit changes.
    let limit_w = [0, 5999].iter().map(|&t| g.measure(&s::time_limit(t), &f.body)).fold(0.0, f32::max) + 24.0;
    let filters = [Filter::Workers, Filter::Units, Filter::Buildings, Filter::Research, Filter::Cancelled, Filter::Failed];

    let plan = |level: u8| -> Plan {
        let mut v = Vec::new();
        if level < 3 {
            v.push(Slot { action: Action::View(ViewMode::Common), width: chip(Action::View(ViewMode::Common)), gap: 0.0, compact: false });
            v.push(Slot {
                action: Action::View(ViewMode::Separate),
                width: chip(Action::View(ViewMode::Separate)),
                gap: 8.0,
                compact: false,
            });
            v.push(Slot { action: Action::Orientation(Orientation::Vertical), width: 30.0, gap: 0.0, compact: false });
            v.push(Slot { action: Action::Orientation(Orientation::Horizontal), width: 30.0, gap: 16.0, compact: false });
        } else {
            v.push(Slot { action: Action::Menu(Menu::Layout), width: chip(Action::Menu(Menu::Layout)), gap: 8.0, compact: false });
        }
        if level < 1 {
            for (i, flt) in filters.into_iter().enumerate() {
                v.push(Slot {
                    action: Action::Toggle(flt),
                    width: chip(Action::Toggle(flt)),
                    gap: if i == 5 { 16.0 } else { 6.0 },
                    compact: false,
                });
            }
        } else {
            v.push(Slot { action: Action::Menu(Menu::Filters), width: chip(Action::Menu(Menu::Filters)), gap: 8.0, compact: false });
        }
        if level < 2 {
            v.push(Slot { action: Action::Durations, width: chip(Action::Durations), gap: 6.0, compact: false });
        } else {
            v.push(Slot { action: Action::Durations, width: 34.0, gap: 6.0, compact: true });
        }
        v.push(Slot { action: Action::TimeLimit, width: limit_w, gap: 0.0, compact: false });
        let zoom = if level < 3 { [28.0, 64.0, 28.0] } else { [24.0, 54.0, 24.0] };
        Plan { slots: v, zoom }
    };
    let avail = width - 2.0 * layout::PAD;
    let total = |p: &Plan| p.slots.iter().map(|s| s.width + s.gap).sum::<f32>() + 16.0 + p.zoom.iter().sum::<f32>();
    let chosen = (0..=3).map(plan).find(|p| total(p) <= avail).unwrap_or_else(|| plan(3));

    let (y0, y1) = (TOOLBAR_Y, TOOLBAR_Y + TOOLBAR_H);
    let mut x = layout::PAD;
    for Slot { action, width: w, gap, compact } in chosen.slots {
        out.push(Button { r: rect(x, y0, x + w, y1), action, compact });
        x += w + gap;
    }
    // Zoom, on the right (or right after the rest if the viewer is very narrow).
    let [zw, pw, _] = chosen.zoom;
    let mut zx = (width - layout::PAD - zw * 2.0 - pw).max(x + 16.0);
    for (a, w) in [(Action::ZoomOut, zw), (Action::ZoomReset, pw), (Action::ZoomIn, zw)] {
        out.push(Button { r: rect(zx, y0, zx + w, y1), action: a, compact: false });
        zx += w;
    }

    // The file's actions, on the title row, right-aligned: Save first.
    let t = s::tr();
    let mut ax = width - layout::PAD;
    let actions: Vec<(Action, String)> = if info.is_bo {
        vec![(Action::SaveAs, t.btn_save_as.into()), (Action::Print, t.btn_print.into()), (Action::Save, t.btn_save.into())]
    } else {
        vec![(Action::SaveAs, t.btn_save_bo.into()), (Action::Print, t.btn_print.into())]
    };
    for (a, text) in actions {
        let w = g.measure(&text, &f.bold) + 34.0 + if matches!(a, Action::Save | Action::Print) { 18.0 } else { 0.0 };
        ax -= w;
        out.push(Button { r: rect(ax, TITLE_Y + 2.0, ax + w, TITLE_Y + 32.0), action: a, compact: false });
        ax -= 8.0;
    }

    // Players, on the second row, right-aligned; a one-player build order
    // offers to add the opponent after them.
    let mut px = width - layout::PAD;
    if info.variation {
        let w = g.measure(&label(Action::CloseVariation, o, Some(doc)), &f.body) + 26.0;
        px -= w;
        out.push(Button { r: rect(px, PLAYERS_Y, px + w, PLAYERS_Y + 26.0), action: Action::CloseVariation, compact: false });
        px -= 8.0;
    } else if info.is_bo && info.sides < 2 {
        let w = g.measure(t.btn_add_opponent, &f.body) + 26.0;
        px -= w;
        out.push(Button { r: rect(px, PLAYERS_Y, px + w, PLAYERS_Y + 26.0), action: Action::AddOpponent, compact: false });
        px -= 8.0;
    }
    for i in (0..doc.players.len().min(8)).rev() {
        let a = Action::Player(i);
        let name = label(a, o, Some(doc));
        let race = race_name(doc.players[i].player.race);
        let w = (g.measure(&name, &f.bold) + g.measure(&format!("{race} (000)"), &f.small) + 44.0).min(240.0);
        px -= w;
        out.push(Button { r: rect(px, PLAYERS_Y, px + w, PLAYERS_Y + 26.0), action: a, compact: false });
        px -= 8.0;
    }
    out
}

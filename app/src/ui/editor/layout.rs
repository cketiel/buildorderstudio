//! Where everything of the panel goes, for the document being edited.

use replay::build_order::Item;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use crate::platform::gfx::rect;
use crate::strings as s;
use crate::ui::theme::{ACCENT, MUTED, SUCCESS, WARNING};
use buildorder::bo::{self, BoFile};

use super::keys::DB_KEYS;
use super::{
    CARD_H, CARD_ICON, CARD_LABEL_W, CELL, CELL_RESEARCH, Credit, Editor, FACT_H, Field, Group, HelpLine, HelpRow, Hit, InfoRow, LABEL_W,
    MapLine, MapLineKind, Minimap, Note, PAD, PaletteContext, ROW_H, Rects, SCROLL_W, STATUS_H, STEP_H, SUGGEST_H, StepCard, Tab, WARN_H,
    facts, item_kind,
};

/// Height of a line of the help preview.
pub(crate) fn help_line_h(kind: HelpLine) -> f32 {
    match kind {
        HelpLine::Heading => 26.0,
        HelpLine::Text => 18.0,
        HelpLine::Gap => 8.0,
    }
}

/// Markdown as the preview shows it: headings, paragraphs and list items,
/// with the emphasis marks taken out. Wrapping is left to the caller.
pub(crate) fn help_blocks(md: &str) -> Vec<(String, HelpLine)> {
    let clean = |s: &str| s.replace("**", "").replace('`', "").replace("\\[", "[");
    let mut out = Vec::new();
    for line in md.lines() {
        let l = line.trim();
        if l.is_empty() {
            if out.last().is_some_and(|(_, k)| *k != HelpLine::Gap) {
                out.push((String::new(), HelpLine::Gap));
            }
        } else if l.starts_with('#') {
            out.push((clean(l.trim_start_matches('#').trim()), HelpLine::Heading));
        } else if let Some(item) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
            out.push((format!("• {}", clean(item)), HelpLine::Text));
        } else {
            out.push((clean(l), HelpLine::Text));
        }
    }
    out
}

/// Height a banner text needs in the panel's width (about 40 characters a
/// line, plus the padding).
pub(super) fn banner_h(text: &str) -> f32 {
    let lines: usize = text.split('\n').map(|l| l.chars().count().div_ceil(40).max(1)).sum();
    lines as f32 * 17.0 + 14.0
}

/// Lays out the panel of a replay tab: why it is not edited, the button that
/// saves a player's build order as `.bo`, and the map section.
pub(crate) fn layout_replay(panel: D2D_RECT_F, scroll: f32, map: Vec<MapLine>, mut minimap: Option<Minimap>) -> Rects {
    let t = s::tr();
    let mut r = Rects { panel, ..Default::default() };
    let (x0, x1) = (panel.left + PAD, panel.right - PAD);
    let mut y = panel.top + 12.0 - scroll;
    r.headings.push((t.editor_replay.to_owned(), y));
    y += 26.0;
    let h = banner_h(t.editor_replay_text) + 20.0;
    r.banner = Some(Note { text: t.editor_replay_text.to_owned(), color: ACCENT, rect: rect(x0, y, x1, y + h) });
    y += h + 18.0;
    for line in map {
        if line.kind == MapLineKind::Heading {
            r.headings.push((line.text, y));
            y += 26.0;
            if let Some(minimap) = minimap.take() {
                let (width, height) = minimap.size(x1 - x0);
                let left = x0 + (x1 - x0 - width) / 2.0;
                let caption = minimap.caption;
                r.minimap = Some((minimap, rect(left, y, left + width, y + height)));
                r.hits.push((Hit::Minimap, rect(left, y, left + width, y + height)));
                y += height + 8.0;
                y = open_map_button(&mut r, y, x0, x1);
                if let Some(text) = caption {
                    y = map_line(&mut r, MapLine::text(text), y, x0, x1) + 6.0;
                }
            }
            continue;
        }
        y = map_line(&mut r, line, y, x0, x1);
    }
    finish_scroll(&mut r, y + 10.0, scroll);
    r
}

/// Places the button that opens the big map; returns where the next thing goes.
pub(super) fn open_map_button(r: &mut Rects, y: f32, x0: f32, x1: f32) -> f32 {
    r.hits.push((Hit::OpenMap, rect(x0, y, x1, y + 28.0)));
    y + 38.0
}

/// Places a line of the map section at `y`, wrapped; returns where the next one goes.
pub(super) fn map_line(r: &mut Rects, line: MapLine, y: f32, x0: f32, x1: f32) -> f32 {
    // About 5.8 pixels a character in the small font.
    let per_line = ((x1 - x0) / 5.8).max(10.0) as usize;
    let top = y + if line.kind == MapLineKind::Subheading { 8.0 } else { 0.0 };
    let bottom = top + line.text.chars().count().div_ceil(per_line).max(1) as f32 * 16.0 + 4.0;
    r.map.push((line, rect(x0, top, x1, bottom)));
    bottom
}

/// The players: one row each (colour swatch, name, race), and the button to
/// add an opponent when there is only one.
pub(super) fn layout_players(r: &mut Rects, ctx: &PaletteContext, mut y: f32) -> f32 {
    let t = s::tr();
    let (x0, x1) = (r.panel.left + PAD, r.panel.right - PAD);
    r.headings.push((t.editor_players.to_owned(), y));
    y += 26.0;
    for i in 0..ctx.players.len() {
        // The swatch first: a hit of its own over the row.
        r.hits.push((Hit::PlayerColor(i), rect(x0 + 6.0, y + 4.0, x0 + 30.0, y + 32.0)));
        r.hits.push((Hit::Side(i), rect(x0, y, x1, y + 36.0)));
        y += 42.0;
    }
    if ctx.players.len() < 2 {
        r.hits.push((Hit::AddOpponent, rect(x0, y, x1, y + 30.0)));
        y += 38.0;
    } else {
        r.hints.push((t.editor_players_hint, rect(x0, y - 4.0, x1, y + 16.0)));
        y += 20.0;
    }
    // Whether the build order follows the game's rules: told, never enforced.
    if let Some(breaks) = &ctx.rules {
        let (text, color) = if breaks.is_empty() {
            (format!("\u{2713}  {}", t.rules_ok), SUCCESS)
        } else {
            let list: Vec<String> = breaks.iter().take(6).cloned().collect();
            let more = if breaks.len() > 6 { ", …" } else { "" };
            (format!("\u{26A0}  {}", crate::i18n::fill(t.rules_bad, &[&breaks.len(), &format!("{}{more}", list.join(", "))])), WARNING)
        };
        let lines = (text.chars().count() as f32 * 6.4 / (x1 - x0 - 20.0)).ceil().max(1.0);
        let h = lines * 16.0 + 10.0;
        r.rules = Some(Note { text, color, rect: rect(x0, y + 4.0, x1, y + 4.0 + h) });
        y += h + 10.0;
    }
    y
}

/// Lays out the panel for a line shown for reference (from the database by
/// its id): the players, and why it is not edited here.
pub(crate) fn layout_locked(panel: D2D_RECT_F, id: &str, ctx: &PaletteContext) -> Rects {
    let t = s::tr();
    let mut r = Rects { panel, ctx: ctx.clone(), ..Default::default() };
    let (x0, x1) = (panel.left + PAD, panel.right - PAD);
    let mut y = layout_players(&mut r, ctx, panel.top + 12.0) + 10.0;
    r.headings.push((t.ref_locked.to_owned(), y));
    y += 26.0;
    let text = crate::i18n::fill(t.ref_locked_text, &[&id]);
    let h = banner_h(&text) + 20.0;
    r.banner = Some(Note { text, color: ACCENT, rect: rect(x0, y, x1, y + h) });
    r.content_h = y + h + 10.0 - panel.top;
    r
}

/// Lays out the panel in `panel` for a build order, with a step selected or
/// not. `warnings` are the selected step's, with their colours.
pub(crate) fn layout(
    panel: D2D_RECT_F,
    f: &BoFile,
    sf: &BoFile,
    step: Option<usize>,
    ed: &Editor,
    warnings: &[(String, u32)],
    ctx: &PaletteContext,
) -> Rects {
    let mut r = Rects { panel, ctx: ctx.clone(), ..Default::default() };
    let y = layout_tabs(&mut r, ed.scroll);
    let end = match ed.tab {
        Tab::Help => layout_help(&mut r, ed, y),
        Tab::Properties => layout_properties(&mut r, f, ed, y),
        // The Map tab has its own layout ([`super::layout_plan`]); without a map to show, the steps.
        Tab::Steps | Tab::Map => layout_steps(&mut r, sf, step, warnings, ed, y),
    };
    finish_scroll(&mut r, end, ed.scroll);
    r
}

/// Places the tabs; returns where what is under them starts.
pub(super) fn layout_tabs(r: &mut Rects, scroll: f32) -> f32 {
    let top = r.panel.top + 12.0 - scroll;
    let (x0, x1) = (r.panel.left + PAD, r.panel.right - PAD);
    let width = (x1 - x0) / Tab::ALL.len() as f32;
    for (k, tab) in Tab::ALL.into_iter().enumerate() {
        let left = x0 + k as f32 * width;
        r.hits.push((Hit::Tab(tab), rect(left, top, left + width, top + 26.0)));
    }
    top + 36.0
}

/// The height of the content, which ends at `end`, and the scroll bar when it
/// is taller than the panel.
pub(super) fn finish_scroll(r: &mut Rects, end: f32, scroll: f32) {
    let panel = r.panel;
    r.content_h = end + scroll - panel.top;
    let view = panel.bottom - panel.top;
    if r.content_h > view + 0.5 {
        let size = (view * view / r.content_h).max(28.0);
        let at = panel.top + (view - size) * scroll / (r.content_h - view);
        let thumb = rect(panel.right - SCROLL_W - 2.0, at, panel.right - 2.0, at + size);
        r.thumb = Some(thumb);
        r.hits.insert(0, (Hit::Scrollbar, rect(panel.right - SCROLL_W - 4.0, panel.top, panel.right, panel.bottom)));
    }
}

pub(super) fn field_row(r: &mut Rects, y: &mut f32, field: Field) {
    let (x0, x1) = (r.panel.left + PAD, r.panel.right - PAD);
    r.hits.push((Hit::Field(field), rect(x0 + LABEL_W, *y, x1, *y + ROW_H - 4.0)));
    *y += ROW_H + 4.0;
}

pub(super) fn layout_help(r: &mut Rects, ed: &Editor, mut y: f32) -> f32 {
    let t = s::tr();
    let (x0, x1) = (r.panel.left + PAD, r.panel.right - PAD);
    r.hints.push((t.help_preview_hint, rect(x0, y, x1, y + 34.0)));
    y += 38.0;
    r.hits.push((Hit::EditHelp, rect(x0, y, x1, y + 30.0)));
    y += 40.0;
    r.help_source = Some((ed.help_source.clone(), y));
    y += 22.0;
    for (text, kind) in &ed.help_lines {
        let h = help_line_h(*kind);
        r.help.push(HelpRow { text: text.clone(), line: *kind, rect: rect(x0, y, x1, y + h) });
        y += h;
    }
    y + 20.0
}

/// The Properties tab: where the build order comes from, its fields, the
/// database's keys, what beats it and who wrote it.
pub(super) fn layout_properties(r: &mut Rects, f: &BoFile, ed: &Editor, mut y: f32) -> f32 {
    let t = s::tr();
    let (x0, x1) = (r.panel.left + PAD, r.panel.right - PAD);
    r.headings.push((t.editor_build_order.to_owned(), y));
    y += 26.0;
    let (text, color) = match f.origin {
        bo::Origin::Replay => (t.origin_replay, ACCENT),
        bo::Origin::Edited => (t.origin_edited, WARNING),
        bo::Origin::Scratch => (t.origin_scratch, MUTED),
    };
    let h = banner_h(text);
    r.banner = Some(Note { text: text.to_owned(), color, rect: rect(x0, y, x1, y + h) });
    y += h + 10.0;
    for field in [Field::Title, Field::Matchup, Field::Tags, Field::Notes] {
        field_row(r, &mut y, field);
    }

    // The keys of the official database, for build orders meant for it.
    y += 10.0;
    r.headings.push((t.editor_database.to_owned(), y));
    y += 26.0;
    for k in DB_KEYS {
        field_row(r, &mut y, Field::Key(k));
        if ed.focus == Some(Field::Key(k)) {
            for i in 0..ed.suggestions.len() {
                r.hits.push((Hit::Suggest(i), rect(x0 + LABEL_W, y - 4.0, x1, y + SUGGEST_H - 5.0)));
                y += SUGGEST_H;
            }
        }
    }
    let weak = if ed.weak_vs.is_empty() { t.weak_unknown.to_owned() } else { ed.weak_vs.clone() };
    r.rows.push(InfoRow { label: t.key_weak_vs, value: weak, top: y });
    y += ROW_H + 4.0;

    // Who wrote it and who improved it.
    y += 10.0;
    r.headings.push((t.editor_credits.to_owned(), y));
    y += 26.0;
    let people = f.contributors();
    let line = |c: &bo::Contributor| if c.what.is_empty() { c.name.clone() } else { format!("{} · {}", c.name, c.what) };
    let author = people.first().map_or_else(|| vec!["—".to_owned()], |c| vec![line(c)]);
    let others: Vec<String> = people.iter().skip(1).map(line).collect();
    let others = if others.is_empty() { vec!["—".to_owned()] } else { others };
    for (label, names) in [(t.credits_author, author), (t.credits_contributors, others)] {
        let n = names.len() as f32;
        r.credits.push(Credit { label, names, top: y });
        y += n * 20.0 + 12.0;
    }
    y + 10.0
}

/// The Steps tab: whose steps are edited, the selected step and the palette.
pub(super) fn layout_steps(r: &mut Rects, sf: &BoFile, step: Option<usize>, warnings: &[(String, u32)], ed: &Editor, mut y: f32) -> f32 {
    let t = s::tr();
    let group = ed.group;
    let ctx = r.ctx.clone();
    let (x0, x1) = (r.panel.left + PAD, r.panel.right - PAD);
    y = layout_players(r, &ctx, y);

    y += 10.0;
    if let Some((i, st)) = step.and_then(|i| sf.steps.get(i).map(|st| (i, st))) {
        let total = ctx.numbers.iter().copied().max().unwrap_or(0);
        r.headings.push((
            match ctx.numbers.get(i) {
                Some(&number) if number > 0 => s::editor_step(number, total),
                _ => t.editor_step_hidden.to_owned(),
            },
            y,
        ));
        y += 26.0;
        // The card: the big icon on the left, the name and the fields on the right.
        let card = rect(x0, y, x1, y + CARD_H);
        r.step_card =
            Some(StepCard { item: st.item, name: s::item_label(st.item, st.level), kind: item_kind(st.item).to_owned(), rect: card });
        let fx0 = x0 + 10.0 + CARD_ICON + 12.0 + CARD_LABEL_W;
        let mut fy = y + 40.0;
        for field in [Field::Time, Field::Frame, Field::Supply, Field::Note] {
            r.hits.push((Hit::Field(field), rect(fx0, fy, x1 - 10.0, fy + ROW_H - 4.0)));
            fy += ROW_H + 4.0;
        }
        let mut card_h = CARD_H;
        if st.goes_somewhere() {
            r.hits.push((Hit::Field(Field::Place), rect(fx0, fy, x1 - 10.0, fy + ROW_H - 4.0)));
            if ed.focus == Some(Field::Place) {
                let list = fy + ROW_H - 5.0;
                for i in 0..ed.suggestions.len() {
                    let top = list + i as f32 * SUGGEST_H;
                    r.hits.push((Hit::Suggest(i), rect(fx0, top, x1 - 10.0, top + SUGGEST_H - 1.0)));
                }
                card_h += ed.suggestions.len() as f32 * SUGGEST_H;
            }
        }
        if let Some(card) = &mut r.step_card {
            card.rect.bottom = y + card_h;
        }
        y += card_h + 8.0;
        // Each warning in full, as tall as its text needs.
        let mut wy = y;
        for (text, color) in warnings {
            let lines = (text.chars().count() as f32 * 6.4 / (x1 - x0 - 20.0)).ceil().max(1.0);
            let h = lines * 16.0 + 12.0;
            r.warnings.push(Note { text: text.clone(), color: *color, rect: rect(x0, wy, x1, wy + h) });
            wy += h + 6.0;
        }
        y = wy.max(y + WARN_H);
        let half = (x1 - x0 - 8.0) / 2.0;
        r.hits.push((Hit::Delete, rect(x0, y + 2.0, x0 + half, y + 30.0)));
        r.hits.push((Hit::Duplicate, rect(x0 + half + 8.0, y + 2.0, x1, y + 30.0)));
        // In the room between the step and the palette.
        if matches!(st.item, Item::Building(_)) {
            r.hits.push((Hit::OpenMap, rect(x0, y + 36.0, x1, y + 62.0)));
        }
        y += 68.0;
    } else {
        r.headings.push((t.editor_step_none.to_owned(), y));
        y += 26.0;
        r.hints.push((t.editor_step_hint, rect(x0, y, x1, y + 40.0)));
        // As tall as a selected step, so the palette below never moves.
        y += STEP_H;
    }

    y += 10.0;
    r.headings.push((t.editor_add.to_owned(), y));
    y += 26.0;
    let tab_w = (x1 - x0) / 3.0;
    for (k, g) in Group::ALL.into_iter().enumerate() {
        let left = x0 + k as f32 * tab_w;
        r.hits.push((Hit::Group(g), rect(left, y, left + tab_w, y + 26.0)));
    }
    y += 34.0;
    // The cells, centred in the panel's width.
    let cell = if group == Group::Research { CELL_RESEARCH } else { CELL };
    let per_row = ((x1 - x0 + 4.0) / cell).floor().max(1.0) as usize;
    let left = x0 + ((x1 - x0) - (per_row as f32 * cell - 4.0)) / 2.0;
    let items: Vec<Item> = ctx.avail.iter().map(|(i, _)| *i).collect();
    for (k, item) in items.iter().enumerate() {
        let (cx, cy) = (left + (k % per_row) as f32 * cell, y + (k / per_row) as f32 * cell);
        r.hits.push((Hit::Item(*item), rect(cx, cy, cx + cell - 4.0, cy + cell - 4.0)));
    }
    y += items.len().div_ceil(per_row) as f32 * cell + 6.0;
    // What the item pointed at needs, always in the same place.
    // As tall as the item with most to say, so nothing moves with the pointer.
    let rows = items.iter().map(|&item| facts::of(item).len()).max().unwrap_or(0);
    let height = STATUS_H + rows as f32 * FACT_H + 6.0;
    r.status = Some(rect(x0, y, x1, y + height));
    y += height + 8.0;
    r.hints.push((t.avail_legend, rect(x0, y, x1, y + 34.0)));
    y += 48.0;
    // Frames and seconds: every rule counts frames, the clock shows seconds.
    r.headings.push((t.calc_title.to_owned(), y));
    y += 26.0;
    r.hits.push((Hit::Field(Field::Calc), rect(x0, y, x1, y + ROW_H - 4.0)));
    y += ROW_H;
    r.calc = Some(rect(x0, y, x1, y + 40.0));
    y + 48.0
}

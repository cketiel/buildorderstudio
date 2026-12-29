//! Steps: selecting, adding, moving, duplicating and deleting them.

use replay::build_order::Item;

use crate::app::App;
use crate::strings as s;
use buildorder::bo::{self, BoFile, Step};

use super::{ADD_GAP, new_tech_problem, secs};

impl App {
    /// Frame a step added now would get: a second after the selected step,
    /// or after the last one.
    pub(super) fn insert_frame(f: &BoFile, selected: Option<usize>) -> u32 {
        let after = selected.or(f.steps.len().checked_sub(1));
        after.and_then(|i| f.steps.get(i)).map_or(0, |s| s.frame + ADD_GAP)
    }

    /// Selects a step of the active build order (or none).
    pub(crate) fn select_step(&mut self, step: Option<usize>) {
        self.commit_field();
        if let Some(d) = self.docs.get_mut(self.active)
            && d.selected != step
        {
            d.selected = step;
            d.map_state.hall = None;
            self.layout_editor();
            self.invalidate();
        }
    }

    /// Adds an item as a step after the selected one (or at the end), and
    /// selects it.
    pub(crate) fn add_step(&mut self, item: Item) {
        self.add_step_at(item, None);
    }

    /// Adds an item as a step at a frame (`None`: after the selected step).
    pub(crate) fn add_step_at(&mut self, item: Item, frame: Option<u32>) {
        self.commit_field();
        self.edit_side(true, |f, sel| {
            let frame = frame.unwrap_or_else(|| Self::insert_frame(f, *sel));
            let step = Step::new(frame, item, next_level(f, item));
            *sel = Some(f.insert_step(step));
        });
        // A step of a hidden kind (workers are hidden at first) shows up.
        let worker =
            self.bo_doc().map(|d| replay::data::worker(d.bo.players.get(d.side).map_or(d.bo.players[0].player.race, |p| p.player.race)));
        let o = &mut self.options;
        let shown = match item {
            Item::Unit(id) if Some(id) == worker => &mut o.workers,
            Item::Unit(_) => &mut o.units,
            Item::Building(_) => &mut o.buildings,
            Item::Tech(_) | Item::Upgrade(_) => &mut o.research,
            Item::Scout => &mut o.scouting,
        };
        if !*shown {
            *shown = true;
            self.relayout();
        }
        self.scroll_to_selected();
    }

    /// Deletes the selected step.
    pub(crate) fn delete_step(&mut self) {
        self.editor.end();
        self.edit_side(true, |f, sel| {
            if let Some(i) = sel.filter(|&i| i < f.steps.len()) {
                f.steps.remove(i);
                *sel = if f.steps.is_empty() { None } else { Some(i.min(f.steps.len() - 1)) };
            }
        });
    }

    /// Why moving a step to a frame is not allowed (it breaks the tech
    /// tree), or `None` when it is.
    pub(crate) fn move_blocked(&self, i: usize, frame: u32) -> Option<String> {
        let d = self.bo_doc()?;
        let f = d.file.as_ref()?;
        // A variation's steps are checked when they are dropped.
        if d.variation.is_some() && d.side == 1 {
            return None;
        }
        if i >= f.side(d.side).steps.len() {
            return None;
        }
        let mut after = f.clone();
        after.side_mut(d.side).move_step(i, frame);
        after.recompute_supply();
        new_tech_problem(f, &after)
    }

    /// Drops a dragged step at a frame (see [`Self::edit`] for the checks).
    pub(crate) fn drop_step(&mut self, i: usize, frame: u32) {
        self.edit_side(true, |f, sel| {
            if i < f.steps.len() && f.steps[i].frame != frame {
                *sel = Some(f.move_step(i, frame));
            }
        });
    }

    /// Copies the selected step right after it.
    pub(crate) fn duplicate_step(&mut self) {
        self.commit_field();
        self.edit_side(true, |f, sel| {
            if let Some(i) = sel.filter(|&i| i < f.steps.len()) {
                let mut step = f.steps[i].clone();
                step.frame += ADD_GAP;
                *sel = Some(f.insert_step(step));
            }
        });
        self.scroll_to_selected();
    }

    /// Scrolls the viewer so the selected step's card is in sight.
    pub(crate) fn scroll_to_selected(&mut self) {
        let Some((side, sel)) = self.doc().and_then(|d| Some((d.side, d.selected?))) else { return };
        let Some(c) = self.layout.cards.iter().find(|c| c.player == side && c.event == sel) else { return };
        let (w, h) = self.viewer_size();
        let len = crate::ui::view::viewport_len(&self.layout, w, h);
        let at = if self.layout.horizontal { c.x } else { c.y };
        if at < self.scroll_target + 40.0 || at > self.scroll_target + len - 120.0 {
            self.scroll_to(at - len / 3.0, true);
        }
    }

    /// Moves the selected step to a frame. Later, it pushes what depends on
    /// it by as much (and says so); earlier, it moves alone.
    pub(super) fn move_selected(&mut self, frame: u32) {
        let mut pushed = Vec::new();
        self.edit_side(true, |f, sel| {
            if let Some(i) = sel.filter(|&i| i < f.steps.len()) {
                let (at, list) = f.move_step_pushing(i, frame);
                *sel = Some(at);
                pushed = list;
            }
        });
        if !pushed.is_empty() {
            let list: Vec<String> = pushed
                .iter()
                .take(5)
                .map(|m| format!("{} {} (+{} frames, {})", bo::item_name(m.item, m.level), bo::clock(m.from), m.delay(), secs(m.delay())))
                .collect();
            let more = if pushed.len() > 5 { ", …" } else { "" };
            self.set_notice(crate::i18n::fill(s::tr().rules_pushed, &[&pushed.len(), &format!("{}{more}", list.join(", "))]));
        }
    }

    /// A click on an item of the palette: added now if it can be ordered,
    /// at the first moment it can if it waits for a build, and not at all
    /// (with the reason) if a requirement is missing.
    pub(super) fn palette_click(&mut self, item: Item) {
        use replay::tech::Availability;
        let Some(d) = self.bo_doc() else { return };
        let ctx = Self::palette_context(d, self.editor.group, &self.numbers);
        let Some(&(_, a)) = ctx.avail.iter().find(|(i, _)| *i == item) else { return self.add_step(item) };
        let name = s::item_label(item, 0);
        match a {
            Availability::Ready => self.add_step(item),
            Availability::Wait { at, .. } => {
                self.add_step_at(item, Some(at));
                self.set_notice(s::added_at(&name, &bo::clock(at)));
            }
            Availability::Locked(_) => {
                let (why, how) = s::availability(&name, a, &bo::clock(ctx.at));
                self.set_notice(format!("{why} {how}"));
            }
        }
    }
}

/// Level an item takes when added: the next one of a 3-level upgrade.
pub(super) fn next_level(f: &BoFile, item: Item) -> u8 {
    match item {
        Item::Upgrade(id) if replay::data::upgrade(id).is_some_and(|d| d.max_level() > 1) => {
            let done = f.steps.iter().filter(|s| s.item == item).count() as u8;
            (done + 1).min(3)
        }
        _ => 0,
    }
}

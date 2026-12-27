//! Variations of a build order, and Undo and Redo.

use crate::app::App;
use crate::strings as s;

use super::Snapshot;

impl App {
    /// Adds a variation that leaves the main line after the selected step (or
    /// at the end) and opens it beside the main line.
    pub(crate) fn variation_add(&mut self) {
        let Some(d) = self.bo_doc() else { return };
        let len = d.file.as_ref().map_or(0, |f| f.steps.len());
        let from = d.selected.map_or(len + 1, |i| i + 2).min(len + 1);
        let mut id = None;
        self.edit(false, |f, _| id = f.add_variation(None, from, s::tr().var_new_name).ok());
        if id.is_some() {
            self.show_variation(id);
        }
    }

    /// The open variation leaves the main line after the selected step.
    pub(crate) fn variation_branch(&mut self) {
        let Some(d) = self.bo_doc() else { return };
        let (Some(id), Some(i)) = (d.variation.clone(), d.selected) else { return };
        let mut ok = true;
        self.edit(false, |f, _| ok = f.move_branch(&id, i + 2).is_ok());
        if !ok {
            self.set_notice(s::tr().var_bad_step.to_owned());
        }
    }

    /// The open variation becomes the main line; the old main line, a variation.
    pub(crate) fn variation_promote(&mut self) {
        let Some(id) = self.bo_doc().and_then(|d| d.variation.clone()) else { return };
        let mut demoted = None;
        self.edit(true, |f, sel| {
            demoted = f.promote(&id, s::tr().var_old_main).ok();
            *sel = None;
        });
        if demoted.is_some() {
            self.show_variation(demoted);
        }
    }

    /// Deletes the open variation and its sub-variations (Undo brings them back).
    pub(crate) fn variation_delete(&mut self) {
        let Some(id) = self.bo_doc().and_then(|d| d.variation.clone()) else { return };
        let mut n = 0;
        self.edit(false, |f, _| n = f.delete_variation(&id).unwrap_or(0));
        self.show_variation(None);
        self.set_notice(crate::i18n::fill(s::tr().var_deleted, &[&n]));
    }

    /// Undoes the last change of the active build order.
    pub(crate) fn undo(&mut self) {
        self.history(true);
    }

    /// Redoes the last undone change.
    pub(crate) fn redo(&mut self) {
        self.history(false);
    }

    pub(super) fn history(&mut self, undo: bool) {
        self.editor.end();
        let Some(d) = self.docs.get_mut(self.active) else { return };
        let Some(file) = d.file.as_mut() else { return };
        let Some(snap) = (if undo { d.undo.pop() } else { d.redo.pop() }) else { return };
        let current = Snapshot { file: std::mem::replace(file, snap.file), selected: d.selected };
        d.selected = snap.selected;
        if undo {
            d.redo.push(current);
        } else {
            d.undo.push(current);
        }
        d.dirty = true;
        self.refresh_doc();
        self.relayout();
    }
}

//! Work on a copy of the database: help texts, ids and corrections.

use crate::app::{App, Deferred};
use crate::strings as s;
use crate::ui::editor;
use buildorder::bo;

use super::SuggestTarget;

impl App {
    /// Opens the help page of the open build order in the interface language
    /// (`help/<lang>/builds/<id>.md` of its database copy), creating it with
    /// the title when it does not exist yet.
    pub(crate) fn edit_help(&mut self) {
        let t = s::tr();
        let Some(d) = self.bo_doc() else { return };
        let id = d.file.as_ref().and_then(|f| f.values("id").next());
        let (Some(root), Some(id)) = (buildorder_store::checkout::database_root(&d.path), id) else {
            self.set_notice(t.help_needs_copy.to_owned());
            return;
        };
        let lang = &crate::i18n::active().locale()[..2];
        let page = root.join("help").join(lang).join("builds").join(format!("{id}.md"));
        if !page.exists() {
            let title = d.file.as_ref().map(|f| f.title.clone()).unwrap_or_default();
            let made = page.parent().is_some_and(|p| std::fs::create_dir_all(p).is_ok())
                && std::fs::write(&page, format!("# {title}\n\n")).is_ok();
            if !made {
                self.set_notice(t.help_not_created.to_owned());
                return;
            }
        }
        crate::platform::launch::open_in_editor(&page);
        self.set_notice(crate::i18n::fill(t.help_opened, &[&page.display()]));
    }

    /// A new id typed for a build order that already had one, inside a copy of
    /// the database: changing it has to follow every link, so it is asked first.
    pub(super) fn rename_request(&mut self) -> Option<Deferred> {
        let new = self.editor.text.trim().to_owned();
        let d = self.bo_doc()?;
        let old = d.file.as_ref()?.values("id").next()?;
        let root = buildorder_store::checkout::database_root(&d.path)?;
        if new.is_empty() || new == old || editor::key_problem("id", &new).is_some() {
            return None;
        }
        if d.dirty {
            self.set_notice(s::tr().rename_save_first.to_owned());
            return None;
        }
        self.editor.end();
        self.invalidate();
        Some(Deferred::RenameIdConfirm(root, old, new))
    }

    /// Changes an id everywhere in a database copy and opens the renamed file
    /// in place of the old one.
    pub(crate) fn rename_id(&mut self, root: &std::path::Path, old: &str, new: &str) {
        let t = s::tr();
        match buildorder_store::maintainer::rename_id(root, old, new) {
            Ok(files) => {
                // The copy in memory still has the old links.
                self.editor.db_copy = None;
                let renamed = files.iter().find(|f| f.ends_with(&format!("/{new}.bo"))).map(|f| root.join(f));
                if let Some(path) = renamed {
                    let active = self.active;
                    self.close_tab(active);
                    self.open(&path.to_string_lossy());
                }
                self.set_notice(crate::i18n::fill(t.renamed_id, &[&old, &new, &files.len()]));
            }
            Err(e) => self.set_notice(e.to_string()),
        }
    }

    /// Reads the help of the open build order for the Help tab, wrapped to the
    /// panel: the page of its database copy in the interface language, else the
    /// file's own `[help]` section, else the English one.
    pub(super) fn load_help(&mut self) {
        let t = s::tr();
        let lang = &crate::i18n::active().locale()[..2];
        let Some(d) = self.bo_doc() else { return };
        let Some(f) = d.file.as_ref() else { return };
        let page = buildorder_store::checkout::database_root(&d.path)
            .zip(f.values("id").next())
            .map(|(root, id)| root.join("help").join(lang).join("builds").join(format!("{id}.md")));
        let (text, source) = if let Some(text) = page.as_ref().and_then(|p| std::fs::read_to_string(p).ok()) {
            (text, page.map(|p| p.display().to_string()).unwrap_or_default())
        } else if let Some(text) = f.help_in(lang) {
            (text.to_owned(), format!("[help {lang}]"))
        } else if let Some(text) = f.help_in("en") {
            (text.to_owned(), "[help en]".to_owned())
        } else {
            (String::new(), t.help_none.to_owned())
        };
        let width = self.shell.editor.map_or(260.0, |r| r.right - r.left - 28.0);
        let mut lines = Vec::new();
        for (block, kind) in editor::help_blocks(&text) {
            let font = if kind == editor::HelpLine::Heading { &self.gfx.fonts.bold } else { &self.gfx.fonts.small };
            let mut line = String::new();
            for word in block.split(' ') {
                let candidate = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
                if !line.is_empty() && self.gfx.measure(&candidate, font) > width {
                    lines.push((std::mem::take(&mut line), kind));
                    word.clone_into(&mut line);
                } else {
                    line = candidate;
                }
            }
            lines.push((line, kind));
        }
        self.editor.help_lines = lines;
        self.editor.help_source = source;
    }

    /// What corrections are suggested for.
    pub(crate) fn suggest_target(&mut self) -> Option<SuggestTarget> {
        let d = self.bo_doc()?;
        let f = d.file.as_ref();
        let id = f.and_then(|f| f.values("id").next());
        let (Some(root), Some(id)) = (buildorder_store::checkout::database_root(&d.path), id) else {
            self.set_notice(s::tr().sug_needs_copy.to_owned());
            return None;
        };
        if d.dirty {
            self.set_notice(s::tr().rename_save_first.to_owned());
            return None;
        }
        let line = match (&d.variation, d.side) {
            (Some(v), 1) => v.clone(),
            _ => String::new(),
        };
        Some(SuggestTarget { root, id, line })
    }

    /// Applies the accepted corrections to the line being edited (one undo step).
    /// A suggested variation becomes a new branch of `line` ("" = main line)
    /// at its step, with the steps of the replays that take it.
    pub(crate) fn apply_corrections(&mut self, accepted: &[buildorder::corrections::Suggestion], line: &str) {
        use buildorder::corrections::Kind;
        let (branches, steps): (Vec<_>, Vec<_>) = accepted.iter().cloned().partition(|s| matches!(s.kind, Kind::Branch { .. }));
        let mut changed = steps.is_empty()
            || self.edit_side(true, |f, sel| {
                buildorder::corrections::apply(&mut f.steps, &steps);
                f.recompute_supply();
                *sel = None;
            });
        for b in &branches {
            let Kind::Branch { step, item, level, steps } = &b.kind else { continue };
            let name = crate::i18n::fill(s::tr().sug_variation_name, &[&bo::item_name(*item, *level)]);
            changed |= self.edit(true, |f, _| {
                let parent = (!line.is_empty()).then_some(line);
                if let Ok(id) = f.add_variation(parent, *step, &name)
                    && let Some(v) = f.variations.iter_mut().find(|v| v.id == id)
                {
                    v.steps.clone_from(steps);
                }
            });
        }
        if changed {
            self.set_notice(crate::i18n::fill(s::tr().sug_applied, &[&accepted.len()]));
        }
    }

    /// Loads the copy of the database the open file is in (once per copy),
    /// unless it is one of the loaded databases.
    pub(super) fn load_db_copy(&mut self) {
        let root = self
            .bo_doc()
            .and_then(|d| buildorder_store::checkout::database_root(&d.path))
            .filter(|root| !self.library.dbs.iter().any(|db| &db.root == root));
        match root {
            None => self.editor.db_copy = None,
            Some(r) if self.editor.db_copy.as_ref().is_some_and(|db| db.root == r) => {}
            Some(r) => self.editor.db_copy = buildorder_store::database::Database::load(&r).ok(),
        }
    }

    /// What beats the open build order, from the other build orders' `counters`
    /// (clear first, then those with an edge).
    pub(super) fn weak_vs(&self) -> String {
        let Some(id) = self.bo_doc().and_then(|d| d.file.as_ref()).and_then(|f| f.values("id").next()) else { return String::new() };
        let (mut hard, mut soft) = (Vec::new(), Vec::new());
        for db in self.library.dbs.iter().chain(self.editor.db_copy.as_ref()) {
            for (e, strength) in db.countered_by(&id) {
                let list = if strength == buildorder_store::database::Strength::Hard { &mut hard } else { &mut soft };
                if !list.contains(&e.id) {
                    list.push(e.id.clone());
                }
            }
        }
        let soft = soft.into_iter().map(|i| format!("{i} ({})", s::tr().weak_edge));
        hard.into_iter().chain(soft).collect::<Vec<_>>().join(", ")
    }
}

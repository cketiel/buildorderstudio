//! Editing build orders: what the editor panel, the Edit menu and the
//! viewer do to the active `.bo` document.
//!
//! Every change goes through [`App::edit`], which keeps a copy of the build
//! order for Undo, marks the document as changed and rebuilds what the
//! viewer shows.

use std::path::{Path, PathBuf};

use replay::build_order::Item;
use replay::header::Race;
use windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY;

use crate::app::{App, Deferred, Doc, Focus};
use crate::settings;
use crate::strings as s;
use crate::ui::editor::{self, Field, Hit, KeyResult};
use crate::ui::explorer::Kind;
use crate::ui::layout;
use buildorder::bo::{self, BoFile, Step};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_ESCAPE, VK_RETURN, VK_TAB, VK_UP};

/// Most changes kept for Undo.
const MAX_UNDO: usize = 200;
/// Frames between a step and one added after it (one second).
const ADD_GAP: u32 = 24;

/// The first tech tree problem `after` has that `before` did not, said for
/// the user. Problems a file already had (a replay's oddities) do not count.
fn new_tech_problem(before: &BoFile, after: &BoFile) -> Option<String> {
    (0..after.sides()).find_map(|i| new_side_problem(before.side(i.min(before.sides() - 1)), after.side(i)))
}

/// [`new_tech_problem`] for one player of the file.
fn new_side_problem(before: &BoFile, after: &BoFile) -> Option<String> {
    let problems = |f: &BoFile| {
        let mut f = f.clone();
        f.opponent = None;
        let bo = f.to_build_order();
        let events = &bo.players[0].events;
        replay::tech::check(f.race(), events)
            .into_iter()
            .map(|p| (events[p.event].item, events[p.event].level, p.missing, events[p.event].frame))
            .collect::<Vec<_>>()
    };
    let mut old = problems(before);
    for (item, level, missing, frame) in problems(after) {
        // The same problem of the same item, wherever it now is.
        if let Some(k) = old.iter().position(|&(i, l, m, _)| (i, l, m) == (item, level, missing)) {
            old.swap_remove(k);
        } else {
            return Some(s::tech_problem(&bo::item_name(item, level), missing, &bo::clock(frame)));
        }
    }
    None
}

/// Frames as seconds, one decimal ("8.4 s").
pub fn secs(frames: u32) -> String {
    let text = format!("{:.1} s", frames as f64 * 42.0 / 1000.0);
    if crate::i18n::active().locale().starts_with("es") { text.replace('.', ",") } else { text }
}

/// What the game's rules say about one step of a player: it starts before
/// its requirements are finished, before a building of its kind is free,
/// before a larva. Told from the step and from the step that holds it back,
/// with how many frames to move which one; the step to move is always the
/// earlier one, so moving it pushes what follows. Never blocks anything.
pub fn rule_texts(pb: &replay::build_order::PlayerBuild, i: usize) -> Vec<String> {
    use replay::tech::{self, Why};
    let t = s::tr();
    let ev = &pb.events;
    let fill = crate::i18n::fill;
    let name = |k: usize| bo::item_name(ev[k].item, ev[k].level);
    let unit = |id: u16| replay::data::unit(id).map_or("?", |d| d.name);
    let bounds = tech::bounds(pb.player.race, ev);
    let mut out = Vec::new();
    for (k, b) in bounds.iter().enumerate() {
        let Some(b) = b else { continue };
        let early = b.early(ev[k].frame);
        if early == 0 {
            continue;
        }
        if k == i {
            let why = match b.why {
                Why::Needs(u) => {
                    let warp = if replay::data::finish(u) == replay::data::Finish::WarpIn { t.why_warp } else { "" };
                    fill(t.why_needs, &[&unit(u), &b.at, &bo::clock(b.at), &warp])
                }
                Why::Busy(u) => fill(t.why_busy, &[&unit(u), &b.at, &bo::clock(b.at), &b.by.map_or_else(String::new, name)]),
                Why::Larva => fill(t.why_larva, &[&b.at, &bo::clock(b.at)]),
                Why::Researched(id) => fill(t.why_tech, &[&replay::data::tech(id).map_or("?", |d| d.name), &b.at, &bo::clock(b.at)]),
                Why::Level(l) => fill(t.why_level, &[&l, &b.at, &bo::clock(b.at)]),
            };
            let mut text = fill(t.rule_early, &[&name(i), &bo::clock(ev[i].frame), &ev[i].frame, &early, &secs(early), &why]);
            if let Some(j) = b.by
                && ev[j].frame >= early
            {
                let to = ev[j].frame - early;
                text.push(' ');
                text.push_str(&fill(t.rule_fix_prev, &[&name(j), &bo::clock(ev[j].frame), &early, &to, &bo::clock(to)]));
            }
            text.push(' ');
            text.push_str(&fill(t.rule_fix_self, &[&b.at, &bo::clock(b.at)]));
            out.push(text);
        } else if b.by == Some(i) && ev[i].frame >= early {
            let to = ev[i].frame - early;
            out.push(fill(t.rule_holds, &[&name(k), &bo::clock(ev[k].frame), &early, &secs(early), &to, &bo::clock(to)]));
        }
    }
    // What has nothing to come from at all (no Gateway ordered, …).
    for p in tech::check(pb.player.race, ev).into_iter().filter(|p| p.event == i) {
        if tech::ready_at(ev, p.missing).is_none() {
            out.push(s::tech_problem(&name(i), p.missing, &bo::clock(ev[i].frame)));
        }
    }
    out
}

/// Steps of a player that break the game's rules, in order.
pub fn rule_breaks(pb: &replay::build_order::PlayerBuild) -> Vec<usize> {
    use replay::tech;
    let ev = &pb.events;
    let mut v: Vec<usize> = tech::bounds(pb.player.race, ev)
        .iter()
        .enumerate()
        .filter(|(k, b)| b.is_some_and(|b| b.early(ev[*k].frame) > 0))
        .map(|(k, _)| k)
        .collect();
    v.extend(tech::check(pb.player.race, ev).into_iter().filter(|p| tech::ready_at(ev, p.missing).is_none()).map(|p| p.event));
    v.sort_unstable();
    v.dedup();
    v
}

/// A build order as it was, for Undo and Redo.
pub struct Snapshot {
    file: BoFile,
    selected: Option<usize>,
}

/// The steps being edited in a document: the player's (0 own, 1 opponent),
/// or, with a variation open and its column chosen, the variation's whole line.
pub fn edited_side(d: &Doc) -> Option<std::borrow::Cow<'_, BoFile>> {
    let f = d.file.as_ref()?;
    if locked(d) {
        return None;
    }
    match (&d.variation, d.side) {
        (Some(id), 1) => f.variation_view(id).map(std::borrow::Cow::Owned),
        _ => Some(std::borrow::Cow::Borrowed(f.side(d.side))),
    }
}

/// The column chosen is a line shown for reference: it is not edited here.
pub fn locked(d: &Doc) -> bool {
    d.bo.players.get(d.side).is_some_and(|p| p.reference)
}

/// The id of the reference line in a document's view: the opponent of the
/// variation open, or the build order the main line is played against.
pub fn reference_id(d: &Doc) -> String {
    let Some(f) = &d.file else { return String::new() };
    match d.variation.as_deref().and_then(|id| f.variation(id)) {
        Some(v) => v.opponent_id.clone(),
        None => f.values("main-vs").next().unwrap_or_default(),
    }
}

impl App {
    /// The active document, if it is a build order the editor applies to.
    pub fn bo_doc(&self) -> Option<&Doc> {
        self.doc().filter(|d| d.file.is_some())
    }

    /// The editor panel is shown: for a build order, and for a replay (to
    /// say why it is not edited).
    pub fn editor_shown(&self) -> bool {
        self.settings.editor_visible && self.doc().is_some()
    }

    /// Warnings about a step, with their colours: a broken tech tree (red),
    /// a supply that looks wrong (amber). They never stop saving.
    fn step_warnings(d: &Doc) -> Vec<(String, u32)> {
        let (Some(f), Some(i)) = (edited_side(d), d.selected) else { return Vec::new() };
        let Some(st) = f.steps.get(i) else { return Vec::new() };
        let mut out = Vec::new();
        let Some(pb) = d.bo.players.get(d.side) else { return Vec::new() };
        let _ = st;
        for text in rule_texts(pb, i) {
            out.push((text, crate::ui::theme::DANGER));
        }
        if let Some(w) = f.supply_warnings().into_iter().find(|w| w.step == i) {
            out.push((s::supply_differs(&bo::supply_text(w.supply_x2, w.cap_x2)), crate::ui::theme::WARNING));
        }
        if f.over_supply(i) {
            out.push((s::tr().supply_over.to_owned(), crate::ui::theme::WARNING));
        }
        out
    }

    /// Opens the help page of the open build order in the interface language
    /// (`help/<lang>/builds/<id>.md` of its database copy), creating it with
    /// the title when it does not exist yet.
    pub fn edit_help(&mut self) {
        let t = s::tr();
        let Some(d) = self.bo_doc() else { return };
        let id = d.file.as_ref().and_then(|f| f.values("id").next());
        let (Some(root), Some(id)) = (buildorder::proposal::database_root(&d.path), id) else {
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
        crate::app::open_in_editor(&page);
        self.set_notice(crate::i18n::fill(t.help_opened, &[&page.display()]));
    }

    /// A new id typed for a build order that already had one, inside a copy of
    /// the database: changing it has to follow every link, so it is asked first.
    fn rename_request(&mut self) -> Option<Deferred> {
        let new = self.editor.text.trim().to_owned();
        let d = self.bo_doc()?;
        let old = d.file.as_ref()?.values("id").next()?;
        let root = buildorder::proposal::database_root(&d.path)?;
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
    pub fn rename_id(&mut self, root: &std::path::Path, old: &str, new: &str) {
        let t = s::tr();
        match buildorder::maintainer::rename_id(root, old, new) {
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
            Err(e) => self.set_notice(e),
        }
    }

    /// Reads the help of the open build order for the Help tab, wrapped to the
    /// panel: the page of its database copy in the interface language, else the
    /// file's own `[help]` section, else the English one.
    fn load_help(&mut self) {
        let t = s::tr();
        let lang = &crate::i18n::active().locale()[..2];
        let Some(d) = self.bo_doc() else { return };
        let Some(f) = d.file.as_ref() else { return };
        let page = buildorder::proposal::database_root(&d.path)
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
                    line = word.to_owned();
                } else {
                    line = candidate;
                }
            }
            lines.push((line, kind));
        }
        self.editor.help_lines = lines;
        self.editor.help_source = source;
    }

    /// What corrections are suggested for: the database copy, the build order's
    /// id and the line being edited (a variation id, or "" for the main line).
    pub fn suggest_target(&mut self) -> Option<(std::path::PathBuf, String, String)> {
        let d = self.bo_doc()?;
        let f = d.file.as_ref();
        let id = f.and_then(|f| f.values("id").next());
        let (Some(root), Some(id)) = (buildorder::proposal::database_root(&d.path), id) else {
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
        Some((root, id, line))
    }

    /// Applies the accepted corrections to the line being edited (one undo step).
    /// A suggested variation becomes a new branch of `line` ("" = main line)
    /// at its step, with the steps of the replays that take it.
    pub fn apply_corrections(&mut self, accepted: &[buildorder::corrections::Suggestion], line: &str) {
        use buildorder::corrections::Kind;
        let (branches, steps): (Vec<_>, Vec<_>) = accepted.iter().cloned().partition(|s| matches!(s.kind, Kind::Branch { .. }));
        let mut changed = steps.is_empty()
            || self.edit_side(true, |f, sel| {
                buildorder::corrections::apply(&mut f.steps, &steps);
                f.recompute_supply();
                *sel = None;
            });
        for b in &branches {
            let Kind::Branch { step, item, steps } = &b.kind else { continue };
            let name = crate::i18n::fill(s::tr().sug_variation_name, &[item]);
            changed |= self.edit(true, |f, _| {
                let parent = (!line.is_empty()).then_some(line);
                if let Ok(id) = f.add_variation(parent, *step, &name)
                    && let Some(v) = f.variations.iter_mut().find(|v| v.id == id)
                {
                    v.steps = steps.clone();
                }
            });
        }
        if changed {
            self.set_notice(crate::i18n::fill(s::tr().sug_applied, &[&accepted.len()]));
        }
    }

    /// Loads the copy of the database the open file is in (once per copy),
    /// unless it is one of the loaded databases.
    fn load_db_copy(&mut self) {
        let root = self
            .bo_doc()
            .and_then(|d| buildorder::proposal::database_root(&d.path))
            .filter(|root| !self.library.dbs.iter().any(|db| &db.root == root));
        match root {
            None => self.editor.db_copy = None,
            Some(r) if self.editor.db_copy.as_ref().is_some_and(|db| db.root == r) => {}
            Some(r) => self.editor.db_copy = buildorder::database::Database::load(&r).ok(),
        }
    }

    /// What beats the open build order, from the other build orders' `counters`
    /// (clear first, then those with an edge).
    fn weak_vs(&self) -> String {
        let Some(id) = self.bo_doc().and_then(|d| d.file.as_ref()).and_then(|f| f.values("id").next()) else { return String::new() };
        let (mut hard, mut soft) = (Vec::new(), Vec::new());
        for db in self.library.dbs.iter().chain(self.editor.db_copy.as_ref()) {
            for (e, strength) in db.countered_by(&id) {
                let list = if strength == buildorder::database::Strength::Hard { &mut hard } else { &mut soft };
                if !list.contains(&e.id) {
                    list.push(e.id.clone());
                }
            }
        }
        let soft = soft.into_iter().map(|i| format!("{i} ({})", s::tr().weak_edge));
        hard.into_iter().chain(soft).collect::<Vec<_>>().join(", ")
    }

    /// Lays out the editor panel again (after a change of size, document,
    /// selection or palette group).
    pub fn layout_editor(&mut self) {
        if self.bo_doc().is_some() {
            self.load_db_copy();
            self.editor.weak_vs = self.weak_vs();
            if self.editor.tab == editor::Tab::Help {
                self.load_help();
            }
        }
        self.editor_rects = match (self.shell.editor, self.docs.get(self.active)) {
            (Some(r), Some(d)) if d.file.is_some() && locked(d) => {
                editor::layout_locked(r, &reference_id(d), &Self::palette_context(d, self.editor.group))
            }
            (Some(r), Some(d)) if d.file.is_some() => {
                let f = d.file.as_ref().expect("checked");
                let warnings = Self::step_warnings(d);
                let ctx = Self::palette_context(d, self.editor.group);
                let mut rects = editor::layout(r, f, &edited_side(d).expect("bo doc"), d.selected, &self.editor, &warnings, &ctx);
                // Keep the scroll inside the content.
                let max = (rects.content_h - (r.bottom - r.top)).max(0.0);
                if self.editor.scroll > max {
                    self.editor.scroll = max;
                    rects = editor::layout(r, f, &edited_side(d).expect("bo doc"), d.selected, &self.editor, &warnings, &ctx);
                }
                rects
            }
            (Some(r), Some(_)) => editor::layout_replay(r),
            _ => editor::Rects::default(),
        };
    }

    /// What the palette needs: the moment a new step would get, whether each
    /// item can be ordered then, the players and their colours.
    fn palette_context(d: &Doc, group: editor::Group) -> editor::PaletteContext {
        let f = d.file.as_ref().expect("bo doc");
        let view = edited_side(d).unwrap_or(std::borrow::Cow::Borrowed(f));
        let sf: &BoFile = &view;
        let at = Self::insert_frame(sf, d.selected);
        let events = d.bo.players.get(d.side).map_or(&[][..], |p| p.events.as_slice());
        let race = sf.race();
        let avail = editor::palette(race, group)
            .into_iter()
            .map(|item| {
                let level = next_level(sf, item);
                (item, replay::tech::availability(race, events, item, level, bo::build_time(item, level), at))
            })
            .collect();
        // The players the viewer shows, the reference line included.
        let players =
            d.bo.players
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let name = if p.player.name.trim().is_empty() { bo::generic_player(p.player.race) } else { p.player.name.clone() };
                    (name, p.player.race, crate::ui::view::pcolor(&d.bo, i), p.reference)
                })
                .collect();
        let _ = f;
        editor::PaletteContext {
            at,
            avail,
            players,
            side: d.side,
            rules: d.bo.players.get(d.side).filter(|p| !p.reference).map(|p| {
                rule_breaks(p)
                    .into_iter()
                    .map(|k| format!("{} {}", bo::item_name(p.events[k].item, p.events[k].level), bo::clock(p.events[k].frame)))
                    .collect()
            }),
            tint: crate::ui::view::pcolor(&d.bo, d.side.min(d.bo.players.len().saturating_sub(1))),
            worker: replay::data::worker(race),
        }
    }

    /// Frame a step added now would get: a second after the selected step,
    /// or after the last one.
    fn insert_frame(f: &BoFile, selected: Option<usize>) -> u32 {
        let after = selected.or(f.steps.len().checked_sub(1));
        after.and_then(|i| f.steps.get(i)).map_or(0, |s| s.frame + ADD_GAP)
    }

    /// Starts a new, empty build order for a race, in a tab of its own.
    pub fn new_bo(&mut self, race: Race) {
        let mut file = BoFile::default();
        file.race = Some(race);
        file.matchup = format!("{}vX", race.letter());
        let bo = file.to_build_order();
        let file_name = format!("{}.{}", s::tr().untitled, bo::EXTENSION);
        self.commit_field();
        self.save_view_state();
        let ordinals = layout::ordinals(&bo);
        self.docs.push(Doc::new(Kind::BuildOrder, bo, Some(file), PathBuf::new(), file_name, String::new(), ordinals));
        self.active = self.docs.len() - 1;
        self.refresh_doc();
        self.load_view_state();
        self.focus = Focus::Viewer;
        self.settings.editor_visible = true;
        self.relayout();
    }

    /// Changes the active build order. `structure` tells whether steps were
    /// added, removed or moved: the supply is worked out again, and a change
    /// that breaks the tech tree (a Gateway before any Pylon is finished) is
    /// not made. Returns whether the change was made.
    pub fn edit(&mut self, structure: bool, change: impl FnOnce(&mut BoFile, &mut Option<usize>)) -> bool {
        if self.doc().is_some_and(locked) {
            self.set_notice(s::tr().ref_locked.into());
            self.invalidate();
            return false;
        }
        self.edit_unlocked(structure, change)
    }

    /// A change to the file's header (a colour), allowed with a reference
    /// line chosen: it does not touch that line's steps.
    pub fn edit_whole(&mut self, change: impl FnOnce(&mut BoFile)) -> bool {
        self.edit_unlocked(false, |f, _| change(f))
    }

    fn edit_unlocked(&mut self, structure: bool, change: impl FnOnce(&mut BoFile, &mut Option<usize>)) -> bool {
        let Some(d) = self.docs.get_mut(self.active) else { return false };
        let Some(file) = d.file.as_mut() else { return false };
        let before = Snapshot { file: file.clone(), selected: d.selected };
        change(file, &mut d.selected);
        let mut broke = None;
        if structure {
            file.recompute_supply();
            // Never blocked: a broken rule is told, and shown on the step.
            broke = new_tech_problem(&before.file, file);
        }
        if *file == before.file && d.selected == before.selected {
            return false;
        }
        if *file != before.file {
            // Saved from a replay: from the first change on, the file says it
            // no longer holds the game's original values (Undo brings it back).
            if file.origin == bo::Origin::Replay {
                file.origin = bo::Origin::Edited;
            }
            d.undo.push(before);
            if d.undo.len() > MAX_UNDO {
                d.undo.remove(0);
            }
            d.redo.clear();
            d.dirty = true;
        }
        if let Some(why) = broke {
            self.set_notice(why);
        }
        self.refresh_doc();
        self.relayout();
        true
    }

    /// [`Self::edit`] on the steps of the player being edited.
    /// With a variation open and its column chosen, the change is made on the
    /// variation's whole line; the steps it shares with its line are not
    /// changed from there.
    pub fn edit_side(&mut self, structure: bool, change: impl FnOnce(&mut BoFile, &mut Option<usize>)) -> bool {
        let (side, variation) = self.doc().map_or((0, None), |d| (d.side, d.variation.clone()));
        if let (1, Some(id)) = (side, variation) {
            let mut kept = true;
            let done = self.edit(structure, |f, sel| {
                let Some(mut view) = f.variation_view(&id) else { return };
                let before = *sel;
                change(&mut view, sel);
                kept = f.set_variation_line(&id, view.steps);
                if !kept {
                    *sel = before;
                }
            });
            if !kept {
                self.set_notice(s::tr().var_shared_steps.to_owned());
            }
            return done;
        }
        self.edit(structure, move |f, sel| change(f.side_mut(side), sel))
    }

    /// Rebuilds what the viewer shows of the active build order.
    pub fn refresh_doc(&mut self) {
        let (lib, copy) = (&self.library, &self.editor.db_copy);
        let lookup = |id: &str| lib.dbs.iter().chain(copy.iter()).find_map(|db| db.get(id)).map(|e| e.bo.clone());
        let Some(d) = self.docs.get_mut(self.active) else { return };
        let Some(file) = &d.file else { return };
        if d.variation.as_deref().is_some_and(|id| file.variation(id).is_none()) {
            d.variation = None;
        }
        d.bo = file.to_build_order_with(d.variation.as_deref(), &lookup, s::tr().var_word);
        d.ordinals = layout::ordinals(&d.bo);
        d.heading = Some(crate::app::bo_heading(file, &d.bo, &d.file_name));
        if d.side >= d.bo.players.len().max(1) {
            d.side = 0;
        }
        let len = edited_side(d).map_or(0, |v| v.steps.len());
        if d.selected.is_some_and(|i| i >= len) {
            d.selected = None;
        }
        self.set_title();
    }

    /// Works out the step times again from the game's costs and times (a
    /// build order written by hand; a replay's times are the game's own).
    pub fn retime(&mut self) {
        let Some(f) = self.bo_doc().and_then(|d| d.file.as_ref()) else { return };
        if !f.replay.is_empty() {
            self.set_notice(s::tr().retime_replay.to_owned());
            return;
        }
        let n = f.steps.len() + f.variations.iter().map(|v| v.steps.len()).sum::<usize>();
        self.edit(false, |file, _| file.retime());
        self.refresh_doc();
        self.relayout();
        self.set_notice(crate::i18n::fill(s::tr().retimed, &[&n]));
    }

    /// Adds a variation that leaves the main line after the selected step (or
    /// at the end) and opens it beside the main line.
    pub fn variation_add(&mut self) {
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
    pub fn variation_branch(&mut self) {
        let Some(d) = self.bo_doc() else { return };
        let (Some(id), Some(i)) = (d.variation.clone(), d.selected) else { return };
        let mut ok = true;
        self.edit(false, |f, _| ok = f.move_branch(&id, i + 2).is_ok());
        if !ok {
            self.set_notice(s::tr().var_bad_step.to_owned());
        }
    }

    /// The open variation becomes the main line; the old main line, a variation.
    pub fn variation_promote(&mut self) {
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
    pub fn variation_delete(&mut self) {
        let Some(id) = self.bo_doc().and_then(|d| d.variation.clone()) else { return };
        let mut n = 0;
        self.edit(false, |f, _| n = f.delete_variation(&id).unwrap_or(0));
        self.show_variation(None);
        self.set_notice(crate::i18n::fill(s::tr().var_deleted, &[&n]));
    }

    /// Undoes the last change of the active build order.
    pub fn undo(&mut self) {
        self.history(true);
    }

    /// Redoes the last undone change.
    pub fn redo(&mut self) {
        self.history(false);
    }

    fn history(&mut self, undo: bool) {
        self.editor.end();
        let Some(d) = self.docs.get_mut(self.active) else { return };
        let Some(file) = d.file.as_mut() else { return };
        let Some(snap) = (if undo { d.undo.pop() } else { d.redo.pop() }) else { return };
        let current = Snapshot { file: std::mem::replace(file, snap.file), selected: d.selected };
        d.selected = snap.selected;
        if undo {
            d.redo.push(current)
        } else {
            d.undo.push(current)
        }
        d.dirty = true;
        self.refresh_doc();
        self.relayout();
    }

    /// Selects a step of the active build order (or none).
    pub fn select_step(&mut self, step: Option<usize>) {
        self.commit_field();
        if let Some(d) = self.docs.get_mut(self.active)
            && d.selected != step
        {
            d.selected = step;
            self.layout_editor();
            self.invalidate();
        }
    }

    /// Adds an item as a step after the selected one (or at the end), and
    /// selects it.
    pub fn add_step(&mut self, item: Item) {
        self.add_step_at(item, None);
    }

    /// Adds an item as a step at a frame (`None`: after the selected step).
    pub fn add_step_at(&mut self, item: Item, frame: Option<u32>) {
        self.commit_field();
        self.edit_side(true, |f, sel| {
            let frame = frame.unwrap_or_else(|| Self::insert_frame(f, *sel));
            let step = Step::new(frame, item, next_level(f, item));
            *sel = Some(f.insert_step(step));
        });
        // A step of a hidden kind (workers are hidden at first) shows up.
        let worker = self
            .bo_doc()
            .map_or(0, |d| replay::data::worker(d.bo.players.get(d.side).map_or(d.bo.players[0].player.race, |p| p.player.race)));
        let o = &mut self.options;
        let shown = match item {
            Item::Unit(id) if id == worker => &mut o.workers,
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
    pub fn delete_step(&mut self) {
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
    pub fn move_blocked(&self, i: usize, frame: u32) -> Option<String> {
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
    pub fn drop_step(&mut self, i: usize, frame: u32) {
        self.edit_side(true, |f, sel| {
            if i < f.steps.len() && f.steps[i].frame != frame {
                *sel = Some(f.move_step(i, frame));
            }
        });
    }

    /// Copies the selected step right after it.
    pub fn duplicate_step(&mut self) {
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
    fn scroll_to_selected(&mut self) {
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
    fn move_selected(&mut self, frame: u32) {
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
                .map(|&(item, level, at, d)| format!("{} {} (+{d} frames, {})", bo::item_name(item, level), bo::clock(at), secs(d)))
                .collect();
            let more = if pushed.len() > 5 { ", …" } else { "" };
            self.set_notice(crate::i18n::fill(s::tr().rules_pushed, &[&pushed.len(), &format!("{}{more}", list.join(", "))]));
        }
    }

    /// Keeps the text of the field being edited. Returns false when it
    /// cannot be kept (a time that does not read): the field stays open.
    pub fn commit_field(&mut self) -> bool {
        let Some(field) = self.editor.focus else { return true };
        let text = self.editor.text.trim().to_owned();
        if field == Field::Frame {
            let Some(frame) = text.parse::<u32>().ok() else {
                self.editor.invalid = true;
                self.set_notice(s::tr().editor_bad_frame.to_owned());
                return false;
            };
            self.editor.end();
            // The time field follows: it is worked out from the frame.
            let unchanged = self
                .bo_doc()
                .and_then(|d| Some((edited_side(d)?, d.selected?)))
                .is_some_and(|(f, i)| f.steps.get(i).is_some_and(|st| st.frame == frame));
            if !unchanged {
                self.move_selected(frame);
            }
            return true;
        }
        if field == Field::Time {
            let Some(frame) = bo::parse_clock(&text) else {
                self.editor.invalid = true;
                self.set_notice(s::tr().editor_bad_time.to_owned());
                return false;
            };
            self.editor.end();
            // The time shown is rounded to the second: an untouched field
            // keeps the exact frame.
            let unchanged = self
                .bo_doc()
                .and_then(|d| Some((edited_side(d)?, d.selected?)))
                .is_some_and(|(f, i)| f.steps.get(i).is_some_and(|st| bo::clock(st.frame) == text));
            if !unchanged {
                self.move_selected(frame);
            }
            return true;
        }
        if field == Field::Supply {
            let current = self.bo_doc().and_then(|d| Some(edited_side(d)?.steps.get(d.selected?)?.clone()));
            let Some(st) = current else {
                self.editor.end();
                return true;
            };
            // Empty: worked out from the steps again.
            let typed = if text.is_empty() {
                None
            } else {
                match bo::parse_supply(&text, st.cap_x2) {
                    Some(v) => Some(v),
                    None => {
                        self.editor.invalid = true;
                        self.set_notice(s::tr().editor_bad_supply.to_owned());
                        return false;
                    }
                }
            };
            self.editor.end();
            if typed.is_some_and(|v| v == (st.supply_x2, st.cap_x2)) {
                return true;
            }
            self.edit_side(true, |f, sel| {
                if let Some(s) = sel.and_then(|i| f.steps.get_mut(i)) {
                    match typed {
                        Some((used, cap)) => {
                            s.supply_x2 = used;
                            s.cap_x2 = cap;
                            s.manual_supply = true;
                        }
                        None => s.manual_supply = false,
                    }
                }
            });
            return true;
        }
        if let Field::Key(k) = field
            && let Some(why) = editor::key_problem(k, &text)
        {
            self.editor.invalid = true;
            self.set_notice(crate::i18n::fill(s::tr().editor_bad_key, &[&k, &why]));
            return false;
        }
        self.editor.end();
        if field == Field::Calc {
            self.editor.calc = text;
            self.invalidate();
            return true;
        }
        if field == Field::Note {
            self.edit_side(false, |f, sel| {
                if let Some(st) = sel.and_then(|i| f.steps.get_mut(i)) {
                    st.note = text;
                }
            });
            return true;
        }
        self.edit(false, |f, _| match field {
            Field::Title => f.title = text,
            Field::Matchup => f.matchup = text,
            Field::Tags => f.tags = text,
            // A note typed on one line keeps the line breaks it had if untouched.
            Field::Notes if text == f.notes.replace('\n', " ") => {}
            Field::Notes => f.notes = text,
            Field::Key(k) => {
                let values: Vec<&str> =
                    if editor::key_single(k) { vec![text.as_str()] } else { text.split(editor::key_separator(k)).map(str::trim).collect() };
                let values: Vec<&str> = values.into_iter().filter(|v| !v.is_empty()).collect();
                f.set_values(k, &values);
            }
            Field::Time | Field::Frame | Field::Supply | Field::Note | Field::Calc => {}
        });
        true
    }

    /// Starts editing a field of the panel.
    fn begin_field(&mut self, field: Field) {
        let Some(d) = self.bo_doc() else { return };
        let f = d.file.as_ref().expect("bo doc");
        let text = if field == Field::Calc {
            self.editor.calc.clone()
        } else {
            editor::value(f, &edited_side(d).expect("bo doc"), d.selected, field)
        };
        self.editor.begin(field, text);
        if matches!(field, Field::Key(k) if editor::key_choices(k).is_some()) {
            self.editor.update_suggestions("");
            self.layout_editor();
        }
        if matches!(field, Field::Key("id" | "counters" | "counters-soft" | "main-vs")) {
            self.load_db_copy();
            self.editor.candidates = self
                .library
                .dbs
                .iter()
                .chain(self.editor.db_copy.as_ref())
                .flat_map(|db| db.entries.iter())
                .map(|e| buildorder::suggest::Candidate { id: e.id.clone(), title: e.bo.title.clone(), aliases: e.aliases() })
                .collect();
        }
        self.invalidate();
    }

    /// A click in the editor panel.
    pub fn editor_click(&mut self, h: Hit, x: f32, shift: bool) -> Option<Deferred> {
        match h {
            // A second click on an open list closes it.
            Hit::Field(Field::Key(k)) if self.editor.focus == Some(Field::Key(k)) && editor::key_choices(k).is_some() => {
                self.editor.end();
                self.layout_editor();
            }
            Hit::Field(field) if self.editor.focus == Some(field) => {
                if let Some(b) = editor::field_rect(&self.editor_rects, field) {
                    self.editor.click(&self.gfx, b, x, shift);
                }
            }
            Hit::Field(field) => {
                if self.commit_field() {
                    self.begin_field(field);
                    if let Some(b) = editor::field_rect(&self.editor_rects, field) {
                        self.editor.click(&self.gfx, b, x, false);
                    }
                }
            }
            Hit::Group(g) => {
                self.commit_field();
                self.editor.group = g;
                self.layout_editor();
            }
            Hit::Item(item) => self.palette_click(item),
            Hit::Side(i) => {
                self.commit_field();
                if let Some(d) = self.docs.get_mut(self.active)
                    && d.side != i
                {
                    d.side = i;
                    d.selected = None;
                }
                self.layout_editor();
                self.relayout();
            }
            Hit::AddOpponent => self.open_players_dialog(true, None),
            Hit::PlayerColor(i) => self.open_color_dialog(i),
            Hit::Delete => self.delete_step(),
            Hit::Duplicate => self.duplicate_step(),
            Hit::Tab(tab) => {
                self.commit_field();
                self.editor.tab = tab;
                self.editor.scroll = 0.0;
                self.layout_editor();
            }
            Hit::EditHelp => self.edit_help(),
            Hit::Suggest(i) => {
                let choice = matches!(self.editor.focus, Some(Field::Key(k)) if editor::key_choices(k).is_some());
                self.editor.accept_suggestion(i);
                if choice {
                    self.commit_field();
                }
                self.layout_editor();
            }
            Hit::Scrollbar => {
                if let Some(th) = self.editor_rects.thumb {
                    let y = self.mouse.1;
                    if y >= th.top && y <= th.bottom {
                        self.start_drag(crate::app::Drag::EditorThumb(y, self.editor.scroll));
                    } else if let Some(r) = self.shell.editor {
                        let page = (r.bottom - r.top) * 0.9;
                        self.editor.scroll = (self.editor.scroll + if y < th.top { -page } else { page }).max(0.0);
                        self.layout_editor();
                    }
                }
            }
            Hit::Panel => {
                self.commit_field();
            }
        }
        self.invalidate();
        None
    }

    /// A key while a field of the editor is being edited. Returns `None`
    /// when the key is not the field's, so the window handles it.
    pub fn editor_key(&mut self, key: VIRTUAL_KEY, ctrl: bool, shift: bool) -> Option<Option<Deferred>> {
        let field = self.editor.focus?;
        if !self.editor.suggestions.is_empty() {
            let n = self.editor.suggestions.len();
            match key {
                VK_DOWN => self.editor.pick = (self.editor.pick + 1) % n,
                VK_UP => self.editor.pick = (self.editor.pick + n - 1) % n,
                VK_RETURN | VK_TAB => {
                    let choice = matches!(field, Field::Key(k) if editor::key_choices(k).is_some());
                    self.editor.accept_suggestion(self.editor.pick);
                    if choice {
                        self.commit_field();
                    }
                    self.layout_editor();
                }
                VK_ESCAPE => {
                    if matches!(field, Field::Key(k) if editor::key_choices(k).is_some()) {
                        self.editor.end();
                    }
                    self.editor.suggestions.clear();
                    self.layout_editor();
                }
                _ => return self.editor_key_plain(field, key, ctrl, shift),
            }
            self.invalidate();
            return Some(None);
        }
        self.editor_key_plain(field, key, ctrl, shift)
    }

    fn editor_key_plain(&mut self, field: Field, key: VIRTUAL_KEY, ctrl: bool, shift: bool) -> Option<Option<Deferred>> {
        if field == Field::Key("id")
            && matches!(key, VK_RETURN | VK_TAB)
            && let Some(ask) = self.rename_request()
        {
            return Some(Some(ask));
        }
        match self.editor.on_key(key, ctrl, shift) {
            KeyResult::Ignored => return None,
            KeyResult::Handled => self.refresh_suggestions(),
            KeyResult::Commit => {
                self.commit_field();
            }
            KeyResult::Cancel => self.editor.end(),
            KeyResult::Next => {
                let has_step = self.doc().is_some_and(|d| d.selected.is_some());
                if self.commit_field()
                    && let Some(next) = editor::next_field(field, has_step)
                {
                    self.begin_field(next);
                }
            }
        }
        self.invalidate();
        Some(None)
    }

    /// A character typed into the field being edited.
    pub fn on_char(&mut self, c: char) {
        if let Some(d) = &mut self.dialog {
            d.on_char(c);
            self.invalidate();
            return;
        }
        if self.search_char(c) {
            return;
        }
        if self.editor.focus.is_some() {
            self.editor.on_char(c);
            self.refresh_suggestions();
            self.invalidate();
        }
    }

    /// Suggestions for what the field holds now, and the panel laid out for them.
    fn refresh_suggestions(&mut self) {
        let before = self.editor.suggestions.len();
        let own = self.bo_doc().and_then(|d| d.file.as_ref()).and_then(|f| f.values("id").next()).unwrap_or_default();
        self.editor.update_suggestions(&own);
        if before != 0 || !self.editor.suggestions.is_empty() {
            self.layout_editor();
        }
    }

    /// Saves the active document: a build order to its own file, or asks
    /// where (a new one, or a replay's player).
    pub fn save(&mut self) -> Option<Deferred> {
        if !self.commit_field() {
            return None;
        }
        let d = self.doc()?;
        if d.kind == Kind::BuildOrder && !d.path.as_os_str().is_empty() && !crate::services::library::in_official(&d.path) {
            let path = d.path.clone();
            self.save_bo(0, &path);
            return None;
        }
        self.open_save_dialog(None);
        None
    }

    /// Closes a tab, asking first if its build order has unsaved changes.
    pub fn request_close(&mut self, i: usize) -> Option<Deferred> {
        if i == self.active && !self.commit_field() {
            return None;
        }
        if self.docs.get(i).is_some_and(|d| d.dirty) {
            return Some(Deferred::ConfirmClose(i));
        }
        self.close_tab(i);
        None
    }

    /// Indices of the documents with unsaved changes.
    pub fn dirty_docs(&self) -> Vec<usize> {
        (0..self.docs.len()).filter(|&i| self.docs[i].dirty).collect()
    }

    /// File name and Save dialog suggestion for a new build order.
    pub fn untitled_suggestion(d: &Doc) -> (PathBuf, String) {
        let title = d.file.as_ref().map_or(String::new(), |f| f.title.clone());
        let name = if title.trim().is_empty() { s::tr().untitled.to_owned() } else { title };
        (settings::build_orders_dir(), bo::file_name(&name))
    }

    /// After saving a build order under `path`: the tab takes its name.
    pub fn saved_as(&mut self, path: &Path) {
        let Some(d) = self.docs.get_mut(self.active) else { return };
        if d.kind != Kind::BuildOrder {
            return;
        }
        d.path = path.to_path_buf();
        d.file_name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        d.location = path.parent().map_or(String::new(), |p| p.display().to_string());
        d.dirty = false;
        self.refresh_doc();
    }

    /// A click on an item of the palette: added now if it can be ordered,
    /// at the first moment it can if it waits for a build, and not at all
    /// (with the reason) if a requirement is missing.
    fn palette_click(&mut self, item: Item) {
        use replay::tech::Availability;
        let Some(d) = self.bo_doc() else { return };
        let ctx = Self::palette_context(d, self.editor.group);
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
fn next_level(f: &BoFile, item: Item) -> u8 {
    match item {
        Item::Upgrade(id) if replay::data::upgrade(id).is_some_and(|d| d.max_level() > 1) => {
            let done = f.steps.iter().filter(|s| s.item == item).count() as u8;
            (done + 1).min(3)
        }
        _ => 0,
    }
}

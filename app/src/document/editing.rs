//! Editing build orders: what the editor panel, the Edit menu and the
//! viewer do to the active `.bo` document.
//!
//! Every change goes through [`App::edit`], which keeps a copy of the build
//! order for Undo, marks the document as changed and rebuilds what the
//! viewer shows.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | `steps` | Selecting, adding, moving and deleting steps |
//! | `fields` | The editor's fields |
//! | `database` | Help texts, ids and corrections in a database copy |
//! | `history` | Variations, Undo and Redo |

mod database;
mod fields;
mod history;
mod steps;
use steps::next_level;

use std::path::{Path, PathBuf};

use replay::header::Race;
use replay::ids::UnitType;

use crate::app::{App, Deferred, Doc, Focus};
use crate::settings;
use crate::strings as s;
use crate::ui::editor;
use crate::ui::explorer::Kind;
use crate::ui::layout;
use buildorder::bo::{self, BoFile};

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
pub(crate) fn secs(frames: u32) -> String {
    format!("{} s", s::decimal(f64::from(frames) * 42.0 / 1000.0, 1))
}

/// What the game's rules say about one step of a player: it starts before
/// its requirements are finished, before a building of its kind is free,
/// before a larva. Told from the step and from the step that holds it back,
/// with how many frames to move which one; the step to move is always the
/// earlier one, so moving it pushes what follows. Never blocks anything.
pub(crate) fn rule_texts(pb: &replay::build_order::PlayerBuild, i: usize) -> Vec<String> {
    use replay::tech::{self, Why};
    let t = s::tr();
    let ev = &pb.events;
    let fill = crate::i18n::fill;
    let name = |k: usize| bo::item_name(ev[k].item, ev[k].level);
    let unit = |id: UnitType| replay::data::unit(id).map_or("?", |d| d.name);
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
pub(crate) fn rule_breaks(pb: &replay::build_order::PlayerBuild) -> Vec<usize> {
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
pub(crate) struct Snapshot {
    file: BoFile,
    selected: Option<usize>,
}

/// The steps being edited in a document: the player's (0 own, 1 opponent),
/// or, with a variation open and its column chosen, the variation's whole line.
pub(crate) fn edited_side(d: &Doc) -> Option<std::borrow::Cow<'_, BoFile>> {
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
pub(crate) fn locked(d: &Doc) -> bool {
    d.bo.players.get(d.side).is_some_and(|p| p.reference)
}

/// The id of the reference line in a document's view: the opponent of the
/// variation open, or the build order the main line is played against.
pub(crate) fn reference_id(d: &Doc) -> String {
    let Some(f) = &d.file else { return String::new() };
    match d.variation.as_deref().and_then(|id| f.variation(id)) {
        Some(v) => v.opponent_id.clone(),
        None => f.values("main-vs").next().unwrap_or_default(),
    }
}

/// The build order corrections are suggested for.
pub(crate) struct SuggestTarget {
    /// The database copy it is in.
    pub root: std::path::PathBuf,
    /// Its id.
    pub id: String,
    /// The line being edited: a variation id, or "" for the main line.
    pub line: String,
}

/// What a key did to the field being edited.
pub(crate) enum FieldKey {
    /// The key is not the field's: the window handles it.
    NotMine,
    /// The field used the key.
    Used,
    /// The field used the key and asks for something more.
    Then(Deferred),
}

impl App {
    /// The active document, if it is a build order the editor applies to.
    pub(crate) fn bo_doc(&self) -> Option<&Doc> {
        self.doc().filter(|d| d.file.is_some())
    }

    /// The editor panel is shown: for a build order, and for a replay (to
    /// say why it is not edited).
    pub(crate) fn editor_shown(&self) -> bool {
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

    /// Lays out the editor panel again (after a change of size, document,
    /// selection or palette group).
    pub(crate) fn layout_editor(&mut self) {
        if self.bo_doc().is_some() {
            self.load_db_copy();
            self.editor.weak_vs = self.weak_vs();
            if self.editor.tab == editor::Tab::Help {
                self.load_help();
            }
        }
        self.editor_rects = match (self.shell.editor, self.docs.get(self.active)) {
            (Some(r), Some(d)) if d.file.is_some() && locked(d) => {
                editor::layout_locked(r, &reference_id(d), &Self::palette_context(d, self.editor.group, &self.numbers))
            }
            (Some(r), Some(d)) if self.editor.tab == editor::Tab::Map && self.plan(d).is_some() => {
                let mut rects = editor::layout_plan(r, &self.editor, self.plan(d).expect("checked"));
                // Keep the scroll inside the content.
                let max = (rects.content_h - (r.bottom - r.top)).max(0.0);
                if self.editor.scroll > max {
                    self.editor.scroll = max;
                    rects = editor::layout_plan(r, &self.editor, self.plan(d).expect("checked"));
                }
                rects
            }
            (Some(r), Some(d)) if d.file.is_some() => {
                let f = d.file.as_ref().expect("checked");
                let warnings = Self::step_warnings(d);
                let ctx = Self::palette_context(d, self.editor.group, &self.numbers);
                let mut rects = editor::layout(r, f, &edited_side(d).expect("bo doc"), d.selected, &self.editor, &warnings, &ctx);
                // Keep the scroll inside the content.
                let max = (rects.content_h - (r.bottom - r.top)).max(0.0);
                if self.editor.scroll > max {
                    self.editor.scroll = max;
                    rects = editor::layout(r, f, &edited_side(d).expect("bo doc"), d.selected, &self.editor, &warnings, &ctx);
                }
                rects
            }
            (Some(r), Some(d)) => {
                let lines = || editor::map_lines(d.map.as_ref(), &d.bo);
                let minimap = || Some(editor::Minimap::new(d.overview.as_deref()?, d.map.as_ref(), &d.bo));
                let mut rects = editor::layout_replay(r, self.editor.scroll, lines(), minimap());
                // Keep the scroll inside the content.
                let max = (rects.content_h - (r.bottom - r.top)).max(0.0);
                if self.editor.scroll > max {
                    self.editor.scroll = max;
                    rects = editor::layout_replay(r, self.editor.scroll, lines(), minimap());
                }
                rects
            }
            _ => editor::Rects::default(),
        };
    }

    /// The build order being edited on the map chosen.
    fn plan(&self, d: &Doc) -> Option<editor::Plan> {
        let side = edited_side(d)?;
        let view = self.editor.map.view(d.file.as_ref()?)?;
        Some(editor::Plan::new(view, &side, d.bo.players.get(d.side)?, crate::ui::view::pcolor(&d.bo, d.side)))
    }

    /// What the palette needs: the moment a new step would get, whether each
    /// item can be ordered then, the players and their colours.
    fn palette_context(d: &Doc, group: editor::Group, numbers: &[Vec<u32>]) -> editor::PaletteContext {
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
                    let label = crate::ui::view::PlayerLabel { name, race: p.player.race, color: crate::ui::view::pcolor(&d.bo, i) };
                    crate::ui::editor::SidePlayer { label, reference: p.reference }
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
            numbers: numbers.get(d.side).cloned().unwrap_or_default(),
            tint: crate::ui::view::pcolor(&d.bo, d.side.min(d.bo.players.len().saturating_sub(1))),
            worker: Some(replay::data::worker(race)),
        }
    }

    /// Starts a new, empty build order for a race, in a tab of its own.
    pub(crate) fn new_bo(&mut self, race: Race) {
        let mut file = BoFile::default();
        file.race = Some(race);
        file.matchup = format!("{}vX", race.letter());
        let bo = file.to_build_order();
        let file_name = format!("{}.{}", s::tr().untitled, bo::EXTENSION);
        self.commit_field();
        self.save_view_state();
        let ordinals = layout::ordinals(&bo);
        self.close_cards();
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
    pub(crate) fn edit(&mut self, structure: bool, change: impl FnOnce(&mut BoFile, &mut Option<usize>)) -> bool {
        if self.doc().is_some_and(locked) {
            self.set_notice(s::tr().ref_locked.into());
            self.invalidate();
            return false;
        }
        self.edit_unlocked(structure, change)
    }

    /// A change to the file's header (a colour), allowed with a reference
    /// line chosen: it does not touch that line's steps.
    pub(crate) fn edit_whole(&mut self, change: impl FnOnce(&mut BoFile)) -> bool {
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
    pub(crate) fn edit_side(&mut self, structure: bool, change: impl FnOnce(&mut BoFile, &mut Option<usize>)) -> bool {
        let (side, variation) = self.doc().map_or((0, None), |d| (d.side, d.variation.clone()));
        if let (1, Some(id)) = (side, variation) {
            let mut kept = true;
            let done = self.edit(structure, |f, sel| {
                let Some(mut view) = f.variation_view(&id) else { return };
                let before = *sel;
                change(&mut view, sel);
                kept = f.set_variation_line(&id, &view.steps);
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
    pub(crate) fn refresh_doc(&mut self) {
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
    pub(crate) fn retime(&mut self) {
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

    /// Saves the active document: a build order to its own file, or asks
    /// where (a new one, or a replay's player).
    pub(crate) fn save(&mut self) -> Option<Deferred> {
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
    pub(crate) fn request_close(&mut self, i: usize) -> Option<Deferred> {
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
    pub(crate) fn dirty_docs(&self) -> Vec<usize> {
        (0..self.docs.len()).filter(|&i| self.docs[i].dirty).collect()
    }

    /// File name and Save dialog suggestion for a new build order.
    pub(crate) fn untitled_suggestion(d: &Doc) -> (PathBuf, String) {
        let title = d.file.as_ref().map_or(String::new(), |f| f.title.clone());
        let name = if title.trim().is_empty() { s::tr().untitled.to_owned() } else { title };
        (settings::build_orders_dir(), bo::file_name(&name))
    }

    /// After saving a build order under `path`: the tab takes its name.
    pub(crate) fn saved_as(&mut self, path: &Path) {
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
}

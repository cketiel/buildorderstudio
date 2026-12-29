//! Saving build orders and starting new ones, through the dialogs drawn in
//! the window (see `dialog`): what to save from a replay (a player or both),
//! where (a folder of the PC, a folder of the open study, the user's
//! database) and under which name; and the players of a new build order, or
//! the opponent added to one.

use std::path::{Path, PathBuf};

use replay::header::Race;

use crate::app::{Answer, App, Deferred, Doc, Focus};
use crate::document::{places, scene};
use crate::settings::{self, Panel};
use crate::strings as s;
use crate::ui::dialog::{By, ColorForm, Dest, Dialog, Form, Outcome, PlayerSpec, PlayersForm, RangeForm, SaveForm, What};
use crate::ui::explorer::Kind;
use crate::ui::view::PlayerLabel;
use buildorder::bo::{self, BoFile};

impl App {
    /// Lays out the open dialog for the window size.
    pub(crate) fn layout_dialog(&mut self) {
        let (w, h) = self.logical_size();
        if let Some(d) = &mut self.dialog {
            d.layout(w, h);
        }
    }

    pub(crate) fn show_dialog(&mut self, form: Form) {
        self.commit_field();
        self.search_focused = false;
        self.dialog = Some(Dialog::new(form));
        self.dialog_hover = None;
        self.layout_dialog();
        self.invalidate();
    }

    /// Opens the Save dialog for the active document. `folder` preselects a
    /// folder of the open study.
    pub(crate) fn open_save_dialog(&mut self, folder: Option<String>) {
        let Some(d) = self.doc() else { return };
        let map = &d.bo.header.map_name;
        let (players, suggestions, name, matchup) = match &d.file {
            None => {
                let players: Vec<PlayerLabel> = (0..d.bo.players.len()).map(|i| PlayerLabel::of(&d.bo, i)).collect();
                let mut sug: Vec<String> = players.iter().map(|p| bo::default_name(&p.name, map)).collect();
                if players.len() == 2 {
                    sug.push(bo::default_name(&format!("{} vs {}", players[0].name.trim(), players[1].name.trim()), map));
                }
                let matchup = BoFile::from_replay(&d.bo, 0, "").matchup;
                let name = sug.first().cloned().unwrap_or_default();
                (players, sug, name, matchup)
            }
            Some(f) => {
                let stem = Path::new(&d.file_name).file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
                let name = if d.path.as_os_str().is_empty() && !f.title.trim().is_empty() { f.title.clone() } else { stem };
                (Vec::new(), vec![name.clone()], name, f.matchup.clone())
            }
        };
        let folders = self.library.study_folders();
        let study = self.library.study.as_ref().map(|o| o.study.title.clone());
        let chosen = folder.is_some();
        let wanted = folder.or_else(|| self.library.folder_for(&matchup));
        let index = wanted.and_then(|w| folders.iter().position(|f| *f == w)).unwrap_or(0);
        let dest = if chosen && study.is_some() { Dest::Study } else { Dest::Pc };
        let form = SaveForm {
            players,
            what: What::Player(0),
            dest,
            study,
            folders,
            folder: index,
            name,
            suggestions,
            name_edited: false,
            matchup,
        };
        self.show_dialog(Form::Save(form));
    }

    /// Opens the players dialog: for a new build order (into a folder of the
    /// open study, if given), or to add the opponent to the active one.
    pub(crate) fn open_players_dialog(&mut self, adding: bool, folder: Option<String>) {
        let form = if adding {
            let Some(f) = self.bo_doc().and_then(|d| d.file.as_ref()) else { return };
            let me = f.race();
            let color = f.color.unwrap_or(0);
            let other = match me {
                Race::Protoss => Race::Zerg,
                Race::Zerg => Race::Terran,
                _ => Race::Protoss,
            };
            let mine = PlayerSpec { name: f.player.clone(), race: me, color, auto: false };
            let theirs = PlayerSpec::new(other, u32::from(color != 1));
            PlayersForm { adding: true, two: true, p: [mine, theirs], folder: None }
        } else {
            let race = self.library.study.as_ref().and_then(|o| o.study.race).unwrap_or(Race::Protoss);
            // Into a matchup folder ("PvZ"): the opponent's race comes from it.
            let other = folder
                .as_deref()
                .and_then(|f| f.split_once('v'))
                .and_then(|(_, o)| bo::race_from_name(o))
                .unwrap_or(if race == Race::Zerg { Race::Protoss } else { Race::Zerg });
            PlayersForm { adding: false, two: false, p: [PlayerSpec::new(race, 0), PlayerSpec::new(other, 1)], folder }
        };
        self.show_dialog(Form::Players(form));
    }

    /// Opens the dialog to choose a player's colour.
    pub(crate) fn open_color_dialog(&mut self, i: usize) {
        let Some(d) = self.doc() else { return };
        let Some(pb) = d.bo.players.get(i) else { return };
        let name = if pb.player.name.trim().is_empty() { bo::generic_player(pb.player.race) } else { pb.player.name.clone() };
        let form = ColorForm { player: i, name, race: pb.player.race, color: pb.player.color.unwrap_or(0) };
        self.show_dialog(Form::Color(form));
    }

    /// Gives a player of the viewer a colour of the game. In a build order it
    /// is kept in the file (a reference line's in `reference-color`); a
    /// replay's only changes on screen.
    pub(crate) fn set_player_color(&mut self, i: usize, color: u32) {
        let Some(d) = self.docs.get(self.active) else { return };
        let Some(pb) = d.bo.players.get(i) else { return };
        if d.file.is_none() {
            if let Some(d) = self.docs.get_mut(self.active) {
                d.bo.players[i].player.color = Some(color);
                if let Some(h) = d.bo.header.players.get_mut(i) {
                    h.color = Some(color);
                }
            }
            self.relayout();
            self.invalidate();
            return;
        }
        let reference = pb.reference;
        let variation = d.variation.is_some();
        // The file's own colours, not a variation's view of them.
        let changed = self.edit_whole(|file| {
            if reference {
                file.set_values("reference-color", &[bo::color_name(color)]);
            } else if variation {
                file.color = Some(color);
            } else {
                file.side_mut(i).color = Some(color);
            }
        });
        if changed {
            self.layout_editor();
        }
    }

    /// Opens the dialog to choose how far the view goes (up to a time or the
    /// first steps) or, for `print`, also whose build order is printed.
    pub(crate) fn open_range_dialog(&mut self, print: bool) {
        let Some(d) = self.doc() else { return };
        let o = &self.options;
        let bo = &d.bo;
        let players: Vec<PlayerLabel> = (0..bo.players.len()).map(|i| PlayerLabel::of(bo, i)).collect();
        // Frames of the steps each player shows, without the limits.
        let free = crate::ui::layout::Options { time_limit: 0, step_limit: 0, ..*o };
        let frames = bo
            .players
            .iter()
            .map(|pb| {
                let cards = free.cards_of(&pb.events, replay::data::worker(pb.player.race));
                pb.events.iter().zip(&cards).filter(|(_, c)| **c > 0).map(|(e, _)| e.frame).collect()
            })
            .collect();
        let visible: Vec<usize> = (0..players.len()).filter(|&i| o.visible.get(i).copied().unwrap_or(true)).collect();
        let what = if visible.len() == 1 && players.len() > 1 { What::Player(visible[0]) } else { What::Both };
        let (by, time, steps) = match (o.time_limit, o.step_limit) {
            (t, _) if t > 0 => (By::Time, t, 20),
            (_, n) if n > 0 => (By::Steps, 300, n),
            _ => (By::End, 300, 20),
        };
        // Only the chosen players count when the dialog is for the viewer.
        let what = if print { what } else { What::Both };
        // The main line of a file with variations: whether to print them.
        let variations = (print && d.variation.is_none() && d.file.as_ref().is_some_and(|f| !f.variations.is_empty())).then_some(true);
        let mut form = RangeForm { print, players, what, variations, by, time, steps, frames };
        if !print {
            for (i, f) in form.frames.iter_mut().enumerate() {
                if !visible.contains(&i) {
                    f.clear();
                }
            }
        }
        self.show_dialog(Form::Range(form));
    }

    fn finish_range(&mut self, f: &RangeForm) {
        let mut o = self.options;
        (o.time_limit, o.step_limit) = match f.by {
            By::End => (0, 0),
            By::Time => (f.time, 0),
            By::Steps => (0, f.steps),
        };
        if f.print {
            if let What::Player(k) = f.what {
                o.visible = [false; 8];
                o.visible[k] = true;
            } else {
                o.visible = [true; 8];
            }
            self.print_doc(&o, f.variations.unwrap_or(false));
        } else {
            self.options = o;
            self.relayout();
        }
    }

    /// A click while a dialog is open (everything else waits).
    pub(crate) fn dialog_mouse_down(&mut self, x: f32, y: f32) -> Option<Deferred> {
        let dlg = self.dialog.as_mut()?;
        let outcome = match dlg.hit(x, y) {
            Some(h) => dlg.click(&self.gfx, h, x),
            None => Outcome::None,
        };
        self.layout_dialog();
        self.invalidate();
        self.dialog_outcome(outcome)
    }

    pub(crate) fn dialog_key(&mut self, key: u16, ctrl: bool, shift: bool) -> Option<Deferred> {
        let dlg = self.dialog.as_mut()?;
        let outcome = dlg.key(&self.gfx, windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY(key), ctrl, shift);
        self.invalidate();
        self.dialog_outcome(outcome)
    }

    pub(crate) fn dialog_mouse_move(&mut self, x: f32, y: f32) {
        let hover = self.dialog.as_ref().and_then(|d| d.hit(x, y));
        if hover != self.dialog_hover {
            self.dialog_hover = hover;
            self.invalidate();
        }
    }

    fn dialog_outcome(&mut self, outcome: Outcome) -> Option<Deferred> {
        match outcome {
            Outcome::None => None,
            Outcome::Cancel | Outcome::No => {
                let dlg = self.dialog.take()?;
                if matches!(dlg.form, Form::Confirm(_)) {
                    self.confirm = Some(if outcome == Outcome::No { Answer::No } else { Answer::Cancel });
                }
                self.invalidate();
                None
            }
            Outcome::Ok => {
                let dlg = self.dialog.take()?;
                self.invalidate();
                match dlg.form {
                    Form::Save(f) => self.finish_save(&f),
                    Form::Players(f) => {
                        self.finish_players(f);
                        None
                    }
                    Form::Range(f) => {
                        self.finish_range(&f);
                        None
                    }
                    Form::Color(f) => {
                        self.set_player_color(f.player, f.color);
                        None
                    }
                    Form::About | Form::Shortcuts => None,
                    Form::Confirm(_) => {
                        self.confirm = Some(Answer::Yes);
                        None
                    }
                }
            }
        }
    }

    /// The build order the Save dialog's choice stands for.
    fn file_to_save(&self, what: What) -> Option<BoFile> {
        let d = self.doc()?;
        if let Some(f) = &d.file {
            return Some(f.clone());
        }
        Some(match what {
            What::Player(i) if i < d.bo.players.len() => {
                let mut file = BoFile::from_replay(&d.bo, i, &d.file_name);
                places::fill(&mut file, &d.bo, i, d.map.as_ref());
                keep_positions(&mut file, d, i, None);
                file
            }
            What::Both if d.bo.players.len() == 2 => {
                let mut file = BoFile::from_replay_both(&d.bo, 0, 1, &d.file_name);
                places::fill(&mut file, &d.bo, 0, d.map.as_ref());
                places::fill(file.opponent_mut(), &d.bo, 1, d.map.as_ref());
                keep_positions(&mut file, d, 0, Some(1));
                file
            }
            _ => return None,
        })
    }

    fn finish_save(&mut self, f: &SaveForm) -> Option<Deferred> {
        let mut file = self.file_to_save(f.what)?;
        let name = f.name.trim().to_owned();
        if file.title.trim().is_empty() && !name.is_empty() {
            file.title.clone_from(&name);
        }
        match f.dest {
            Dest::Pc => {
                let folder = self.save_suggestion(0).map_or_else(settings::build_orders_dir, |(dir, _)| dir);
                self.pending_save = Some(file);
                Some(Deferred::SaveFileDialog(folder, bo::file_name(&name)))
            }
            Dest::Study => {
                let folder = f.folders.get(f.folder).cloned().unwrap_or_default();
                match self.library.add_new_to_study(&folder, &name, &file.to_text()) {
                    Ok(path) => {
                        let shown = if folder.is_empty() { file_name(&path) } else { format!("{folder} › {}", file_name(&path)) };
                        self.after_saved(&path);
                        self.set_notice(s::saved_in_study(&shown));
                        self.show_panel(Panel::Study);
                        self.after_list_change();
                    }
                    Err(e) => self.set_notice(e.to_string()),
                }
                None
            }
            Dest::Mine => {
                match self.library.add_to_my_database(&file) {
                    Ok(id) => {
                        let mine = settings::my_database_dir();
                        let path = self
                            .library
                            .dbs
                            .iter()
                            .flat_map(|db| db.entries.iter())
                            .find(|e| e.id == id && e.path.starts_with(&mine))
                            .map(|e| e.path.clone());
                        if let Some(p) = path {
                            self.after_saved(&p);
                        }
                        self.set_notice(s::db_added(&id));
                        self.show_panel(Panel::Database);
                        self.after_list_change();
                    }
                    Err(e) => self.set_notice(e.to_string()),
                }
                None
            }
        }
    }

    /// Writes the build order the Save dialog left waiting for a folder.
    pub(crate) fn save_pending(&mut self, path: &Path) {
        let Some(file) = self.pending_save.take() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match std::fs::write(path, file.to_text()) {
            Ok(()) => {
                self.after_saved(path);
                self.set_notice(s::saved(&file_name(path)));
            }
            Err(e) => self.set_notice(s::save_error(&file_name(path), &e)),
        }
        self.relayout();
    }

    /// After a build order was written to `path`: a `.bo` tab now stands for
    /// that file; from a replay, the new file opens in a tab of its own, ready
    /// to edit.
    fn after_saved(&mut self, path: &Path) {
        let from_replay = self.doc().is_some_and(|d| d.file.is_none());
        if from_replay {
            self.open(&path.to_string_lossy());
        } else {
            self.saved_as(path);
        }
        self.settings.add_recent(path);
        self.settings.save();
        self.explorer.set_roots(crate::app::explorer_roots(&self.settings));
        self.update_details();
        self.relayout();
    }

    fn finish_players(&mut self, f: PlayersForm) {
        let side = |p: &PlayerSpec| BoFile::new_player(&p.name, p.race, p.color);
        if f.adding {
            let o = side(&f.p[1]);
            let added = self.edit(false, |file, _| {
                file.opponent = Some(Box::new(o));
                if file.matchup.trim().is_empty() || file.matchup.ends_with("vX") {
                    file.matchup = file.races_matchup();
                }
            });
            if added && let Some(d) = self.docs.get_mut(self.active) {
                d.side = 1;
                d.selected = None;
            }
            self.layout_editor();
            self.relayout();
            return;
        }
        let mut file = side(&f.p[0]);
        if f.two {
            file.opponent = Some(Box::new(side(&f.p[1])));
        }
        file.matchup = file.races_matchup();
        if let Some(folder) = f.folder {
            let title = format!("{} {}", file.matchup, s::tr().untitled);
            file.title.clone_from(&title);
            match self.library.add_new_to_study(&folder, &title, &file.to_text()) {
                Ok(path) => {
                    self.open(&path.to_string_lossy());
                    self.settings.editor_visible = true;
                    self.show_panel(Panel::Study);
                    self.after_list_change();
                }
                Err(e) => self.set_notice(e.to_string()),
            }
            return;
        }
        self.new_bo_file(file);
    }

    /// Opens a new, unsaved build order in a tab of its own.
    pub(crate) fn new_bo_file(&mut self, file: BoFile) {
        let bo = file.to_build_order();
        let file_name = format!("{}.{}", s::tr().untitled, bo::EXTENSION);
        self.commit_field();
        self.save_view_state();
        let ordinals = crate::ui::layout::ordinals(&bo);
        self.close_cards();
        self.docs.push(Doc::new(Kind::BuildOrder, bo, Some(file), PathBuf::new(), file_name, String::new(), ordinals));
        self.active = self.docs.len() - 1;
        self.refresh_doc();
        self.load_view_state();
        self.focus = Focus::Viewer;
        self.settings.editor_visible = true;
        self.relayout();
    }
}

fn file_name(p: &Path) -> String {
    p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned())
}

/// Keeps where everything went in a build order just read from a replay, and the ground of its map.
pub(crate) fn keep_positions(file: &mut BoFile, d: &Doc, player: usize, opponent: Option<usize>) {
    if let Some(overview) = d.overview.as_deref() {
        scene::fill(file, &d.bo, overview, player, opponent);
        scene::keep_ground(overview);
    }
}

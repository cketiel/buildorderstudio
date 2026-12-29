//! Commands of the menus, the toolbar and the keyboard shortcuts.

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

use crate::platform::{credentials, launch};
use crate::settings::{self, Panel};
use crate::strings as s;
use crate::ui::layout::ViewMode;
use crate::ui::map_view::Face;
use crate::ui::menu::{self, Command, Menu};
use crate::ui::shell::SideButton;
use crate::ui::view::{self, Action, Filter};

use super::{App, Deferred, ZOOM_STEP};

/// Whether a command acts on the document of the active tab, which has to be seen then.
fn acts_on_document(c: Command) -> bool {
    use Command as C;
    matches!(
        c,
        C::Save
            | C::SaveAs
            | C::SavePlayer(_)
            | C::Print
            | C::PrintPreview
            | C::Close
            | C::View(_)
            | C::Orientation(_)
            | C::Toggle(_)
            | C::Durations
            | C::Queues
            | C::Scouting
            | C::TimeLimit(_)
            | C::Range
            | C::ZoomIn
            | C::ZoomOut
            | C::ZoomReset
            | C::Undo
            | C::Redo
            | C::DeleteStep
            | C::Editor
            | C::AddOpponent
            | C::Retime
            | C::VarAdd
            | C::VarBranch
            | C::VarPromote
            | C::VarDelete
            | C::DbAddMine
            | C::EditHelp
            | C::SuggestCorrections
            | C::ProposalExport
    )
}

impl App {
    /// Runs a toolbar action. `solo` (Ctrl held) keeps only the chosen filter
    /// or player.
    pub(crate) fn apply(&mut self, a: Action, solo: bool) {
        if self.face() == Face::Map && self.zoom_map(a) {
            return;
        }
        let o = &mut self.options;
        match a {
            Action::View(m) => o.mode = m,
            // The orientation belongs to the common view, so choosing one shows it.
            Action::Orientation(or) => {
                let changed = o.orientation != or;
                o.orientation = or;
                o.mode = ViewMode::Common;
                if changed {
                    // Positions along the timeline do not carry over to the other direction.
                    self.scroll = 0.0;
                    self.scroll_target = 0.0;
                }
            }
            Action::Durations => o.durations = !o.durations,
            Action::Menu(_)
            | Action::Save
            | Action::SaveAs
            | Action::Print
            | Action::TimeLimit
            | Action::AddOpponent
            | Action::CloseVariation => return,
            Action::Toggle(f) if solo && f != Filter::Cancelled && f != Filter::Failed => {
                o.workers = f == Filter::Workers;
                o.units = f == Filter::Units;
                o.buildings = f == Filter::Buildings;
                o.research = f == Filter::Research;
            }
            Action::Toggle(Filter::Workers) => o.workers = !o.workers,
            Action::Toggle(Filter::Units) => o.units = !o.units,
            Action::Toggle(Filter::Buildings) => o.buildings = !o.buildings,
            Action::Toggle(Filter::Research) => o.research = !o.research,
            Action::Toggle(Filter::Cancelled) => o.cancelled = !o.cancelled,
            Action::Toggle(Filter::Failed) => o.failed = !o.failed,
            Action::ZoomIn => return self.set_zoom(self.options.zoom * ZOOM_STEP, None),
            Action::ZoomOut => return self.set_zoom(self.options.zoom / ZOOM_STEP, None),
            Action::ZoomReset => return self.set_zoom(1.0, None),
            Action::Player(i) => {
                let n = self.docs.get(self.active).map_or(0, |d| d.bo.players.len().min(8));
                if i < n {
                    if solo {
                        o.visible = [false; 8];
                        o.visible[i] = true;
                    } else {
                        // At least one player always stays visible.
                        let others = (0..n).filter(|&j| j != i && o.visible[j]).count();
                        if !o.visible[i] || others > 0 {
                            o.visible[i] = !o.visible[i];
                        }
                    }
                }
            }
        }
        self.relayout();
    }

    /// Runs a command from a menu or a shortcut.
    pub(crate) fn command(&mut self, c: Command) -> Option<Deferred> {
        if c.is_planned() {
            self.set_notice(s::not_available(&menu::plain(&c.text())));
            return None;
        }
        let needs_game =
            matches!(c, Command::Save | Command::SaveAs | Command::SavePlayer(_) | Command::Print | Command::Range | Command::TimeLimit(_));
        if needs_game && self.is_map_file() {
            self.set_notice(s::tr().map_file_only.to_owned());
            return None;
        }
        if acts_on_document(c) {
            self.hide_card();
        }
        match c {
            Command::Open => return Some(Deferred::OpenDialog),
            Command::StudyNew => return Some(Deferred::Menu(Menu::StudyRace)),
            Command::StudyNewFor(r) => return Some(Deferred::StudyNewDialog(r)),
            Command::StudyOpen => return Some(Deferred::StudyOpenDialog),
            Command::StudySave => match self.library.save_study() {
                Ok(()) if self.library.study.is_some() => {
                    let name = self.study_suggestion().1;
                    self.set_notice(s::saved(&format!("{name}.bos")));
                }
                Ok(()) => self.set_notice(s::tr().study_none_open.into()),
                Err(e) => self.set_notice(e.to_string()),
            },
            Command::StudySaveAs | Command::StudyExport if self.library.study.is_none() => self.set_notice(s::tr().study_none_open.into()),
            Command::StudySaveAs => return Some(Deferred::StudySaveAsDialog),
            Command::StudyExport => return Some(Deferred::StudyExportDialog),
            Command::StudyAdd => return self.study_add(),
            Command::StudyClose => self.close_study(),
            Command::ShowStudy => self.show_panel(Panel::Study),
            Command::ShowDatabase => self.show_panel(Panel::Database),
            Command::ShowMaps => self.show_panel(Panel::Maps),
            Command::ShowPlayers => self.show_panel(Panel::Players),
            Command::DbDownload => self.db_download(),
            Command::DbAddMine => self.db_add_mine(),
            Command::DbAddToStudy => self.db_add_to_study(),
            Command::DbSuggest => self.db_suggest(),
            Command::DbOpenFolder => {
                let dir = settings::my_database_dir();
                let _ = std::fs::create_dir_all(&dir);
                launch::open_in_explorer(&dir);
            }
            Command::SaveAs => self.open_save_dialog(None),
            Command::SavePlayer(i) => return Some(Deferred::SaveDialog(i)),
            Command::Save => return self.save(),
            Command::New => self.open_players_dialog(false, None),
            Command::AddOpponent => self.open_players_dialog(true, None),
            Command::Retime => self.retime(),
            Command::VarAdd => self.variation_add(),
            Command::VarBranch => self.variation_branch(),
            Command::VarPromote => self.variation_promote(),
            Command::VarDelete => self.variation_delete(),
            Command::ProposalExport => {
                let inside = self.bo_doc().is_some_and(|d| buildorder_store::checkout::database_root(&d.path).is_some());
                if !inside {
                    self.set_notice(s::tr().proposal_save_first.to_owned());
                    return None;
                }
                return Some(Deferred::ProposalExportDialog);
            }
            Command::ProposalImport => return Some(Deferred::ProposalImportDialog),
            Command::MissingHelp => return Some(Deferred::MissingHelpDialog),
            Command::Identify => return Some(Deferred::IdentifyDialog),
            Command::SuggestCorrections => return Some(Deferred::SuggestDialog),
            Command::ProposeOfficial => return Some(Deferred::ProposeOfficial),
            Command::GitHubSignIn => return Some(Deferred::GitHubSignIn),
            Command::MyProposals => return Some(Deferred::MyProposals),
            Command::ProposeWithKey => return Some(Deferred::ProposeWithKey),
            Command::KeyForget => {
                credentials::forget(crate::services::keys::TARGET);
                self.set_notice(s::tr().key_forgotten.to_owned());
            }
            Command::GitHubSignOut => {
                crate::services::github::forget_token();
                self.set_notice(s::tr().github_signed_out.to_owned());
            }
            Command::EditHelp => self.edit_help(),
            Command::StudyAddExisting => {
                self.study_target = Some(self.study_folder_target());
                return Some(Deferred::StudyAddDialog);
            }
            Command::StudyAddNew => {
                let folder = self.study_folder_target();
                self.open_players_dialog(false, Some(folder));
            }
            Command::StudyAddReplay => {
                self.study_target = Some(self.study_folder_target());
                return Some(Deferred::StudyAddReplayDialog);
            }
            Command::NewBo(r) => self.new_bo(r),
            Command::Undo => self.undo(),
            Command::Redo => self.redo(),
            Command::DeleteStep => self.delete_step(),
            Command::Editor => {
                self.commit_field();
                self.settings.editor_visible = !self.settings.editor_visible;
                self.settings.save();
                self.relayout();
            }
            Command::ChangeFolder => return Some(Deferred::PickFolder),
            Command::Close => return self.request_close(self.active),
            Command::NewWindow => {
                if let Some(d) = self.doc() {
                    launch::open_in_new_window(&d.path);
                }
            }
            Command::Explorer => self.toggle_sidebar(),
            Command::Refresh => {
                self.library.load_databases();
                self.refresh_explorer();
                self.after_list_change();
            }
            Command::Recent(i) => {
                if let Some(p) = self.settings.recent.get(i).cloned() {
                    self.open(&p.to_string_lossy());
                }
            }
            // SAFETY: `self.hwnd` is our window.
            Command::Exit => unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM::default(), LPARAM::default());
            },
            Command::View(m) => self.apply(Action::View(m), false),
            Command::Orientation(o) => self.apply(Action::Orientation(o), false),
            Command::Toggle(f) => self.apply(Action::Toggle(f), false),
            Command::Durations => self.apply(Action::Durations, false),
            Command::Queues => {
                self.options.queues = !self.options.queues;
                self.invalidate();
            }
            Command::Scouting => {
                self.options.scouting = !self.options.scouting;
                self.invalidate();
            }
            Command::TimeLimit(i) => {
                self.options.time_limit = view::TIME_LIMITS[i];
                self.options.step_limit = 0;
                self.relayout();
            }
            Command::Range => self.open_range_dialog(false),
            Command::Print => self.open_range_dialog(true),
            Command::ZoomIn => self.apply(Action::ZoomIn, false),
            Command::ZoomOut => self.apply(Action::ZoomOut, false),
            Command::ZoomReset => self.apply(Action::ZoomReset, false),
            Command::Language(l) => self.set_language(l),
            Command::Shortcuts => self.show_dialog(crate::ui::dialog::Form::Shortcuts),
            Command::About => self.show_dialog(crate::ui::dialog::Form::About),
            Command::PrintPreview => {}
        }
        None
    }

    /// What the menus need to show checks and disabled items.
    pub(crate) fn menu_state(&self) -> menu::State {
        menu::State {
            options: self.options,
            shown: self.layout.mode,
            has_doc: self.doc().is_some(),
            is_map_file: self.is_map_file(),
            sidebar: self.settings.sidebar_visible,
            recent: self.settings.recent.clone(),
            can_undo: self.bo_doc().is_some_and(|d| !d.undo.is_empty()),
            can_redo: self.bo_doc().is_some_and(|d| !d.redo.is_empty()),
            has_step: self.bo_doc().is_some_and(|d| d.selected.is_some()),
            is_bo: self.bo_doc().is_some(),
            editor: self.settings.editor_visible,
            study: self.library.study.is_some(),
            two_players: self.bo_doc().and_then(|d| d.file.as_ref()).is_some_and(|f| f.sides() > 1),
            variation: self.bo_doc().is_some_and(|d| d.variation.is_some()),
            editable: !self.doc().is_some_and(crate::document::editing::locked),
        }
    }

    /// Bottom-left corner of the button that opens a menu (logical window pixels).
    pub(crate) fn menu_anchor(&self, m: Menu) -> (f32, f32) {
        // The player choice drops down from the File menu it belongs to.
        let m = match m {
            Menu::StudyRace => Menu::Study,
            Menu::StudyAdd => {
                if let Some((_, r)) = self.shell.side_buttons.iter().find(|(b, _)| *b == SideButton::StudyAdd) {
                    return (r.left, r.bottom + 2.0);
                }
                Menu::Study
            }
            m => m,
        };
        if let Some((_, r)) = self.shell.menu.iter().find(|(x, _)| *x == m) {
            return (r.left, r.bottom + 1.0);
        }
        let v = self.shell.viewer;
        self.buttons
            .iter()
            .find(|b| b.action == Action::Menu(m))
            .map_or((v.left + 8.0, v.top), |b| (v.left + b.r.left, v.top + b.r.bottom + 2.0))
    }
}

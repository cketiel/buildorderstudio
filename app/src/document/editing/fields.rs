//! The editor's fields: starting, typing into and committing them.

use windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY;

use crate::app::{App, Deferred};
use crate::strings as s;
use crate::ui::editor::{self, Field, Hit, KeyResult};
use buildorder::bo;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_ESCAPE, VK_RETURN, VK_TAB, VK_UP};

use super::{FieldKey, edited_side};

impl App {
    /// Keeps the text of the field being edited. Returns false when it
    /// cannot be kept (a time that does not read): the field stays open.
    pub(crate) fn commit_field(&mut self) -> bool {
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
            } else if let Some(v) = bo::parse_supply(&text, st.cap_x2) {
                Some(v)
            } else {
                self.editor.invalid = true;
                self.set_notice(s::tr().editor_bad_supply.to_owned());
                return false;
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
        if field == Field::Place {
            self.edit_side(false, |f, sel| {
                if let Some(st) = sel.and_then(|i| f.steps.get_mut(i)) {
                    let place = bo::Place::from_name(&text);
                    // Elsewhere, the tile of the replay no longer holds.
                    if st.place != place {
                        st.tile = None;
                    }
                    st.place = place;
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
            Field::Time | Field::Frame | Field::Supply | Field::Note | Field::Place | Field::Calc => {}
        });
        true
    }

    /// Starts editing a field of the panel.
    pub(super) fn begin_field(&mut self, field: Field) {
        let Some(d) = self.bo_doc() else { return };
        let f = d.file.as_ref().expect("bo doc");
        let text = if field == Field::Calc {
            self.editor.calc.clone()
        } else {
            editor::value(f, &edited_side(d).expect("bo doc"), d.selected, field)
        };
        self.editor.begin(field, text);
        if editor::field_choices(field).is_some() {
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
    pub(crate) fn editor_click(&mut self, h: Hit, x: f32, shift: bool) -> Option<Deferred> {
        match h {
            // A second click on an open list closes it.
            Hit::Field(field) if self.editor.focus == Some(field) && editor::field_choices(field).is_some() => {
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
            Hit::Minimap | Hit::OpenMap => self.show_map(h == Hit::OpenMap),
            Hit::EditHelp => self.edit_help(),
            Hit::MapList => {
                self.editor.map.open = !self.editor.map.open;
                self.layout_editor();
            }
            Hit::MapPick(i) => {
                self.editor.map.pick_map(i);
                self.relayout();
            }
            Hit::OwnBase(base) | Hit::EnemyBase(base) => {
                let view = self.bo_doc().and_then(|d| self.editor.map.view(d.file.as_ref()?));
                if let Some(view) = view {
                    if matches!(h, Hit::OwnBase(_)) {
                        self.editor.map.pick_own(&view, base);
                    } else {
                        self.editor.map.pick_enemy(&view, base);
                    }
                }
                self.relayout();
            }
            Hit::Suggest(i) => {
                let choice = self.editor.focus.and_then(editor::field_choices).is_some();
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

    /// A key while a field of the editor is being edited.
    pub(crate) fn editor_key(&mut self, key: VIRTUAL_KEY, ctrl: bool, shift: bool) -> FieldKey {
        let Some(field) = self.editor.focus else { return FieldKey::NotMine };
        if !self.editor.suggestions.is_empty() {
            let n = self.editor.suggestions.len();
            match key {
                VK_DOWN => self.editor.pick = (self.editor.pick + 1) % n,
                VK_UP => self.editor.pick = (self.editor.pick + n - 1) % n,
                VK_RETURN | VK_TAB => {
                    let choice = editor::field_choices(field).is_some();
                    self.editor.accept_suggestion(self.editor.pick);
                    if choice {
                        self.commit_field();
                    }
                    self.layout_editor();
                }
                VK_ESCAPE => {
                    if editor::field_choices(field).is_some() {
                        self.editor.end();
                    }
                    self.editor.suggestions.clear();
                    self.layout_editor();
                }
                _ => return self.editor_key_plain(field, key, ctrl, shift),
            }
            self.invalidate();
            return FieldKey::Used;
        }
        self.editor_key_plain(field, key, ctrl, shift)
    }

    pub(super) fn editor_key_plain(&mut self, field: Field, key: VIRTUAL_KEY, ctrl: bool, shift: bool) -> FieldKey {
        if field == Field::Key("id")
            && matches!(key, VK_RETURN | VK_TAB)
            && let Some(ask) = self.rename_request()
        {
            return FieldKey::Then(ask);
        }
        match self.editor.on_key(key, ctrl, shift) {
            KeyResult::Ignored => return FieldKey::NotMine,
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
        FieldKey::Used
    }

    /// A character typed into the field being edited.
    pub(crate) fn on_char(&mut self, c: char) {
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
    pub(super) fn refresh_suggestions(&mut self) {
        let before = self.editor.suggestions.len();
        let own = self.bo_doc().and_then(|d| d.file.as_ref()).and_then(|f| f.values("id").next()).unwrap_or_default();
        self.editor.update_suggestions(&own);
        if before != 0 || !self.editor.suggestions.is_empty() {
            self.layout_editor();
        }
    }
}

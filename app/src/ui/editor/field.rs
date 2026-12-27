//! Editing the text of a field: caret, selection, keys and suggestions.

use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_A, VK_BACK, VK_C, VK_DELETE, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_RETURN, VK_RIGHT, VK_TAB, VK_V, VK_X,
};

use crate::platform::clipboard;
use crate::platform::gfx::Gfx;

use super::keys::key_choices;
use super::{Editor, Field, KeyResult, MAX_SUGGESTIONS};

impl Editor {
    /// Starts editing a field with its current text, all of it selected.
    pub(crate) fn begin(&mut self, field: Field, text: String) {
        self.focus = Some(field);
        self.caret = text.len();
        self.anchor = 0;
        self.text = text;
        self.invalid = false;
    }

    /// Stops editing.
    pub(crate) fn end(&mut self) {
        self.focus = None;
        self.invalid = false;
        self.suggestions.clear();
    }

    /// Works out the suggestions for the field being edited: ids that match
    /// the part typed after the last comma. `own` is the build order's own id.
    pub(crate) fn update_suggestions(&mut self, own: &str) {
        self.suggestions.clear();
        self.pick = 0;
        let Some(Field::Key(k)) = self.focus else { return };
        if let Some(choices) = key_choices(k) {
            // Every value, with the empty one first to clear the field.
            self.suggestions = [""].iter().chain(choices).map(|v| (v.to_string(), String::new())).collect();
            self.pick = self.suggestions.iter().position(|(v, _)| *v == self.text.trim()).unwrap_or(0);
            return;
        }
        if !matches!(k, "id" | "counters" | "counters-soft" | "main-vs") {
            return;
        }
        let typed: Vec<&str> = self.text.split(',').map(str::trim).collect();
        let segment = buildorder::suggest::segment(&self.text);
        let mut exclude: Vec<&str> = typed[..typed.len().saturating_sub(1)].to_vec();
        if k != "id" {
            exclude.push(own);
        }
        self.suggestions = buildorder::suggest::rank(segment, &self.candidates, &exclude, MAX_SUGGESTIONS)
            .into_iter()
            .filter(|c| c.id != segment || k == "id")
            .map(|c| (c.id.clone(), c.title.clone()))
            .collect();
    }

    /// Takes a suggestion into the field, in place of the part being typed.
    pub(crate) fn accept_suggestion(&mut self, i: usize) -> bool {
        let Some((id, _)) = self.suggestions.get(i).cloned() else { return false };
        if matches!(self.focus, Some(Field::Key(k)) if key_choices(k).is_some()) {
            self.text = id;
            self.caret = self.text.len();
            self.anchor = self.caret;
            self.suggestions.clear();
            return true;
        }
        self.text = buildorder::suggest::accept(&self.text, &id);
        self.caret = self.text.len();
        self.anchor = self.caret;
        self.suggestions.clear();
        self.invalid = false;
        true
    }

    /// Places the caret at a pointer position `x` inside the field box `b`.
    pub(crate) fn click(&mut self, g: &Gfx, b: D2D_RECT_F, x: f32, extend: bool) {
        let inner_w = b.right - b.left - 16.0;
        let caret_x = g.measure(&self.text[..self.caret], &g.fonts.body);
        let shift = (caret_x - inner_w).max(0.0);
        let target = x - (b.left + 7.0) + shift;
        let mut best = (0, f32::MAX);
        for (i, _) in self.text.char_indices().chain([(self.text.len(), ' ')]) {
            let d = (g.measure(&self.text[..i], &g.fonts.body) - target).abs();
            if d < best.1 {
                best = (i, d);
            }
        }
        self.caret = best.0;
        if !extend {
            self.anchor = self.caret;
        }
    }

    /// Types a character, replacing the selection.
    pub(crate) fn on_char(&mut self, c: char) {
        if c.is_control() || matches!(self.focus, Some(Field::Key(k)) if key_choices(k).is_some()) {
            return;
        }
        self.delete_selection();
        self.text.insert(self.caret, c);
        self.caret += c.len_utf8();
        self.anchor = self.caret;
        self.invalid = false;
    }

    /// Handles a key while a field is being edited.
    pub(crate) fn on_key(&mut self, key: VIRTUAL_KEY, ctrl: bool, shift: bool) -> KeyResult {
        let prev = |s: &str, i: usize| s[..i].char_indices().next_back().map_or(0, |(k, _)| k);
        let next = |s: &str, i: usize| s[i..].chars().next().map_or(i, |c| i + c.len_utf8());
        match key {
            VK_RETURN => return KeyResult::Commit,
            VK_ESCAPE => return KeyResult::Cancel,
            VK_TAB => return KeyResult::Next,
            VK_LEFT | VK_RIGHT | VK_HOME | VK_END => {
                self.caret = match key {
                    VK_LEFT if !shift && self.caret != self.anchor => self.caret.min(self.anchor),
                    VK_RIGHT if !shift && self.caret != self.anchor => self.caret.max(self.anchor),
                    VK_LEFT => prev(&self.text, self.caret),
                    VK_RIGHT => next(&self.text, self.caret),
                    VK_HOME => 0,
                    _ => self.text.len(),
                };
                if !shift {
                    self.anchor = self.caret;
                }
            }
            VK_BACK | VK_DELETE => {
                if self.caret == self.anchor {
                    if key == VK_BACK {
                        self.anchor = prev(&self.text, self.caret);
                    } else {
                        self.anchor = next(&self.text, self.caret);
                    }
                }
                self.delete_selection();
                self.invalid = false;
            }
            _ if ctrl && key == VK_A => {
                self.anchor = 0;
                self.caret = self.text.len();
            }
            _ if ctrl && (key == VK_C || key == VK_X) => {
                let (a, c) = (self.anchor.min(self.caret), self.anchor.max(self.caret));
                if a != c {
                    clipboard::set_text(&self.text[a..c]);
                    if key == VK_X {
                        self.delete_selection();
                    }
                }
            }
            _ if ctrl && key == VK_V => {
                if let Some(text) = clipboard::text() {
                    self.delete_selection();
                    let line: String = text.chars().map(|c| if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c }).collect();
                    self.text.insert_str(self.caret, &line);
                    self.caret += line.len();
                    self.anchor = self.caret;
                    self.invalid = false;
                }
            }
            // Other keys with Ctrl (Ctrl+S, Ctrl+Z…) go to the window.
            _ if ctrl => return KeyResult::Ignored,
            _ => return if (0x20..0x80).contains(&key.0) || key.0 >= 0xba { KeyResult::Handled } else { KeyResult::Ignored },
        }
        KeyResult::Handled
    }

    pub(super) fn delete_selection(&mut self) {
        let (a, c) = (self.anchor.min(self.caret), self.anchor.max(self.caret));
        self.text.replace_range(a..c, "");
        self.caret = a;
        self.anchor = a;
    }
}

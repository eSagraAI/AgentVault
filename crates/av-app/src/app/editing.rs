//! Shared keyboard editing for the custom text fields rendered by the GPUI app.
//!
//! GPUI's `div`-based fields don't own a native text input, so the app keeps a
//! single active cursor/selection state and applies standard editing semantics:
//! cursor movement, selection, clipboard shortcuts and UTF-8 safe mutations.

use std::ops::Range;

use gpui::{ClipboardItem, Context, KeyDownEvent};

use super::{AppView, Field};
use crate::i18n::t;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EditTarget {
    Field(Field),
    ChangePassword(usize),
    PaletteQuery,
}

impl From<Field> for EditTarget {
    fn from(field: Field) -> Self {
        Self::Field(field)
    }
}

#[derive(Default)]
pub(crate) struct EditState {
    target: Option<EditTarget>,
    cursor: usize,
    anchor: Option<usize>,
}

pub(crate) fn char_count(text: &str) -> usize {
    text.chars().count()
}

fn byte_index(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map(|(index, _)| index)
        .unwrap_or(text.len())
}

fn slice_chars(text: &str, range: Range<usize>) -> &str {
    let start = byte_index(text, range.start);
    let end = byte_index(text, range.end);
    &text[start..end]
}

fn clamp_index(index: usize, len: usize) -> usize {
    index.min(len)
}

impl EditState {
    pub(crate) fn sync(&mut self, target: EditTarget, len: usize) {
        if self.target != Some(target) {
            self.target = Some(target);
            self.cursor = len;
            self.anchor = None;
            return;
        }
        self.cursor = clamp_index(self.cursor, len);
        self.anchor = self.anchor.map(|anchor| clamp_index(anchor, len));
        if self.anchor == Some(self.cursor) {
            self.anchor = None;
        }
    }

    pub(crate) fn cursor(&self, len: usize) -> usize {
        clamp_index(self.cursor, len)
    }

    pub(crate) fn selection(&self, len: usize) -> Option<Range<usize>> {
        let anchor = self.anchor?;
        let cursor = clamp_index(self.cursor, len);
        let anchor = clamp_index(anchor, len);
        if anchor == cursor {
            None
        } else if anchor < cursor {
            Some(anchor..cursor)
        } else {
            Some(cursor..anchor)
        }
    }

    fn selected_range(&self, len: usize) -> Option<Range<usize>> {
        self.selection(len)
    }

    pub(crate) fn selected_or_all(&self, text: &str) -> String {
        let len = char_count(text);
        match self.selection(len) {
            Some(range) => slice_chars(text, range).to_string(),
            None => text.to_string(),
        }
    }

    /// Replace the current selection (or insert at the cursor) with `input`.
    /// Returns `false` when `input` contains nothing insertable.
    pub(crate) fn insert(&mut self, text: &mut String, input: &str, multiline: bool) -> bool {
        let input = sanitize_input(input, multiline);
        if input.is_empty() && self.selection(char_count(text)).is_none() {
            return false;
        }
        let len = char_count(text);
        self.sync_len(len);
        let start = if let Some(range) = self.selected_range(len) {
            let start = range.start;
            remove_chars(text, range);
            start
        } else {
            self.cursor.min(len)
        };
        let byte = byte_index(text, start);
        text.insert_str(byte, &input);
        self.cursor = start + char_count(&input);
        self.anchor = None;
        true
    }

    pub(crate) fn cut_selection(&mut self, text: &mut String) -> Option<String> {
        let len = char_count(text);
        let range = self.selected_range(len)?;
        let cut = slice_chars(text, range.clone()).to_string();
        remove_chars(text, range.clone());
        self.cursor = range.start;
        self.anchor = None;
        Some(cut)
    }

    pub(crate) fn backspace(&mut self, text: &mut String, word: bool) -> bool {
        let len = char_count(text);
        if let Some(range) = self.selected_range(len) {
            remove_chars(text, range.clone());
            self.cursor = range.start;
            self.anchor = None;
            return true;
        }
        let cursor = self.cursor.min(len);
        if cursor == 0 {
            return false;
        }
        let start = if word {
            word_left_index(text, cursor)
        } else {
            cursor - 1
        };
        remove_chars(text, start..cursor);
        self.cursor = start;
        self.anchor = None;
        true
    }

    pub(crate) fn delete(&mut self, text: &mut String, word: bool) -> bool {
        let len = char_count(text);
        if let Some(range) = self.selected_range(len) {
            remove_chars(text, range.clone());
            self.cursor = range.start;
            self.anchor = None;
            return true;
        }
        let cursor = self.cursor.min(len);
        if cursor >= len {
            return false;
        }
        let end = if word {
            word_right_index(text, cursor)
        } else {
            cursor + 1
        };
        remove_chars(text, cursor..end);
        self.cursor = cursor;
        self.anchor = None;
        true
    }

    pub(crate) fn move_horizontal(&mut self, text: &str, direction: i8, extend: bool, word: bool) {
        let len = char_count(text);
        self.sync_len(len);
        let current = self.cursor.min(len);
        let selection = self.selection(len);
        let next = if word {
            if direction < 0 {
                word_left_index(text, current)
            } else {
                word_right_index(text, current)
            }
        } else if let Some(range) = selection {
            if !extend {
                if direction < 0 {
                    range.start
                } else {
                    range.end
                }
            } else {
                (current as isize + direction as isize).clamp(0, len as isize) as usize
            }
        } else {
            (current as isize + direction as isize).clamp(0, len as isize) as usize
        };
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(current);
            }
            self.cursor = next;
            if self.anchor == Some(self.cursor) {
                self.anchor = None;
            }
        } else {
            self.anchor = None;
            self.cursor = next;
        }
    }

    pub(crate) fn move_home(&mut self, text: &str, extend: bool) {
        let len = char_count(text);
        self.sync_len(len);
        let cursor = self.cursor.min(len);
        let start = text
            .chars()
            .take(cursor)
            .collect::<String>()
            .rfind('\n')
            .map(|byte| byte + 1)
            .map(|byte| text[..byte].chars().count())
            .unwrap_or(0);
        self.move_to(start, len, extend);
    }

    pub(crate) fn move_end(&mut self, text: &str, extend: bool) {
        let len = char_count(text);
        self.sync_len(len);
        let cursor = self.cursor.min(len);
        let byte = byte_index(text, cursor);
        let end = text[byte..]
            .find('\n')
            .map(|offset| text[..byte + offset].chars().count())
            .unwrap_or(len);
        self.move_to(end, len, extend);
    }

    pub(crate) fn select_all(&mut self, text: &str) {
        let len = char_count(text);
        self.sync_len(len);
        if len == 0 {
            self.anchor = None;
            self.cursor = 0;
        } else {
            self.anchor = Some(0);
            self.cursor = len;
        }
    }

    fn move_to(&mut self, index: usize, len: usize, extend: bool) {
        let index = clamp_index(index, len);
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor);
            }
            self.cursor = index;
            if self.anchor == Some(self.cursor) {
                self.anchor = None;
            }
        } else {
            self.anchor = None;
            self.cursor = index;
        }
    }

    fn sync_len(&mut self, len: usize) {
        self.cursor = clamp_index(self.cursor, len);
        self.anchor = self.anchor.map(|anchor| clamp_index(anchor, len));
        if self.anchor == Some(self.cursor) {
            self.anchor = None;
        }
    }
}

fn sanitize_input(input: &str, multiline: bool) -> String {
    let mut output = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch == '\r' {
            continue;
        }
        if ch == '\n' && !multiline {
            continue;
        }
        if ch.is_control() && ch != '\n' && ch != '\t' {
            continue;
        }
        output.push(ch);
    }
    output
}

fn remove_chars(text: &mut String, range: Range<usize>) {
    if range.is_empty() {
        return;
    }
    let start = byte_index(text, range.start);
    let end = byte_index(text, range.end);
    text.replace_range(start..end, "");
}

fn word_left_index(text: &str, cursor: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let mut index = cursor.min(chars.len());
    while index > 0 && chars[index - 1].is_whitespace() {
        index -= 1;
    }
    while index > 0 && !chars[index - 1].is_whitespace() {
        index -= 1;
    }
    index
}

fn word_right_index(text: &str, cursor: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    let mut index = cursor.min(len);
    while index < len && !chars[index].is_whitespace() {
        index += 1;
    }
    while index < len && chars[index].is_whitespace() {
        index += 1;
    }
    index
}

impl AppView {
    pub(crate) fn sync_edit_state(&mut self, target: EditTarget) {
        let len = self
            .edit_target_text(target)
            .map(|text| char_count(text))
            .unwrap_or(0);
        self.edit.sync(target, len);
    }

    pub(crate) fn edit_cursor_for(&self, target: EditTarget, text: &str) -> usize {
        let len = char_count(text);
        if self.edit.target == Some(target) {
            self.edit.cursor(len)
        } else {
            len
        }
    }

    pub(crate) fn edit_selection_for(
        &self,
        target: EditTarget,
        text: &str,
    ) -> Option<(usize, usize)> {
        if self.edit.target != Some(target) {
            return None;
        }
        self.edit
            .selection(char_count(text))
            .map(|range| (range.start, range.end))
    }

    fn edit_target_text(&self, target: EditTarget) -> Option<&String> {
        match target {
            EditTarget::Field(field) => self.field_text(field),
            EditTarget::ChangePassword(index) => {
                self.change_password.as_ref().map(|state| match index {
                    0 => &state.current,
                    1 => &state.new,
                    _ => &state.confirm,
                })
            }
            EditTarget::PaletteQuery => self.command_palette.as_ref().map(|palette| &palette.query),
        }
    }

    fn edit_target_text_mut(&mut self, target: EditTarget) -> Option<&mut String> {
        match target {
            EditTarget::Field(field) => self.field_text_mut(field),
            EditTarget::ChangePassword(index) => {
                self.change_password.as_mut().map(|state| match index {
                    0 => &mut state.current,
                    1 => &mut state.new,
                    _ => &mut state.confirm,
                })
            }
            EditTarget::PaletteQuery => self
                .command_palette
                .as_mut()
                .map(|palette| &mut palette.query),
        }
    }

    fn field_text(&self, field: Field) -> Option<&String> {
        match field {
            Field::MasterPassword => Some(&self.password),
            Field::ConfirmPassword => Some(&self.confirm_password),
            Field::Search => Some(&self.search_query),
            Field::ModalTitle => self.modal.as_ref().map(|modal| &modal.title),
            Field::ModalInput(index) => self
                .modal
                .as_ref()
                .and_then(|modal| modal.fields.get(index))
                .map(|input| &input.value),
            Field::ModalTags => self.modal.as_ref().map(|modal| &modal.tags),
            Field::ModalNotes => self.modal.as_ref().map(|modal| &modal.notes),
        }
    }

    fn field_text_mut(&mut self, field: Field) -> Option<&mut String> {
        match field {
            Field::MasterPassword => Some(&mut self.password),
            Field::ConfirmPassword => Some(&mut self.confirm_password),
            Field::Search => Some(&mut self.search_query),
            Field::ModalTitle => self.modal.as_mut().map(|modal| &mut modal.title),
            Field::ModalInput(index) => self
                .modal
                .as_mut()
                .and_then(|modal| modal.fields.get_mut(index))
                .map(|input| &mut input.value),
            Field::ModalTags => self.modal.as_mut().map(|modal| &mut modal.tags),
            Field::ModalNotes => self.modal.as_mut().map(|modal| &mut modal.notes),
        }
    }

    fn with_edit_text<R>(
        &mut self,
        target: EditTarget,
        action: impl FnOnce(&mut EditState, &mut String) -> R,
    ) -> Option<R> {
        let len = self
            .edit_target_text(target)
            .map(|text| char_count(text))
            .unwrap_or(0);
        self.edit.sync(target, len);
        let mut edit = std::mem::take(&mut self.edit);
        let result = self
            .edit_target_text_mut(target)
            .map(|text| action(&mut edit, text));
        self.edit = edit;
        result
    }

    pub(crate) fn handle_text_edit_key(
        &mut self,
        target: EditTarget,
        event: &KeyDownEvent,
        multiline: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let keystroke = &event.keystroke;
        let key = keystroke.key.as_str();
        let secondary = keystroke.modifiers.control || keystroke.modifiers.platform;
        let shift = keystroke.modifiers.shift;

        if secondary {
            let lower = key.to_ascii_lowercase();
            match lower.as_str() {
                "a" => {
                    let changed = self
                        .with_edit_text(target, |edit, text| {
                            edit.select_all(text);
                            true
                        })
                        .unwrap_or(false);
                    if changed {
                        self.notify_field_edit(target, cx);
                    }
                    return true;
                }
                "c" => {
                    let value = self
                        .with_edit_text(target, |edit, text| edit.selected_or_all(text))
                        .unwrap_or_default();
                    if !value.is_empty() {
                        cx.write_to_clipboard(ClipboardItem::new_string(value));
                    }
                    return true;
                }
                "x" => {
                    let cut = self
                        .with_edit_text(target, |edit, text| edit.cut_selection(text))
                        .flatten();
                    if let Some(cut) = cut {
                        cx.write_to_clipboard(ClipboardItem::new_string(cut));
                        self.notify_field_edit(target, cx);
                    }
                    return true;
                }
                "v" => {
                    let paste = cx
                        .read_from_clipboard()
                        .and_then(|item| item.text())
                        .unwrap_or_default();
                    if paste.is_empty() {
                        self.show_toast(
                            t(
                                "El portapapeles no contiene texto.",
                                "The clipboard has no text.",
                            ),
                            cx,
                        );
                        return true;
                    }
                    let changed = self
                        .with_edit_text(target, |edit, text| edit.insert(text, &paste, multiline))
                        .unwrap_or(false);
                    if changed {
                        self.notify_field_edit(target, cx);
                    }
                    return true;
                }
                _ => {}
            }
            if matches!(key, "left" | "right") {
                let direction = if key == "left" { -1 } else { 1 };
                let word = keystroke.modifiers.control || keystroke.modifiers.alt;
                self.with_edit_text(target, |edit, text| {
                    edit.move_horizontal(text, direction, shift, word);
                });
                cx.notify();
                return true;
            }
            if matches!(key, "backspace" | "delete") {
                let word = true;
                let changed = self
                    .with_edit_text(target, |edit, text| {
                        if key == "backspace" {
                            edit.backspace(text, word)
                        } else {
                            edit.delete(text, word)
                        }
                    })
                    .unwrap_or(false);
                if changed {
                    self.notify_field_edit(target, cx);
                }
                return true;
            }
            return false;
        }

        let word = keystroke.modifiers.control || keystroke.modifiers.alt;
        match key {
            "left" | "right" => {
                let direction = if key == "left" { -1 } else { 1 };
                self.with_edit_text(target, |edit, text| {
                    edit.move_horizontal(text, direction, shift, word);
                });
                cx.notify();
                true
            }
            "home" => {
                self.with_edit_text(target, |edit, text| edit.move_home(text, shift));
                cx.notify();
                true
            }
            "end" => {
                self.with_edit_text(target, |edit, text| edit.move_end(text, shift));
                cx.notify();
                true
            }
            "backspace" | "delete" => {
                let changed = self
                    .with_edit_text(target, |edit, text| {
                        if key == "backspace" {
                            edit.backspace(text, word)
                        } else {
                            edit.delete(text, word)
                        }
                    })
                    .unwrap_or(false);
                if changed {
                    self.notify_field_edit(target, cx);
                }
                true
            }
            "space" | " " => {
                let changed = self
                    .with_edit_text(target, |edit, text| edit.insert(text, " ", multiline))
                    .unwrap_or(false);
                if changed {
                    self.notify_field_edit(target, cx);
                }
                true
            }
            _ => {
                let Some(ch) = keystroke.key_char.as_deref() else {
                    return false;
                };
                if ch.is_empty() {
                    return false;
                }
                let changed = self
                    .with_edit_text(target, |edit, text| edit.insert(text, ch, multiline))
                    .unwrap_or(false);
                if changed {
                    self.notify_field_edit(target, cx);
                }
                true
            }
        }
    }

    pub(crate) fn insert_edit_text(
        &mut self,
        target: EditTarget,
        input: &str,
        multiline: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let changed = self
            .with_edit_text(target, |edit, text| edit.insert(text, input, multiline))
            .unwrap_or(false);
        if changed {
            self.notify_field_edit(target, cx);
        }
        changed
    }

    pub(crate) fn notify_field_edit(&mut self, target: EditTarget, cx: &mut Context<Self>) {
        match target {
            EditTarget::Field(Field::ModalTitle | Field::ModalInput(_)) => {
                if let Some(modal) = self.modal.as_mut() {
                    modal.error = None;
                }
            }
            EditTarget::Field(Field::MasterPassword | Field::ConfirmPassword) => {
                self.error = None;
            }
            EditTarget::ChangePassword(_) => {
                if let Some(state) = self.change_password.as_mut() {
                    state.error = None;
                }
            }
            EditTarget::Field(Field::Search)
            | EditTarget::Field(Field::ModalTags)
            | EditTarget::Field(Field::ModalNotes)
            | EditTarget::PaletteQuery => {}
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_insert_and_cut_are_utf8_safe() {
        let mut state = EditState::default();
        let mut text = "hola ñandú".to_string();
        state.sync(EditTarget::PaletteQuery, char_count(&text));
        state.select_all(&text);
        assert_eq!(state.selected_or_all(&text), "hola ñandú");
        assert!(state.insert(&mut text, "adiós", false));
        assert_eq!(text, "adiós");
        assert_eq!(state.cursor(char_count(&text)), 5);

        state.move_horizontal(&text, -1, false, false);
        state.move_horizontal(&text, -1, false, false);
        state.move_horizontal(&text, -1, true, true);
        assert!(state.selection(char_count(&text)).is_some());
        let cut = state.cut_selection(&mut text);
        assert_eq!(cut, Some("adi".to_string()));
        assert_eq!(text, "ós");
    }

    #[test]
    fn single_line_insert_strips_newlines_and_control_chars() {
        let mut state = EditState::default();
        let mut text = "https://github.com".to_string();
        state.sync(EditTarget::PaletteQuery, char_count(&text));
        state.select_all(&text);
        assert!(state.insert(&mut text, "https://example.com\r\n\u{0}", false));
        assert_eq!(text, "https://example.com");
        assert!(!state.insert(&mut text, "\r\n", false));
    }

    #[test]
    fn navigation_and_deletion_respect_words_and_selection() {
        let mut state = EditState::default();
        let mut text = "one two three".to_string();
        state.sync(EditTarget::PaletteQuery, char_count(&text));
        state.move_horizontal(&text, -1, false, true);
        assert_eq!(state.cursor(char_count(&text)), 8);
        state.move_horizontal(&text, -1, false, true);
        assert_eq!(state.cursor(char_count(&text)), 4);
        assert!(state.backspace(&mut text, true));
        assert_eq!(text, "two three");
        state.move_home(&text, false);
        state.move_horizontal(&text, 1, true, false);
        assert_eq!(state.selection(char_count(&text)), Some(0..1));
        assert!(state.delete(&mut text, false));
        assert_eq!(text, "wo three");
    }

    #[test]
    fn newlines_are_kept_only_in_multiline_fields() {
        let mut state = EditState::default();
        let mut text = String::new();
        state.sync(EditTarget::Field(Field::ModalNotes), 0);
        assert!(state.insert(&mut text, "line one\r\nline two", true));
        assert_eq!(text, "line one\nline two");
        state.move_home(&text, false);
        assert_eq!(state.cursor(char_count(&text)), 9);
        state.move_end(&text, false);
        assert_eq!(state.cursor(char_count(&text)), 17);
    }
}

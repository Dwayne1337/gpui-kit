use std::{ops::Range, time::Duration};

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Element, ElementId, ElementInputHandler,
    Entity, EntityInputHandler, FocusHandle, Focusable, GlobalElementId, Hitbox,
    InspectorElementId, KeyDownEvent, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PaintQuad, Pixels, Point, ShapedLine, SharedString, Style, TextRun,
    UTF16Selection, UnderlineStyle, Window, div, fill, point, prelude::*, px, size, svg,
};

use crate::theme::{Palette, Size, active_palette};

#[derive(Clone, Debug, PartialEq, Eq)]
struct HistorySnapshot {
    value: String,
    selected_range: Range<usize>,
    selection_reversed: bool,
}

type TextInputCallback = Box<dyn Fn(&str, &mut Window, &mut Context<TextInput>)>;

/// Rich single-line text input GPUI entity with native IME (`EntityInputHandler`),
/// mouse & keyboard text selection, click-to-cursor, double/triple-click selection,
/// word navigation, undo/redo history, horizontal scroll, clipboard support,
/// password masking + visibility toggle, clear button, leading icon, and theme-aware styling.
pub struct TextInput {
    pub value: String,
    pub placeholder: String,
    pub is_password: bool,
    /// Kept in sync with the active caret byte offset for backwards compatibility.
    pub cursor: usize,
    pub focus_handle: FocusHandle,
    caret_visible: bool,
    caret_focused: bool,
    caret_task: Option<gpui::Task<()>>,
    focus_subscriptions: Vec<gpui::Subscription>,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    is_selecting: bool,
    scroll_offset: Pixels,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    leading_icon: Option<&'static str>,
    clearable: bool,
    password_visible: bool,
    password_toggle: bool,
    disabled: bool,
    invalid: bool,
    size: Size,
    undo_stack: Vec<HistorySnapshot>,
    redo_stack: Vec<HistorySnapshot>,
    on_submit: Option<TextInputCallback>,
    on_change: Option<TextInputCallback>,
}

impl TextInput {
    pub fn new(placeholder: impl Into<String>, cx: &mut Context<Self>) -> Self {
        crate::text_editing::init(cx);
        Self {
            value: String::new(),
            placeholder: placeholder.into(),
            is_password: false,
            cursor: 0,
            focus_handle: cx.focus_handle(),
            caret_visible: true,
            caret_focused: false,
            caret_task: None,
            focus_subscriptions: Vec::new(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            is_selecting: false,
            scroll_offset: px(0.0),
            last_layout: None,
            last_bounds: None,
            leading_icon: None,
            clearable: false,
            password_visible: false,
            password_toggle: true,
            disabled: false,
            invalid: false,
            size: Size::Md,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            on_submit: None,
            on_change: None,
        }
    }

    fn reset_caret_blink(&mut self, cx: &mut Context<Self>) {
        self.caret_visible = true;
        self.caret_task = None;
        if self.caret_focused && !self.disabled {
            self.caret_task = Some(cx.spawn(async move |input, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_millis(500)).await;
                    if input.update(cx, |input, cx| {
                        input.caret_visible = !input.caret_visible;
                        cx.notify();
                    }).is_err() { break; }
                }
            }));
        }
        cx.notify();
    }

    fn set_caret_focus(&mut self, focused: bool, cx: &mut Context<Self>) {
        self.caret_focused = focused && !self.disabled;
        self.reset_caret_blink(cx);
        if !self.caret_focused { self.caret_visible = false; }
    }

    fn observe_caret_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.focus_subscriptions.is_empty() {
            self.focus_subscriptions.push(cx.on_focus(&self.focus_handle, window, |input, _, cx| {
                input.set_caret_focus(true, cx);
            }));
            self.focus_subscriptions.push(cx.on_blur(&self.focus_handle, window, |input, _, cx| {
                input.set_caret_focus(false, cx);
            }));
        }
        let focused = self.focus_handle.is_focused(window) && !self.disabled;
        if focused != self.caret_focused { self.set_caret_focus(focused, cx); }
    }

    /// Whether a collapsed selection currently paints a caret (also useful to debug focus).
    pub fn caret_visible(&self) -> bool {
        self.caret_focused && !self.disabled && self.selected_range.is_empty() && self.caret_visible
    }

    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        let len = self.value.len();
        self.selected_range = len..len;
        self.selection_reversed = false;
        self.cursor = len;
        self
    }

    pub fn password(mut self) -> Self {
        self.is_password = true;
        if self.leading_icon.is_none() {
            self.leading_icon = Some("icons/lock.svg");
        }
        self
    }

    pub fn password_toggle(mut self, enabled: bool) -> Self {
        self.password_toggle = enabled;
        self
    }

    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn with_icon(mut self, icon: &'static str) -> Self {
        self.leading_icon = Some(icon);
        self
    }

    pub fn on_submit(
        mut self,
        f: impl Fn(&str, &mut Window, &mut Context<Self>) + 'static,
    ) -> Self {
        self.on_submit = Some(Box::new(f));
        self
    }

    pub fn on_change(
        mut self,
        f: impl Fn(&str, &mut Window, &mut Context<Self>) + 'static,
    ) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        if disabled { self.set_caret_focus(false, cx); }
        cx.notify();
    }

    pub fn set_invalid(&mut self, invalid: bool, cx: &mut Context<Self>) {
        self.invalid = invalid;
        cx.notify();
    }

    pub fn set_value(&mut self, value: impl Into<String>, cx: &mut Context<Self>) {
        self.value = value.into();
        let len = self.value.len();
        self.selected_range = len..len;
        self.selection_reversed = false;
        self.marked_range = None;
        self.cursor = len;
        self.scroll_offset = px(0.0);
        self.reset_caret_blink(cx);
        cx.notify();
    }

    pub fn text(&self) -> &str {
        &self.value
    }

    pub fn selected_range(&self) -> Range<usize> {
        self.selected_range.clone()
    }

    pub fn selected_text(&self) -> &str {
        let range = self.clamped_range(self.selected_range.clone());
        &self.value[range]
    }

    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        self.selected_range = 0..self.value.len();
        self.selection_reversed = false;
        self.sync_cursor();
        cx.notify();
    }

    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.value.is_empty() {
            return;
        }
        self.push_undo();
        self.value.clear();
        self.selected_range = 0..0;
        self.selection_reversed = false;
        self.marked_range = None;
        self.scroll_offset = px(0.0);
        self.sync_cursor();
        self.emit_change(window, cx);
        cx.notify();
    }

    fn is_masked(&self) -> bool {
        self.is_password && !self.password_visible
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn sync_cursor(&mut self) {
        let len = self.value.len();
        let start = self.floor_char_boundary(self.selected_range.start.min(len));
        let end = self.floor_char_boundary(self.selected_range.end.min(len));
        self.selected_range = start.min(end)..start.max(end);
        self.cursor = self.cursor_offset();
    }

    fn floor_char_boundary(&self, mut index: usize) -> usize {
        index = index.min(self.value.len());
        while index > 0 && !self.value.is_char_boundary(index) {
            index -= 1;
        }
        index
    }

    fn clamped_range(&self, range: Range<usize>) -> Range<usize> {
        let a = self.floor_char_boundary(range.start);
        let b = self.floor_char_boundary(range.end);
        a.min(b)..a.max(b)
    }

    fn push_undo(&mut self) {
        let snap = HistorySnapshot {
            value: self.value.clone(),
            selected_range: self.selected_range.clone(),
            selection_reversed: self.selection_reversed,
        };
        if self.undo_stack.last() != Some(&snap) {
            self.undo_stack.push(snap);
            if self.undo_stack.len() > 100 {
                self.undo_stack.remove(0);
            }
        }
        self.redo_stack.clear();
    }

    fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(HistorySnapshot {
                value: self.value.clone(),
                selected_range: self.selected_range.clone(),
                selection_reversed: self.selection_reversed,
            });
            self.value = prev.value;
            self.selected_range = prev.selected_range;
            self.selection_reversed = prev.selection_reversed;
            self.marked_range = None;
            self.sync_cursor();
            self.emit_change(window, cx);
            cx.notify();
        }
    }

    fn redo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(HistorySnapshot {
                value: self.value.clone(),
                selected_range: self.selected_range.clone(),
                selection_reversed: self.selection_reversed,
            });
            self.value = next.value;
            self.selected_range = next.selected_range;
            self.selection_reversed = next.selection_reversed;
            self.marked_range = None;
            self.sync_cursor();
            self.emit_change(window, cx);
            cx.notify();
        }
    }

    fn emit_change(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let val = self.value.clone();
        if let Some(cb) = self.on_change.take() {
            cb(&val, window, cx);
            self.on_change = Some(cb);
        }
    }

    fn prev_char_boundary(&self, offset: usize) -> usize {
        let offset = self.floor_char_boundary(offset);
        if offset == 0 {
            return 0;
        }
        self.value[..offset]
            .char_indices()
            .next_back()
            .map(|(i, _)| i)
            .unwrap_or(0)
    }

    fn next_char_boundary(&self, offset: usize) -> usize {
        let offset = self.floor_char_boundary(offset);
        if offset >= self.value.len() {
            return self.value.len();
        }
        self.value[offset..]
            .char_indices()
            .nth(1)
            .map(|(i, _)| offset + i)
            .unwrap_or(self.value.len())
    }

    fn prev_word_boundary(&self, offset: usize) -> usize {
        let mut idx = self.floor_char_boundary(offset);
        let before = &self.value[..idx];
        let mut iter = before.char_indices().rev().peekable();
        while let Some(&(i, ch)) = iter.peek() {
            if !is_word_char(ch) {
                idx = i;
                iter.next();
            } else {
                break;
            }
        }
        while let Some(&(i, ch)) = iter.peek() {
            if is_word_char(ch) {
                idx = i;
                iter.next();
            } else {
                break;
            }
        }
        idx
    }

    fn next_word_boundary(&self, offset: usize) -> usize {
        let start = self.floor_char_boundary(offset);
        let after = &self.value[start..];
        let mut iter = after.char_indices().peekable();
        let mut end = after.len();
        while let Some(&(_, ch)) = iter.peek() {
            if !is_word_char(ch) {
                iter.next();
            } else {
                break;
            }
        }
        while let Some(&(_, ch)) = iter.peek() {
            if is_word_char(ch) {
                iter.next();
            } else {
                break;
            }
        }
        if let Some(&(i, _)) = iter.peek() {
            end = i;
        }
        start + end
    }

    fn word_range_at(&self, offset: usize) -> Range<usize> {
        let offset = self.floor_char_boundary(offset);
        if self.value.is_empty() {
            return 0..0;
        }
        let target_offset = if offset == self.value.len() {
            self.prev_char_boundary(offset)
        } else {
            offset
        };
        let target_is_word = self.value[target_offset..]
            .chars()
            .next()
            .is_some_and(is_word_char);

        let mut start = target_offset;
        for (i, ch) in self.value[..target_offset].char_indices().rev() {
            if is_word_char(ch) == target_is_word {
                start = i;
            } else {
                break;
            }
        }
        let mut end = self.value.len();
        for (i, ch) in self.value[target_offset..].char_indices() {
            if is_word_char(ch) != target_is_word {
                end = target_offset + i;
                break;
            }
        }
        start..end
    }

    fn move_to(&mut self, offset: usize, select: bool) {
        let offset = self.floor_char_boundary(offset);
        if select {
            if self.selection_reversed {
                if offset <= self.selected_range.end {
                    self.selected_range.start = offset;
                } else {
                    self.selected_range = self.selected_range.end..offset;
                    self.selection_reversed = false;
                }
            } else if offset >= self.selected_range.start {
                self.selected_range.end = offset;
            } else {
                self.selected_range = offset..self.selected_range.start;
                self.selection_reversed = true;
            }
        } else {
            self.selected_range = offset..offset;
            self.selection_reversed = false;
        }
        self.marked_range = None;
        self.sync_cursor();
    }

    fn replace_range_utf8(
        &mut self,
        range: Range<usize>,
        replacement: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reset_caret_blink(cx);
        let range = self.clamped_range(range);
        let clean: String = replacement
            .chars()
            .filter(|c| *c != '\n' && *c != '\r')
            .collect();
        if self.marked_range.is_none() {
            self.push_undo();
        }
        self.value.replace_range(range.clone(), &clean);
        let caret = range.start + clean.len();
        self.selected_range = caret..caret;
        self.selection_reversed = false;
        self.marked_range = None;
        self.sync_cursor();
        self.emit_change(window, cx);
        cx.notify();
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.value.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let offset = self.floor_char_boundary(offset);
        self.value[..offset].encode_utf16().count()
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    /// Map a UTF-8 byte offset in `self.value` to the corresponding byte offset in the displayed
    /// string (differs only when password masking turns characters into 3-byte `•`).
    fn value_offset_to_display(&self, value_offset: usize, display_text: &str) -> usize {
        let clamped = self.floor_char_boundary(value_offset);
        if !self.is_masked() {
            return clamped.min(display_text.len());
        }
        let chars_before = self.value[..clamped].chars().count();
        display_text
            .char_indices()
            .nth(chars_before)
            .map(|(i, _)| i)
            .unwrap_or(display_text.len())
    }

    fn display_offset_to_value(&self, display_offset: usize, display_text: &str) -> usize {
        if !self.is_masked() {
            return self.floor_char_boundary(display_offset);
        }
        let mut clamped = display_offset.min(display_text.len());
        while clamped > 0 && !display_text.is_char_boundary(clamped) {
            clamped -= 1;
        }
        let chars_before = display_text[..clamped].chars().count();
        self.value
            .char_indices()
            .nth(chars_before)
            .map(|(i, _)| i)
            .unwrap_or(self.value.len())
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.value.is_empty() {
            return 0;
        }
        let (Some(bounds), Some(line)) = (self.last_bounds, self.last_layout.as_ref()) else {
            return self.value.len();
        };
        let relative_x = (position.x - bounds.left() + self.scroll_offset).max(px(0.0));
        let display_idx = line.closest_index_for_x(relative_x);
        if self.is_masked() {
            let display_text = "•".repeat(self.value.chars().count());
            self.display_offset_to_value(display_idx, &display_text)
        } else {
            self.floor_char_boundary(display_idx)
        }
    }

    fn handle_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        window.focus(&self.focus_handle, cx);
        self.reset_caret_blink(cx);
        self.is_selecting = true;
        let idx = self.index_for_mouse_position(event.position);
        if event.modifiers.shift {
            self.move_to(idx, true);
        } else if event.click_count >= 3 {
            self.selected_range = 0..self.value.len();
            self.selection_reversed = false;
            self.sync_cursor();
        } else if event.click_count == 2 {
            self.selected_range = self.word_range_at(idx);
            self.selection_reversed = false;
            self.sync_cursor();
        } else {
            self.move_to(idx, false);
        }
        cx.notify();
    }

    fn handle_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        self.is_selecting = false;
    }

    fn handle_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting && event.dragging() {
            let idx = self.index_for_mouse_position(event.position);
            self.move_to(idx, true);
            cx.notify();
        } else if !event.dragging() {
            self.is_selecting = false;
        }
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }

        self.reset_caret_blink(cx);
        let ks = &event.keystroke;
        let cmd = ks.modifiers.platform || ks.modifiers.control;
        let shift = ks.modifiers.shift;
        let alt = ks.modifiers.alt;

        if cmd {
            match ks.key.as_str() {
                "a" => {
                    self.selected_range = 0..self.value.len();
                    self.selection_reversed = false;
                    self.sync_cursor();
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                "c" => {
                    if !self.is_password {
                        let text = if !self.selected_range.is_empty() {
                            self.selected_text().to_string()
                        } else {
                            self.value.clone()
                        };
                        if !text.is_empty() {
                            cx.write_to_clipboard(ClipboardItem::new_string(text));
                        }
                    }
                    cx.stop_propagation();
                    return;
                }
                "x" => {
                    if !self.is_password && !self.value.is_empty() {
                        let range = if !self.selected_range.is_empty() {
                            self.selected_range.clone()
                        } else {
                            0..self.value.len()
                        };
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            self.value[range.clone()].to_string(),
                        ));
                        self.replace_range_utf8(range, "", window, cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                "v" => {
                    if let Some(txt) = cx.read_from_clipboard().and_then(|item| item.text()) {
                        let range = self
                            .marked_range
                            .clone()
                            .unwrap_or_else(|| self.selected_range.clone());
                        self.replace_range_utf8(range, &txt, window, cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                "z" => {
                    if shift {
                        self.redo(window, cx);
                    } else {
                        self.undo(window, cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                "y" => {
                    self.redo(window, cx);
                    cx.stop_propagation();
                    return;
                }
                "left" => {
                    self.move_to(0, shift);
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                "right" => {
                    let len = self.value.len();
                    self.move_to(len, shift);
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                "backspace" => {
                    let range = if !self.selected_range.is_empty() {
                        self.selected_range.clone()
                    } else {
                        0..self.cursor_offset()
                    };
                    if !range.is_empty() {
                        self.replace_range_utf8(range, "", window, cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                _ => return,
            }
        }

        match ks.key.as_str() {
            "enter" => {
                let val = self.value.clone();
                if let Some(cb) = self.on_submit.take() {
                    cb(&val, window, cx);
                    self.on_submit = Some(cb);
                }
                cx.stop_propagation();
            }
            "backspace" => {
                let range = if !self.selected_range.is_empty() {
                    self.selected_range.clone()
                } else {
                    let caret = self.cursor_offset();
                    let prev = if alt {
                        self.prev_word_boundary(caret)
                    } else {
                        self.prev_char_boundary(caret)
                    };
                    prev..caret
                };
                if !range.is_empty() {
                    self.replace_range_utf8(range, "", window, cx);
                }
                cx.stop_propagation();
            }
            "delete" => {
                let range = if !self.selected_range.is_empty() {
                    self.selected_range.clone()
                } else {
                    let caret = self.cursor_offset();
                    let next = if alt {
                        self.next_word_boundary(caret)
                    } else {
                        self.next_char_boundary(caret)
                    };
                    caret..next
                };
                if !range.is_empty() {
                    self.replace_range_utf8(range, "", window, cx);
                }
                cx.stop_propagation();
            }
            "left" => {
                let target = if !shift && !self.selected_range.is_empty() {
                    self.selected_range.start
                } else if alt {
                    self.prev_word_boundary(self.cursor_offset())
                } else {
                    self.prev_char_boundary(self.cursor_offset())
                };
                self.move_to(target, shift);
                cx.stop_propagation();
                cx.notify();
            }
            "right" => {
                let target = if !shift && !self.selected_range.is_empty() {
                    self.selected_range.end
                } else if alt {
                    self.next_word_boundary(self.cursor_offset())
                } else {
                    self.next_char_boundary(self.cursor_offset())
                };
                self.move_to(target, shift);
                cx.stop_propagation();
                cx.notify();
            }
            "home" => {
                self.move_to(0, shift);
                cx.stop_propagation();
                cx.notify();
            }
            "end" => {
                let len = self.value.len();
                self.move_to(len, shift);
                cx.stop_propagation();
                cx.notify();
            }
            _ => {}
        }

        // Let GPUI's `EntityInputHandler` handle printable text, dead keys, and IME composition
        // cleanly without double-inserting characters.
    }

    pub fn render_styled(
        &self,
        palette: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_focused = self.focus_handle.is_focused(window) && !self.disabled;
        let border_col = if self.invalid {
            palette.danger
        } else if is_focused {
            palette.accent
        } else {
            palette.border
        };
        let height = match self.size {
            Size::Xs => 26.0,
            Size::Sm => 30.0,
            Size::Md => 36.0,
            Size::Lg => 42.0,
        };
        let font_px = self.size.text_size();
        let show_clear = self.clearable && !self.value.is_empty() && !self.disabled;
        let show_pw_toggle = self.is_password && self.password_toggle && !self.disabled;

        let mut root = div()
            .id(("velorra-text-input", cx.entity_id()))
            .track_focus(&self.focus_handle)
            .key_context("VelorraTextInput")
            .on_action(
                cx.listener(|input, _: &crate::text_editing::Undo, window, cx| {
                    input.handle_key_down(&crate::text_editing::event("cmd-z"), window, cx)
                }),
            )
            .on_action(
                cx.listener(|input, _: &crate::text_editing::Redo, window, cx| {
                    input.handle_key_down(&crate::text_editing::event("cmd-shift-z"), window, cx)
                }),
            )
            .on_action(
                cx.listener(|input, _: &crate::text_editing::Backspace, window, cx| {
                    input.handle_key_down(&crate::text_editing::event("backspace"), window, cx)
                }),
            )
            .on_action(
                cx.listener(|input, _: &crate::text_editing::Delete, window, cx| {
                    input.handle_key_down(&crate::text_editing::event("delete"), window, cx)
                }),
            )
            .on_key_down(cx.listener(Self::handle_key_down))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::handle_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::handle_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::handle_mouse_up))
            .w_full()
            .h(px(height))
            .px_3()
            .flex()
            .items_center()
            .gap(px(9.0))
            .rounded_md()
            .bg(palette.surface)
            .border_1()
            .border_color(border_col)
            .text_size(px(font_px))
            .overflow_hidden();

        if self.disabled {
            root = root.opacity(0.5);
        } else {
            root = root.cursor_text();
        }

        root.when_some(self.leading_icon, |el, icon| {
            el.child(
                svg()
                    .path(icon)
                    .size(px(self.size.icon_size()))
                    .flex_none()
                    .text_color(palette.text_muted),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .h_full()
                .pl(px(2.0))
                .flex()
                .items_center()
                .overflow_hidden()
                .child(TextInputElement {
                    input: cx.entity().clone(),
                    palette,
                }),
        )
        .when(show_clear, |el| {
            el.child(
                div()
                    .id(("velorra-text-input-clear", cx.entity_id()))
                    .w(px(20.0))
                    .h(px(20.0))
                    .flex_none()
                    .rounded(px(5.0))
                    .hover(|s| s.bg(palette.surface_hover))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.clear(window, cx);
                        window.focus(&this.focus_handle, cx);
                    }))
                    .child(
                        svg()
                            .path("icons/x.svg")
                            .size(px(12.5))
                            .text_color(palette.text_muted),
                    ),
            )
        })
        .when(show_pw_toggle, |el| {
            let icon = if self.password_visible {
                "icons/eye-off.svg"
            } else {
                "icons/eye.svg"
            };
            el.child(
                div()
                    .id(("velorra-text-input-pw-toggle", cx.entity_id()))
                    .w(px(22.0))
                    .h(px(22.0))
                    .flex_none()
                    .rounded(px(5.0))
                    .hover(|s| s.bg(palette.surface_hover))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.password_visible = !this.password_visible;
                        window.focus(&this.focus_handle, cx);
                        cx.notify();
                    }))
                    .child(
                        svg()
                            .path(icon)
                            .size(px(14.0))
                            .text_color(palette.text_muted),
                    ),
            )
        })
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.value[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .or_else(|| self.marked_range.clone())
            .unwrap_or_else(|| self.selected_range.clone());
        self.replace_range_utf8(range, new_text, window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        self.reset_caret_blink(cx);
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .or_else(|| self.marked_range.clone())
            .unwrap_or_else(|| self.selected_range.clone());
        let range = self.clamped_range(range);
        let clean: String = new_text
            .chars()
            .filter(|c| *c != '\n' && *c != '\r')
            .collect();

        if self.marked_range.is_none() {
            self.push_undo();
        }
        self.value.replace_range(range.clone(), &clean);
        if clean.is_empty() {
            self.marked_range = None;
        } else {
            self.marked_range = Some(range.start..range.start + clean.len());
        }
        self.selected_range = new_selected_range_utf16
            .as_ref()
            .map(|r| {
                // Native IME selection offsets are relative to the marked string.
                let offset = |utf16| {
                    let mut units = 0;
                    clean.char_indices().find_map(|(byte, ch)| {
                        if units >= utf16 { Some(byte) } else { units += ch.len_utf16(); None }
                    }).unwrap_or(clean.len())
                };
                (range.start + offset(r.start))..(range.start + offset(r.end))
            })
            .unwrap_or_else(|| {
                let end = range.start + clean.len();
                end..end
            });
        self.selection_reversed = false;
        self.sync_cursor();
        self.emit_change(window, cx);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let last_layout = self.last_layout.as_ref()?;
        let range = self.range_from_utf16(&range_utf16);
        let display_text = if self.is_masked() {
            "•".repeat(self.value.chars().count())
        } else {
            self.value.clone()
        };
        let d_start = self.value_offset_to_display(range.start, &display_text);
        let d_end = self.value_offset_to_display(range.end, &display_text);
        let start_x = last_layout.x_for_index(d_start) - self.scroll_offset;
        let end_x = last_layout.x_for_index(d_end) - self.scroll_offset;
        Some(Bounds::from_corners(
            point(bounds.left() + start_x, bounds.top()),
            point(bounds.left() + end_x, bounds.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let utf8 = self.index_for_mouse_position(position);
        Some(self.offset_to_utf16(utf8))
    }
}

struct TextInputElement {
    input: Entity<TextInput>,
    palette: Palette,
}

struct PrepaintState {
    line: Option<ShapedLine>,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
    scroll_offset: Pixels,
    hitbox: Hitbox,
}

impl Element for TextInputElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = gpui::relative(1.0).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let is_focused = input.focus_handle.is_focused(window) && !input.disabled;
        let is_empty = input.value.is_empty();

        let (display_text, text_color) = if is_empty {
            (
                SharedString::from(input.placeholder.clone()),
                self.palette.text_subtle,
            )
        } else if input.is_masked() {
            (
                SharedString::from("•".repeat(input.value.chars().count())),
                self.palette.text,
            )
        } else {
            (SharedString::from(input.value.clone()), self.palette.text)
        };

        let runs = if !is_empty {
            if let Some(marked) = &input.marked_range {
                let d_start = input.value_offset_to_display(marked.start, &display_text);
                let d_end = input.value_offset_to_display(marked.end, &display_text);
                let mut runs = Vec::new();
                if d_start > 0 {
                    runs.push(TextRun {
                        len: d_start,
                        font: style.font(),
                        color: text_color.into(),
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    });
                }
                if d_end > d_start {
                    runs.push(TextRun {
                        len: d_end - d_start,
                        font: style.font(),
                        color: text_color.into(),
                        background_color: None,
                        underline: Some(UnderlineStyle {
                            color: Some(self.palette.accent.into()),
                            thickness: px(1.0),
                            wavy: false,
                        }),
                        strikethrough: None,
                    });
                }
                if d_end < display_text.len() {
                    runs.push(TextRun {
                        len: display_text.len() - d_end,
                        font: style.font(),
                        color: text_color.into(),
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    });
                }
                runs
            } else {
                vec![TextRun {
                    len: display_text.len(),
                    font: style.font(),
                    color: text_color.into(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                }]
            }
        } else {
            vec![TextRun {
                len: display_text.len(),
                font: style.font(),
                color: text_color.into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            }]
        };

        let line = if display_text.is_empty() {
            None
        } else {
            Some(
                window
                    .text_system()
                    .shape_line(display_text.clone(), font_size, &runs, None),
            )
        };

        let caret_display = if is_empty {
            0
        } else {
            input.value_offset_to_display(input.cursor_offset(), &display_text)
        };
        let caret_x = if is_empty {
            px(0.0)
        } else {
            line.as_ref()
                .map(|l| l.x_for_index(caret_display))
                .unwrap_or(px(0.0))
        };

        // Keep the active caret scrolled inside the visible horizontal viewport.
        let mut scroll_offset = if is_empty {
            px(0.0)
        } else {
            input.scroll_offset
        };
        let viewport_w = (bounds.size.width - px(4.0)).max(px(1.0));
        if caret_x - scroll_offset > viewport_w {
            scroll_offset = caret_x - viewport_w;
        } else if caret_x < scroll_offset {
            scroll_offset = caret_x;
        }
        if let Some(ref shaped) = line {
            let max_scroll = (shaped.width - viewport_w).max(px(0.0));
            if scroll_offset > max_scroll {
                scroll_offset = max_scroll;
            }
        }
        if scroll_offset < px(0.0) {
            scroll_offset = px(0.0);
        }

        let (cursor, selection) = if is_focused {
            if !is_empty && !input.selected_range.is_empty() {
                let d_start =
                    input.value_offset_to_display(input.selected_range.start, &display_text);
                let d_end = input.value_offset_to_display(input.selected_range.end, &display_text);
                let sx = line
                    .as_ref()
                    .map(|l| l.x_for_index(d_start))
                    .unwrap_or(px(0.0))
                    - scroll_offset;
                let ex = line
                    .as_ref()
                    .map(|l| l.x_for_index(d_end))
                    .unwrap_or(px(0.0))
                    - scroll_offset;
                (
                    None,
                    Some(
                        fill(
                            Bounds::from_corners(
                                point(bounds.left() + sx, bounds.top() + px(1.0)),
                                point(bounds.left() + ex, bounds.bottom() - px(1.0)),
                            ),
                            self.palette.selection_bg(),
                        )
                        .corner_radii(px(3.0)),
                    ),
                )
            } else {
                // Do not paint the empty caret over the placeholder's first pixel.
                // The text origin stays identical before and after focus.
                let cx_pos = caret_x - scroll_offset - if is_empty { px(2.0) } else { px(0.0) };
                (
                    input.caret_visible.then(|| fill(
                        Bounds::new(
                            point(bounds.left() + cx_pos, bounds.top() + px(1.0)),
                            size(px(1.5), (bounds.size.height - px(2.0)).max(px(12.0))),
                        ),
                        self.palette.accent,
                    )),
                    None,
                )
            }
        } else {
            (None, None)
        };

        let hitbox = window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal);

        PrepaintState {
            line,
            cursor,
            selection,
            scroll_offset,
            hitbox,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.input.update(cx, |input, cx| input.observe_caret_focus(window, cx));
        let focus_handle = self.input.read(cx).focus_handle.clone();
        let disabled = self.input.read(cx).disabled;
        if !disabled {
            window.set_cursor_style(CursorStyle::IBeam, &prepaint.hitbox);
            window.handle_input(
                &focus_handle,
                ElementInputHandler::new(bounds, self.input.clone()),
                cx,
            );
        }

        // A selection gesture belongs to the input until mouse-up, even outside its
        // hitbox. Div::on_mouse_move only receives moves while hovered.
        let input = self.input.downgrade();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase.bubble() {
                let _ = input.update(cx, |input, cx| {
                    input.handle_mouse_move(event, window, cx);
                });
            }
        });
        let input = self.input.downgrade();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase.bubble() && event.button == MouseButton::Left {
                let _ = input.update(cx, |input, cx| {
                    input.handle_mouse_up(event, window, cx);
                });
            }
        });

        if let Some(selection) = prepaint.selection.take() {
            window.paint_quad(selection);
        }
        let line = prepaint.line.take();
        if let Some(ref shaped) = line {
            let line_height = window.line_height();
            let origin = point(bounds.left() - prepaint.scroll_offset, bounds.top());
            let _ = shaped.paint(origin, line_height, gpui::TextAlign::Left, None, window, cx);
        }
        if let Some(cursor) = prepaint.cursor.take() {
            window.paint_quad(cursor);
        }

        self.input.update(cx, |input, _| {
            input.last_layout = line;
            input.last_bounds = Some(bounds);
            input.scroll_offset = prepaint.scroll_offset;
        });
    }
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = active_palette(cx);
        self.render_styled(palette, window, cx)
    }
}

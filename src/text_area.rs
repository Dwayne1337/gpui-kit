//! Multiline text editing with native IME, selection, clipboard, and undo/redo.
use std::ops::Range;

use crate::{Palette, ScrollbarState, active_palette, horizontal_scrollbar, vertical_scrollbar};
use gpui::{
    App, Bounds, Context, CursorStyle, Element, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, FocusHandle, Focusable, GlobalElementId, Hitbox, InspectorElementId,
    KeyDownEvent, LayoutId, MouseButton, Pixels, Point, Render, ScrollHandle, ShapedLine,
    SharedString, Style, TextRun, UTF16Selection, UnderlineStyle, Window, div, fill, point,
    prelude::*, px, size,
};

type ChangeCallback = Box<dyn Fn(&str, &mut Window, &mut Context<TextArea>)>;

#[derive(Clone, Debug, PartialEq)]
struct Snapshot {
    text: String,
    selection: Range<usize>,
    reversed: bool,
}

/// A multiline input entity. Unlike `TextInput`, line breaks are preserved.
///
/// Give the entity a bounded parent height to enable both scrollbars. Selection
/// offsets exposed by `select_range` are UTF-8 bytes; native IME uses UTF-16.
/// `set_value` is silent, while user edits invoke `on_change`.
pub struct TextArea {
    value: String,
    placeholder: String,
    selection: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    focus: FocusHandle,
    drag_anchor: Option<usize>,
    scroll: ScrollHandle,
    vertical: ScrollbarState,
    horizontal: ScrollbarState,
    lines: Vec<Line>,
    viewport: Bounds<Pixels>,
    reveal_cursor: bool,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    monospace: bool,
    line_numbers: bool,
    tab_size: Option<usize>,
    auto_indent: bool,
    disabled: bool,
    invalid: bool,
    on_change: Option<ChangeCallback>,
}

impl TextArea {
    pub fn new(placeholder: impl Into<String>, cx: &mut Context<Self>) -> Self {
        crate::text_editing::init(cx);
        Self {
            value: String::new(),
            placeholder: placeholder.into(),
            selection: 0..0,
            reversed: false,
            marked: None,
            focus: cx.focus_handle(),
            drag_anchor: None,
            scroll: ScrollHandle::new(),
            vertical: ScrollbarState::default(),
            horizontal: ScrollbarState::default(),
            lines: vec![],
            viewport: Bounds::default(),
            reveal_cursor: false,
            undo: vec![],
            redo: vec![],
            monospace: false,
            line_numbers: false,
            tab_size: None,
            auto_indent: false,
            disabled: false,
            invalid: false,
            on_change: None,
        }
    }
    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.value = normalize_newlines(&value.into());
        self.selection = self.value.len()..self.value.len();
        self
    }
    pub fn monospace(mut self, enabled: bool) -> Self {
        self.monospace = enabled;
        self
    }
    pub fn line_numbers(mut self, enabled: bool) -> Self {
        self.line_numbers = enabled;
        self
    }
    /// Capture Tab to insert spaces. Omitted by default so Tab can move focus.
    pub fn tab_size(mut self, spaces: usize) -> Self {
        self.tab_size = Some(spaces.clamp(1, 8));
        self
    }
    /// Preserve leading indentation when inserting a line break.
    pub fn auto_indent(mut self, enabled: bool) -> Self {
        self.auto_indent = enabled;
        self
    }
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        cx.notify();
    }
    pub fn set_invalid(&mut self, invalid: bool, cx: &mut Context<Self>) {
        self.invalid = invalid;
        cx.notify();
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
    pub fn on_change(
        mut self,
        f: impl Fn(&str, &mut Window, &mut Context<Self>) + 'static,
    ) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }
    pub fn text(&self) -> &str {
        &self.value
    }
    pub fn selected_text(&self) -> &str {
        &self.value[self.selection.clone()]
    }
    pub fn set_value(&mut self, value: impl Into<String>, cx: &mut Context<Self>) {
        self.value = normalize_newlines(&value.into());
        self.selection = self.value.len()..self.value.len();
        self.reversed = false;
        self.marked = None;
        self.undo.clear();
        self.redo.clear();
        self.drag_anchor = None;
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.reveal_cursor = false;
        cx.notify();
    }
    pub fn select_range(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        self.selection = self.clamp_range(range);
        self.reversed = false;
        self.marked = None;
        self.reveal_cursor = true;
        cx.notify();
    }
    fn caret(&self) -> usize {
        if self.reversed {
            self.selection.start
        } else {
            self.selection.end
        }
    }
    fn floor(&self, mut i: usize) -> usize {
        i = i.min(self.value.len());
        while !self.value.is_char_boundary(i) {
            i -= 1;
        }
        i
    }
    fn clamp_range(&self, range: Range<usize>) -> Range<usize> {
        let a = self.floor(range.start);
        let b = self.floor(range.end);
        a.min(b)..a.max(b)
    }
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            text: self.value.clone(),
            selection: self.selection.clone(),
            reversed: self.reversed,
        }
    }
    fn checkpoint(&mut self) {
        let snapshot = self.snapshot();
        if self.undo.last() != Some(&snapshot) {
            self.undo.push(snapshot);
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
    }
    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reveal_cursor = true;
        if let Some(callback) = self.on_change.take() {
            callback(&self.value, window, cx);
            self.on_change = Some(callback);
        }
        cx.notify();
    }
    fn replace(
        &mut self,
        range: Range<usize>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        if self.marked.is_none() {
            self.checkpoint();
        }
        let range = self.clamp_range(range);
        let text = normalize_newlines(text);
        self.value.replace_range(range.clone(), &text);
        let end = range.start + text.len();
        self.selection = end..end;
        self.reversed = false;
        self.marked = None;
        self.changed(window, cx);
    }
    fn move_to(&mut self, next: usize, extend: bool) {
        let next = self.floor(next);
        let anchor = if self.reversed {
            self.selection.end
        } else {
            self.selection.start
        };
        if extend {
            self.selection = anchor.min(next)..anchor.max(next);
            self.reversed = next < anchor;
        } else {
            self.selection = next..next;
            self.reversed = false;
        }
        self.reveal_cursor = true;
    }
    fn prev(&self, i: usize) -> usize {
        self.value[..self.floor(i)]
            .char_indices()
            .next_back()
            .map(|(i, _)| i)
            .unwrap_or(0)
    }
    fn next(&self, i: usize) -> usize {
        let i = self.floor(i);
        self.value[i..]
            .chars()
            .next()
            .map(|c| i + c.len_utf8())
            .unwrap_or(i)
    }
    fn line_start(&self, i: usize) -> usize {
        self.value[..self.floor(i)]
            .rfind('\n')
            .map(|i| i + 1)
            .unwrap_or(0)
    }
    fn line_end(&self, i: usize) -> usize {
        let i = self.floor(i);
        self.value[i..]
            .find('\n')
            .map(|n| i + n)
            .unwrap_or(self.value.len())
    }
    fn prev_word(&self, i: usize) -> usize {
        let mut i = self.floor(i);
        while i > 0
            && self.value[..i]
                .chars()
                .next_back()
                .is_some_and(char::is_whitespace)
        {
            i = self.prev(i);
        }
        let word = self.value[..i]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_');
        while i > 0
            && self.value[..i]
                .chars()
                .next_back()
                .is_some_and(|c| !c.is_whitespace() && (c.is_alphanumeric() || c == '_') == word)
        {
            i = self.prev(i);
        }
        i
    }
    fn next_word(&self, i: usize) -> usize {
        let mut i = self.floor(i);
        let word = self.value[i..]
            .chars()
            .next()
            .is_some_and(|c| c.is_alphanumeric() || c == '_');
        while i < self.value.len()
            && self.value[i..]
                .chars()
                .next()
                .is_some_and(|c| !c.is_whitespace() && (c.is_alphanumeric() || c == '_') == word)
        {
            i = self.next(i);
        }
        while i < self.value.len()
            && self.value[i..]
                .chars()
                .next()
                .is_some_and(char::is_whitespace)
        {
            i = self.next(i);
        }
        i
    }
    fn vertical_move(&self, down: bool) -> usize {
        let caret = self.caret();
        let start = self.line_start(caret);
        let column = self.value[start..caret].chars().count();
        let target = if down {
            let end = self.line_end(caret);
            if end == self.value.len() {
                return end;
            }
            end + 1
        } else {
            if start == 0 {
                return 0;
            }
            self.line_start(start - 1)
        };
        let end = self.line_end(target);
        target
            + self.value[target..end]
                .char_indices()
                .nth(column)
                .map(|(i, _)| i)
                .unwrap_or(end - target)
    }
    fn history(&mut self, redo: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let previous = if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        };
        if let Some(previous) = previous {
            let current = self.snapshot();
            if redo {
                self.undo.push(current);
            } else {
                self.redo.push(current);
            }
            self.value = previous.text;
            self.selection = previous.selection;
            self.reversed = previous.reversed;
            self.marked = None;
            self.changed(window, cx);
        }
    }
    fn index_at(&self, position: Point<Pixels>) -> usize {
        let Some(line) = self
            .lines
            .iter()
            .find(|line| position.y < line.bounds.bottom())
            .or(self.lines.last())
        else {
            return 0;
        };
        (line.start
            + line
                .shaped
                .closest_index_for_x(position.x - line.bounds.left()))
        .min(self.value.len())
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let cmd = key.modifiers.platform || key.modifiers.control;
        let shift = key.modifiers.shift;
        let alt = key.modifiers.alt;
        let caret = self.caret();
        if cmd {
            match key.key.as_str() {
                "a" => {
                    self.selection = 0..self.value.len();
                    self.reversed = false;
                    cx.notify();
                }
                "c" => {
                    if !self.selection.is_empty() {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                            self.selected_text().to_owned(),
                        ));
                    }
                }
                "x" => {
                    if !self.disabled && !self.selection.is_empty() {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                            self.selected_text().to_owned(),
                        ));
                        self.replace(self.selection.clone(), "", window, cx);
                    }
                }
                "v" => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text()) {
                        self.replace(self.selection.clone(), &text, window, cx);
                    }
                }
                "z" => self.history(shift, window, cx),
                "left" => {
                    self.move_to(self.line_start(caret), shift);
                    cx.notify();
                }
                "right" => {
                    self.move_to(self.line_end(caret), shift);
                    cx.notify();
                }
                "up" => {
                    self.move_to(0, shift);
                    cx.notify();
                }
                "down" => {
                    self.move_to(self.value.len(), shift);
                    cx.notify();
                }
                "backspace" => {
                    let range = if self.selection.is_empty() {
                        self.line_start(caret)..caret
                    } else {
                        self.selection.clone()
                    };
                    self.replace(range, "", window, cx);
                }
                _ => return,
            }
            cx.stop_propagation();
            return;
        }
        match key.key.as_str() {
            "backspace" | "delete" => {
                let range = if !self.selection.is_empty() {
                    self.selection.clone()
                } else if key.key == "backspace" {
                    (if alt {
                        self.prev_word(caret)
                    } else {
                        self.prev(caret)
                    })..caret
                } else {
                    caret..if alt {
                        self.next_word(caret)
                    } else {
                        self.next(caret)
                    }
                };
                if !range.is_empty() {
                    self.replace(range, "", window, cx);
                }
            }
            "enter" => {
                let indent = if self.auto_indent {
                    self.value[self.line_start(caret)..caret]
                        .chars()
                        .take_while(|c| *c == ' ' || *c == '\t')
                        .collect::<String>()
                } else {
                    String::new()
                };
                self.replace(self.selection.clone(), &format!("\n{indent}"), window, cx);
            }
            "tab" if !shift && self.tab_size.is_some() => self.replace(
                self.selection.clone(),
                &" ".repeat(self.tab_size.unwrap()),
                window,
                cx,
            ),
            "left" => self.move_to(
                if !shift && !self.selection.is_empty() {
                    self.selection.start
                } else if alt {
                    self.prev_word(caret)
                } else {
                    self.prev(caret)
                },
                shift,
            ),
            "right" => self.move_to(
                if !shift && !self.selection.is_empty() {
                    self.selection.end
                } else if alt {
                    self.next_word(caret)
                } else {
                    self.next(caret)
                },
                shift,
            ),
            "up" => self.move_to(self.vertical_move(false), shift),
            "down" => self.move_to(self.vertical_move(true), shift),
            "home" => self.move_to(self.line_start(caret), shift),
            "end" => self.move_to(self.line_end(caret), shift),
            // Tab is deliberately left to the application's focus traversal.
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
    fn utf16(&self, byte: usize) -> usize {
        self.value[..self.floor(byte)].encode_utf16().count()
    }
    fn bytes(&self, range: Range<usize>) -> Range<usize> {
        let a = offset_from_utf16(&self.value, range.start);
        let b = offset_from_utf16(&self.value, range.end);
        a.min(b)..a.max(b)
    }
}
fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}
fn offset_from_utf16(text: &str, utf16: usize) -> usize {
    let mut count = 0;
    for (i, c) in text.char_indices() {
        if count + c.len_utf16() > utf16 {
            return i;
        }
        count += c.len_utf16();
    }
    text.len()
}
impl Focusable for TextArea {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl EntityInputHandler for TextArea {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.bytes(range);
        *actual = Some(self.utf16(range.start)..self.utf16(range.end));
        Some(self.value[range].to_owned())
    }
    fn selected_text_range(
        &mut self,
        _ignore_disabled: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.utf16(self.selection.start)..self.utf16(self.selection.end),
            reversed: self.reversed,
        })
    }
    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked
            .as_ref()
            .map(|r| self.utf16(r.start)..self.utf16(r.end))
    }
    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range
            .map(|r| self.bytes(r))
            .or(self.marked.clone())
            .unwrap_or(self.selection.clone());
        self.replace(range, text, window, cx);
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        let range = range
            .map(|r| self.bytes(r))
            .or(self.marked.clone())
            .unwrap_or(self.selection.clone());
        if self.marked.is_none() {
            self.checkpoint();
        }
        let range = self.clamp_range(range);
        let text = normalize_newlines(text);
        let start = range.start;
        self.value.replace_range(range, &text);
        self.marked = (!text.is_empty()).then_some(start..start + text.len());
        self.selection = selected
            .map(|r| {
                start + offset_from_utf16(&text, r.start)..start + offset_from_utf16(&text, r.end)
            })
            .unwrap_or(start + text.len()..start + text.len());
        self.reversed = false;
        self.changed(window, cx);
    }
    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.bytes(range);
        let line = self.lines.iter().find(|line| {
            range.start >= line.start && range.start <= line.start + line.shaped.len()
        })?;
        let start = range.start - line.start;
        let end = (range.end - line.start).min(line.shaped.len());
        let x = line.shaped.x_for_index(start);
        let width = (line.shaped.x_for_index(end) - x).max(px(1.));
        Some(Bounds::new(
            point(line.bounds.left() + x, line.bounds.top()),
            size(width, line.bounds.size.height),
        ))
    }
    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.utf16(self.index_at(position)))
    }
}
#[derive(Clone)]
struct Line {
    start: usize,
    shaped: ShapedLine,
    bounds: Bounds<Pixels>,
}
struct AreaElement {
    area: Entity<TextArea>,
    palette: Palette,
}
struct Layout {
    lines: Vec<Line>,
    gutter: Pixels,
    number_font: gpui::Font,
}
struct Paint {
    hitbox: Hitbox,
}
impl Element for AreaElement {
    type RequestLayoutState = Layout;
    type PrepaintState = Paint;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Layout) {
        let area = self.area.read(cx);
        let font = window.text_style().font();
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let gutter = if area.line_numbers {
            px((area.value.lines().count().max(10).to_string().len() as f32) * 8. + 18.)
        } else {
            px(0.)
        };
        let mut start = 0;
        let mut width = px(0.);
        let mut lines = vec![];
        let display = if area.value.is_empty() {
            area.placeholder.as_str()
        } else {
            area.value.as_str()
        };
        for text in display.split('\n') {
            let color = if area.value.is_empty() {
                self.palette.text_subtle
            } else {
                self.palette.text
            };
            let mut runs = vec![];
            let mut points = vec![0, text.len()];
            if let Some(marked) = &area.marked {
                points.push(marked.start.saturating_sub(start).min(text.len()));
                points.push(marked.end.saturating_sub(start).min(text.len()));
            }
            points.sort_unstable();
            points.dedup();
            for pair in points.windows(2) {
                runs.push(TextRun {
                    len: pair[1] - pair[0],
                    font: font.clone(),
                    color: color.into(),
                    background_color: None,
                    underline: area
                        .marked
                        .as_ref()
                        .filter(|r| r.start < start + pair[1] && r.end > start + pair[0])
                        .map(|_| UnderlineStyle {
                            color: Some(self.palette.accent.into()),
                            thickness: px(1.),
                            wavy: false,
                        }),
                    strikethrough: None,
                });
            }
            let shaped = window.text_system().shape_line(
                SharedString::from(text.to_owned()),
                font_size,
                &runs,
                None,
            );
            width = width.max(shaped.width);
            lines.push(Line {
                start,
                shaped,
                bounds: Bounds::default(),
            });
            start += text.len() + 1;
        }
        let mut style = Style::default();
        style.size.width = (width + gutter + px(26.))
            .max(area.viewport.size.width - px(12.))
            .into();
        style.size.height = px(lines.len().max(1) as f32 * 20. + 20.).into();
        (
            window.request_layout(style, [], cx),
            Layout {
                lines,
                gutter,
                number_font: font,
            },
        )
    }
    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut Layout,
        window: &mut Window,
        _cx: &mut App,
    ) -> Paint {
        Paint {
            hitbox: window.insert_hitbox(_bounds, gpui::HitboxBehavior::Normal),
        }
    }
    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Layout,
        paint: &mut Paint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let area = self.area.read(cx);
        let focused = area.focus.is_focused(window);
        let selection = area.selection.clone();
        let caret = area.caret();
        let numbers = area.line_numbers;
        let disabled = area.disabled;
        let focus = area.focus.clone();
        let placeholder = area.value.is_empty();
        if !disabled {
            window.set_cursor_style(CursorStyle::IBeam, &paint.hitbox);
            window.handle_input(
                &focus,
                ElementInputHandler::new(bounds, self.area.clone()),
                cx,
            );
        }
        for (i, line) in layout.lines.iter_mut().enumerate() {
            let origin = point(
                bounds.left() + layout.gutter + px(12.),
                bounds.top() + px(10. + i as f32 * 20.),
            );
            line.bounds = Bounds::new(origin, size(line.shaped.width, px(20.)));
            let len = if placeholder { 0 } else { line.shaped.len() };
            let end = line.start + len;
            if selection.start <= end && selection.end > line.start {
                let start = line
                    .shaped
                    .x_for_index(selection.start.saturating_sub(line.start).min(len));
                let mut end_x = line
                    .shaped
                    .x_for_index(selection.end.saturating_sub(line.start).min(len));
                if selection.end > end {
                    end_x += px(7.);
                }
                window.paint_quad(fill(
                    Bounds::new(
                        point(origin.x + start, origin.y),
                        size((end_x - start).max(px(1.)), px(20.)),
                    ),
                    self.palette.selection_bg(),
                ));
            }
            if numbers {
                let text = SharedString::from((i + 1).to_string());
                let font_size = window.text_style().font_size.to_pixels(window.rem_size());
                let number = window.text_system().shape_line(
                    text.clone(),
                    font_size,
                    &[TextRun {
                        len: text.len(),
                        font: layout.number_font.clone(),
                        color: self.palette.text_subtle.into(),
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    }],
                    None,
                );
                let _ = number.paint(
                    point(
                        bounds.left() + layout.gutter - number.width - px(2.),
                        origin.y,
                    ),
                    px(20.),
                    gpui::TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
            let _ = line
                .shaped
                .paint(origin, px(20.), gpui::TextAlign::Left, None, window, cx);
            if focused && selection.is_empty() && caret >= line.start && caret <= end && !disabled {
                window.paint_quad(fill(
                    Bounds::new(
                        point(
                            origin.x + line.shaped.x_for_index(caret - line.start),
                            origin.y + px(2.),
                        ),
                        size(px(1.5), px(16.)),
                    ),
                    self.palette.accent,
                ));
            }
        }
        self.area.update(cx, |area, cx| {
            area.lines = layout.lines.clone();
            if area.reveal_cursor {
                area.reveal_cursor = false;
                if let Some(line) = area
                    .lines
                    .iter()
                    .find(|l| caret >= l.start && caret <= l.start + l.shaped.len())
                {
                    let cursor = point(
                        line.bounds.left() + line.shaped.x_for_index(caret - line.start),
                        line.bounds.top(),
                    );
                    let view = area.viewport;
                    if view.size.width > px(0.) && view.size.height > px(0.) {
                        let offset = area.scroll.offset();
                        let mut next = offset;
                        if cursor.y < view.top() + px(8.) {
                            next.y += view.top() + px(8.) - cursor.y;
                        } else if cursor.y + px(24.) > view.bottom() {
                            next.y -= cursor.y + px(24.) - view.bottom();
                        }
                        if cursor.x < view.left() + px(8.) {
                            next.x += view.left() + px(8.) - cursor.x;
                        } else if cursor.x + px(12.) > view.right() {
                            next.x -= cursor.x + px(12.) - view.right();
                        }
                        if next != offset {
                            let area = cx.entity().downgrade();
                            cx.defer(move |cx| {
                                let _ = area.update(cx, |area, cx| {
                                    area.scroll.set_offset(next);
                                    cx.notify();
                                });
                            });
                        }
                    }
                }
            }
        });
    }
}
impl Render for TextArea {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = active_palette(cx);
        let entity = cx.entity();
        let viewport = gpui::canvas(
            move |bounds, _, _| bounds,
            move |bounds, _, _, cx| entity.update(cx, |area, _| area.viewport = bounds),
        )
        .absolute()
        .inset_0();
        div()
            .id("velorra-text-area")
            .track_focus(&self.focus)
            .key_context("VelorraTextArea")
            .on_action(
                cx.listener(|input, _: &crate::text_editing::Undo, window, cx| {
                    input.key(&crate::text_editing::event("cmd-z"), window, cx)
                }),
            )
            .on_action(
                cx.listener(|input, _: &crate::text_editing::Redo, window, cx| {
                    input.key(&crate::text_editing::event("cmd-shift-z"), window, cx)
                }),
            )
            .on_action(
                cx.listener(|input, _: &crate::text_editing::Backspace, window, cx| {
                    input.key(&crate::text_editing::event("backspace"), window, cx)
                }),
            )
            .on_action(
                cx.listener(|input, _: &crate::text_editing::Delete, window, cx| {
                    input.key(&crate::text_editing::event("delete"), window, cx)
                }),
            )
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .rounded(px(8.))
            .border_1()
            .border_color(if self.invalid {
                p.danger
            } else if self.focus.is_focused(window) {
                p.accent
            } else {
                p.border
            })
            .bg(p.surface)
            .overflow_hidden()
            .text_size(px(12.))
            .line_height(px(20.))
            .when(self.monospace, |d| d.font_family("Menlo"))
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|area, e: &gpui::MouseDownEvent, window, cx| {
                    if area.disabled {
                        return;
                    }
                    window.focus(&area.focus, cx);
                    let pos = area.index_at(e.position);
                    if e.click_count >= 3 {
                        let start = area.line_start(pos);
                        let end = (area.line_end(pos) + 1).min(area.value.len());
                        area.selection = start..end;
                        area.reversed = false;
                    } else if e.click_count == 2 {
                        let start = area.prev_word(area.next(pos));
                        let end = area.next_word(start);
                        area.selection = start..end;
                        area.reversed = false;
                    } else {
                        area.move_to(pos, e.modifiers.shift);
                    }
                    area.drag_anchor = Some(if area.reversed {
                        area.selection.end
                    } else {
                        area.selection.start
                    });
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|area, e: &gpui::MouseMoveEvent, _, cx| {
                if e.pressed_button == Some(MouseButton::Left)
                    && let Some(anchor) = area.drag_anchor
                {
                    let pos = area.index_at(e.position);
                    area.selection = anchor.min(pos)..anchor.max(pos);
                    area.reversed = pos < anchor;
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|area, _, _, _| area.drag_anchor = None),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|area, _, _, _| area.drag_anchor = None),
            )
            .child(viewport)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("text-area-scroll")
                            .track_scroll(&self.scroll)
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .h_full()
                            .overflow_scroll()
                            .child(AreaElement {
                                area: cx.entity(),
                                palette: p,
                            }),
                    )
                    .child(vertical_scrollbar(
                        "text-area-vertical",
                        &self.scroll,
                        &self.vertical,
                        p,
                        cx,
                    )),
            )
            .child(horizontal_scrollbar(
                "text-area-horizontal",
                &self.scroll,
                &self.horizontal,
                p,
                cx,
            ))
    }
}

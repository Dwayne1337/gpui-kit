use gpui::{
    Bounds, Context, Entity, EntityInputHandler, Focusable, Render, TestAppContext, Window, div,
    point, prelude::*, px,
};
use velorra::TextArea;
use std::{cell::RefCell, rc::Rc};

struct Host {
    area: Entity<TextArea>,
}
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(380.)).h(px(180.)).child(self.area.clone())
    }
}

#[gpui::test]
async fn multiline_selection_clipboard_and_undo(cx: &mut TestAppContext) {
    let (host, cx) = cx.add_window_view(|_, cx| Host {
        area: cx.new(|cx| {
            TextArea::new("Notes", cx)
                .monospace(true)
                .line_numbers(true)
        }),
    });
    let area = host.read_with(cx, |h, _| h.area.clone());
    cx.update(|window, cx| {
        window.focus(&area.read(cx).focus_handle(cx), cx);
        area.update(cx, |a, cx| {
            a.replace_text_in_range(None, "hello\r\n😀 world", window, cx)
        });
    });
    cx.run_until_parked();
    assert_eq!(
        area.read_with(cx, |a, _| a.text().to_owned()),
        "hello\n😀 world"
    );
    cx.simulate_keystrokes("alt-shift-left");
    assert_eq!(
        area.read_with(cx, |a, _| a.selected_text().to_owned()),
        "world"
    );
    cx.simulate_keystrokes("cmd-c cmd-x");
    assert_eq!(area.read_with(cx, |a, _| a.text().to_owned()), "hello\n😀 ");
    cx.simulate_keystrokes("cmd-z");
    assert_eq!(
        area.read_with(cx, |a, _| a.text().to_owned()),
        "hello\n😀 world"
    );
    cx.simulate_keystrokes("cmd-shift-z cmd-v");
    assert_eq!(
        area.read_with(cx, |a, _| a.text().to_owned()),
        "hello\n😀 world"
    );
    cx.simulate_keystrokes("cmd-a enter");
    assert_eq!(area.read_with(cx, |a, _| a.text().to_owned()), "\n");
}

#[gpui::test]
async fn ime_composition_after_emoji_is_relative_and_undoable(cx: &mut TestAppContext) {
    let (host, cx) = cx.add_window_view(|_, cx| Host {
        area: cx.new(|cx| TextArea::new("", cx).with_value("pre😀\n")),
    });
    let area = host.read_with(cx, |h, _| h.area.clone());
    cx.update(|window, cx| {
        area.update(cx, |a, cx| {
            a.replace_and_mark_text_in_range(None, "か", Some(1..1), window, cx);
            assert_eq!(a.marked_text_range(window, cx), Some(6..7));
            a.replace_and_mark_text_in_range(None, "かな", Some(1..1), window, cx);
            assert_eq!(
                a.selected_text_range(false, window, cx).unwrap().range,
                7..7
            );
            a.replace_text_in_range(None, "仮名", window, cx);
            assert_eq!(a.text(), "pre😀\n仮名");
            assert_eq!(a.marked_text_range(window, cx), None);
        });
        window.focus(&area.read(cx).focus_handle(cx), cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("cmd-z");
    assert_eq!(area.read_with(cx, |a, _| a.text().to_owned()), "pre😀\n");
    cx.simulate_keystrokes("cmd-shift-z");
    assert_eq!(
        area.read_with(cx, |a, _| a.text().to_owned()),
        "pre😀\n仮名"
    );
}

#[gpui::test]
async fn utf16_ranges_and_multiline_hit_testing(cx: &mut TestAppContext) {
    let (host, cx) = cx.add_window_view(|_, cx| Host {
        area: cx.new(|cx| {
            TextArea::new("", cx)
                .with_value("a😀\nb")
                .monospace(true)
                .line_numbers(true)
        }),
    });
    let area = host.read_with(cx, |h, _| h.area.clone());
    cx.run_until_parked();
    cx.update(|window, cx| {
        area.update(cx, |a, cx| {
            let mut actual = None;
            assert_eq!(
                a.text_for_range(2..6, &mut actual, window, cx),
                Some("😀\nb".into())
            );
            assert_eq!(actual, Some(1..5));
            let first = a
                .bounds_for_range(0..0, Bounds::default(), window, cx)
                .unwrap();
            let second = a
                .bounds_for_range(4..4, Bounds::default(), window, cx)
                .unwrap();
            assert!(second.top() > first.top());
            assert_eq!(
                a.character_index_for_point(
                    point(second.left(), second.top() + px(5.)),
                    window,
                    cx
                ),
                Some(4)
            );
            a.select_range(2..7, cx);
            assert_eq!(a.selected_text(), "😀\nb");
            a.replace_text_in_range(None, "x\ny", window, cx);
            assert_eq!(a.text(), "ax\ny");
        })
    });
}

#[gpui::test]
async fn disabled_and_programmatic_changes_do_not_emit_user_edits(cx: &mut TestAppContext) {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let events = changes.clone();
    let (host, cx) = cx.add_window_view(move |_, cx| Host {
        area: cx.new(|cx| {
            TextArea::new("", cx)
                .disabled(true)
                .on_change(move |text, _, _| events.borrow_mut().push(text.to_owned()))
        }),
    });
    let area = host.read_with(cx, |h, _| h.area.clone());
    cx.update(|window, cx| {
        area.update(cx, |a, cx| {
            a.set_value("initial\r\nvalue", cx);
            a.replace_text_in_range(None, "blocked", window, cx);
            a.replace_and_mark_text_in_range(None, "blocked", None, window, cx);
            assert_eq!(a.text(), "initial\nvalue");
            assert!(changes.borrow().is_empty());
            a.set_disabled(false, cx);
            a.replace_text_in_range(None, "!", window, cx);
        })
    });
    assert_eq!(changes.borrow().as_slice(), ["initial\nvalue!"]);
}

#[gpui::test]
async fn optional_code_indentation_preserves_multiline_text(cx: &mut TestAppContext) {
    let (host, cx) = cx.add_window_view(|_, cx| Host {
        area: cx.new(|cx| {
            TextArea::new("", cx)
                .with_value("  value")
                .tab_size(2)
                .auto_indent(true)
        }),
    });
    let area = host.read_with(cx, |h, _| h.area.clone());
    cx.update(|window, cx| window.focus(&area.read(cx).focus_handle(cx), cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("enter tab");
    assert_eq!(
        area.read_with(cx, |a, _| a.text().to_owned()),
        "  value\n    "
    );
}

#[gpui::test]
async fn keyboard_navigation_reveals_caret_in_both_scroll_axes(cx: &mut TestAppContext) {
    let (host, cx) = cx.add_window_view(|_, cx| Host {
        area: cx.new(|cx| {
            TextArea::new("", cx)
                .with_value(format!(
                    "{}\n{}",
                    "line\n".repeat(60),
                    "long 🦀 ".repeat(90)
                ))
                .monospace(true)
                .line_numbers(true)
        }),
    });
    let area = host.read_with(cx, |h, _| h.area.clone());
    cx.update(|window, cx| window.focus(&area.read(cx).focus_handle(cx), cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("cmd-down");
    cx.run_until_parked();
    cx.update(|window, cx| {
        area.update(cx, |a, cx| {
            let end = a.text().encode_utf16().count();
            let caret = a
                .bounds_for_range(end..end, Bounds::default(), window, cx)
                .unwrap();
            assert!(
                caret.top() >= px(0.) && caret.bottom() <= px(180.),
                "caret must stay in the vertical viewport: {caret:?}"
            );
            assert!(
                caret.left() >= px(0.) && caret.right() <= px(380.),
                "caret must stay in the horizontal viewport: {caret:?}"
            );
        })
    });
}

gpui::actions!(text_area_test, [UndoGraph, DeleteGraph]);
struct ShortcutHost {
    area: Entity<TextArea>,
    input: Entity<velorra::TextInput>,
    calls: Rc<RefCell<usize>>,
}
impl Render for ShortcutHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context("GraphEditor")
            .w(px(380.))
            .h(px(230.))
            .flex()
            .flex_col()
            .on_action(cx.listener(|this, _: &UndoGraph, _, _| *this.calls.borrow_mut() += 1))
            .on_action(cx.listener(|this, _: &DeleteGraph, _, _| *this.calls.borrow_mut() += 1))
            .child(self.input.clone())
            .child(div().h(px(180.)).child(self.area.clone()))
    }
}

#[gpui::test]
async fn text_editing_shadows_parent_application_shortcuts(cx: &mut TestAppContext) {
    let calls = Rc::new(RefCell::new(0));
    let count = calls.clone();
    let (host, cx) = cx.add_window_view(move |_, cx| ShortcutHost {
        area: cx.new(|cx| TextArea::new("", cx).with_value("multi\nline")),
        input: cx.new(|cx| velorra::TextInput::new("", cx).with_value("single")),
        calls: count,
    });
    cx.update(|_, cx| {
        cx.bind_keys([
            gpui::KeyBinding::new("cmd-z", UndoGraph, Some("GraphEditor")),
            gpui::KeyBinding::new("backspace", DeleteGraph, Some("GraphEditor")),
        ])
    });
    let (input, area) = host.read_with(cx, |h, _| (h.input.clone(), h.area.clone()));
    cx.update(|window, cx| window.focus(&input.read(cx).focus_handle(cx), cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("backspace cmd-z");
    assert_eq!(input.read_with(cx, |i, _| i.text().to_owned()), "single");
    cx.update(|window, cx| window.focus(&area.read(cx).focus_handle(cx), cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("backspace cmd-z cmd-shift-z");
    assert_eq!(area.read_with(cx, |i, _| i.text().to_owned()), "multi\nlin");
    assert_eq!(
        *calls.borrow(),
        0,
        "focused text controls must not invoke graph Undo/Delete"
    );
}

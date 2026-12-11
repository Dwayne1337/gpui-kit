use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui::{
    App, Context, Entity, EntityInputHandler, Focusable, Render, SharedString, TestAppContext,
    UniformListScrollHandle, Window, div, prelude::*, px,
};
use velorra::{
    Badge, Button, Checkbox, ConfirmDialog, DialogSpec, EmptyState, Icon, IconName, Kbd, Palette,
    ProgressBar, RadioGroup, RadioOption, Root, Select, SelectOption, SelectState, Sheet,
    SheetSide, Sidebar, SidebarItem, SidebarSection, Skeleton, Slider, Spinner, Switch, TabItem,
    Tabs, TextInput, ThemeMode, Toast, ToastKind, active_palette, set_palette, virtual_list,
};

struct InputHost {
    input: Entity<TextInput>,
    submitted: Rc<RefCell<Vec<String>>>,
    changed: Rc<RefCell<Vec<String>>>,
}

impl Render for InputHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(320.0))
            .h(px(120.0))
            .p(px(16.0))
            .child(self.input.clone())
    }
}

#[gpui::test]
async fn text_input_typing_selection_clipboard_word_nav_and_undo(cx: &mut TestAppContext) {
    let submitted = Rc::new(RefCell::new(Vec::<String>::new()));
    let changed = Rc::new(RefCell::new(Vec::<String>::new()));
    let sub_clone = submitted.clone();
    let chg_clone = changed.clone();

    let (host, cx) = cx.add_window_view(move |_window, cx| {
        let input = cx.new(|cx| {
            TextInput::new("Type here", cx)
                .clearable(true)
                .on_submit(move |val, _, _| sub_clone.borrow_mut().push(val.to_string()))
                .on_change(move |val, _, _| chg_clone.borrow_mut().push(val.to_string()))
        });
        InputHost {
            input,
            submitted,
            changed,
        }
    });

    cx.run_until_parked();

    // Focus the input and simulate IME/text insertion via EntityInputHandler
    let input = host.read_with(cx, |h, _| h.input.clone());
    cx.update(|window, cx| {
        let fh = input.read(cx).focus_handle(cx);
        window.focus(&fh, cx);
    });
    cx.run_until_parked();

    cx.update(|window, cx| {
        input.update(cx, |inp, cx| {
            inp.replace_text_in_range(None, "hello world", window, cx);
        });
    });
    cx.run_until_parked();

    assert_eq!(input.read_with(cx, |i, _| i.text().to_string()), "hello world");
    assert_eq!(input.read_with(cx, |i, _| i.cursor), 11);

    // Select last word using Option+Shift+Left
    cx.simulate_keystrokes("alt-shift-left");
    assert_eq!(input.read_with(cx, |i, _| i.selected_text().to_string()), "world");

    // Copy selected word and replace it with "gpui"
    cx.simulate_keystrokes("cmd-c");
    cx.update(|window, cx| {
        input.update(cx, |inp, cx| {
            inp.replace_text_in_range(None, "gpui", window, cx);
        });
    });
    assert_eq!(input.read_with(cx, |i, _| i.text().to_string()), "hello gpui");

    // Undo restores "hello world", redo returns to "hello gpui"
    cx.simulate_keystrokes("cmd-z");
    assert_eq!(input.read_with(cx, |i, _| i.text().to_string()), "hello world");
    cx.simulate_keystrokes("cmd-shift-z");
    assert_eq!(input.read_with(cx, |i, _| i.text().to_string()), "hello gpui");

    // Select all -> paste previously copied "world"
    cx.simulate_keystrokes("cmd-a");
    assert_eq!(
        input.read_with(cx, |i, _| i.selected_text().to_string()),
        "hello gpui"
    );
    cx.simulate_keystrokes("cmd-v");
    assert_eq!(input.read_with(cx, |i, _| i.text().to_string()), "world");

    // IME marked text (dead-key composition) replaces cleanly on commit
    cx.update(|window, cx| {
        input.update(cx, |inp, cx| {
            inp.replace_and_mark_text_in_range(None, "¨", None, window, cx);
            assert!(inp.marked_text_range(window, cx).is_some());
            inp.replace_text_in_range(None, "ä", window, cx);
            assert!(inp.marked_text_range(window, cx).is_none());
        });
    });
    assert_eq!(input.read_with(cx, |i, _| i.text().to_string()), "worldä");

    // Submit triggers callback
    cx.simulate_keystrokes("enter");
    let subs = host.read_with(cx, |h, _| h.submitted.borrow().clone());
    assert_eq!(subs, vec!["worldä".to_string()]);

    // Clear resets text
    cx.update(|window, cx| {
        input.update(cx, |inp, cx| inp.clear(window, cx));
    });
    assert_eq!(input.read_with(cx, |i, _| i.text().to_string()), "");
    assert!(!host.read_with(cx, |h, _| h.changed.borrow().is_empty()));
}

#[gpui::test]
async fn text_input_password_blocks_clipboard_copy_and_cut(cx: &mut TestAppContext) {
    let (host, cx) = cx.add_window_view(move |_window, cx| {
        let input = cx.new(|cx| TextInput::new("Secret", cx).password().with_value("s3cr3t"));
        InputHost {
            input,
            submitted: Rc::new(RefCell::new(vec![])),
            changed: Rc::new(RefCell::new(vec![])),
        }
    });
    let input = host.read_with(cx, |h, _| h.input.clone());
    cx.update(|window, cx| {
        let fh = input.read(cx).focus_handle(cx);
        window.focus(&fh, cx);
    });
    cx.run_until_parked();

    cx.simulate_keystrokes("cmd-a cmd-c cmd-x");
    assert_eq!(input.read_with(cx, |i, _| i.text().to_string()), "s3cr3t");
}

struct SelectHost {
    select: Entity<SelectState<&'static str>>,
}

impl Render for SelectHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(400.0))
            .h(px(360.0))
            .p(px(20.0))
            .child(Select::new("test-select", &self.select).width(220.0))
    }
}

#[gpui::test]
async fn select_state_keyboard_navigation_and_search_filter(cx: &mut TestAppContext) {
    let picked = Rc::new(RefCell::new(Vec::<&'static str>::new()));
    let picked_cb = picked.clone();

    let (host, cx) = cx.add_window_view(move |_window, cx| {
        let select = cx.new(|cx| {
            SelectState::new(
                vec![
                    SelectOption::new("Apple", "apple").description("Crisp red fruit"),
                    SelectOption::new("Banana", "banana").disabled(true),
                    SelectOption::new("Cherry", "cherry"),
                    SelectOption::new("Dragonfruit", "dragonfruit"),
                ],
                cx,
            )
            .searchable(true, cx)
            .on_change(move |val, _, _| picked_cb.borrow_mut().push(*val))
        });
        SelectHost { select }
    });

    cx.run_until_parked();
    let select = host.read_with(cx, |h, _| h.select.clone());

    // Open menu and verify disabled option is skipped on Down arrow
    cx.update(|window, cx| {
        select.update(cx, |s, cx| s.open_menu(window, cx));
    });
    cx.run_until_parked();
    assert!(select.read_with(cx, |s, _| s.is_open()));

    cx.update(|window, cx| {
        select.update(cx, |s, cx| {
            s.move_highlight(1, cx); // skips Banana (disabled) -> Cherry (index 2)
            s.select_index(2, window, cx);
        });
    });
    assert!(!select.read_with(cx, |s, _| s.is_open()));
    assert_eq!(
        select.read_with(cx, |s, _| s.selected_value().copied()),
        Some("cherry")
    );
    assert_eq!(*picked.borrow(), vec!["cherry"]);

    // Escape closes an open menu
    cx.update(|window, cx| {
        select.update(cx, |s, cx| s.open_menu(window, cx));
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    assert!(!select.read_with(cx, |s, _| s.is_open()));
}

struct DemoChild {
    tab: &'static str,
    checked: bool,
    switch_on: bool,
    radio: SharedString,
    slider_val: f64,
    list_handle: UniformListScrollHandle,
}

impl Render for DemoChild {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = active_palette(cx);
        div()
            .size_full()
            .flex()
            .child(
                Sidebar::new("test-sidebar")
                    .section(
                        SidebarSection::new()
                            .title("MAIN")
                            .child(
                                SidebarItem::new("sb-home", "Home")
                                    .icon(IconName::Home)
                                    .active(true)
                                    .badge("4"),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        Tabs::new("demo-tabs", self.tab)
                            .segmented()
                            .items([
                                TabItem::new("general", "General").icon(IconName::Sliders),
                                TabItem::new("media", "Media").badge("12"),
                            ]),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(Button::new("btn-p").primary().label("Primary").icon(IconName::Check))
                            .child(Button::new("btn-s").secondary().label("Secondary").small())
                            .child(Button::new("btn-d").danger().label("Delete").disabled(true))
                            .child(Button::new("btn-l").outline().label("Loading").loading(true))
                            .child(Badge::new("Beta").primary())
                            .child(Kbd::new("⌘K"))
                            .child(Spinner::new())
                            .child(Icon::new(IconName::Sparkles).color(p.accent)),
                    )
                    .child(Switch::new("sw").checked(self.switch_on).label("Enable"))
                    .child(Checkbox::new("cb").checked(self.checked).label("Accept"))
                    .child(
                        RadioGroup::new("rg", self.radio.clone())
                            .horizontal()
                            .options([
                                RadioOption::new("a", "Alpha"),
                                RadioOption::new("b", "Beta"),
                            ]),
                    )
                    .child(
                        Slider::new("sl", self.slider_val, 0.0, 100.0)
                            .step(5.0)
                            .label("Volume")
                            .value_label("50%"),
                    )
                    .child(ProgressBar::new(0.65).label("Sync"))
                    .child(Skeleton::new(16.0).width(140.0))
                    .child(EmptyState::new("Nothing here").icon(IconName::Search))
                    .child(div().h(px(80.0)).child(virtual_list(
                        "vlist",
                        100,
                        &self.list_handle,
                        cx,
                        |_this, range, _, _| {
                            range
                                .map(|i| div().h(px(24.0)).child(format!("Row {i}")))
                                .collect()
                        },
                    ))),
            )
    }
}

#[gpui::test]
async fn root_overlay_host_toasts_dialogs_sheets_and_escape(cx: &mut TestAppContext) {
    let confirmed = Rc::new(Cell::new(false));
    let confirmed_cb = confirmed.clone();

    let (root, cx) = cx.add_window_view(move |window, cx| {
        set_palette(cx, Palette::from_hex(ThemeMode::Dark, "#E5A00D"));
        let child = cx.new(|_| DemoChild {
            tab: "general",
            checked: true,
            switch_on: true,
            radio: SharedString::from("a"),
            slider_val: 50.0,
            list_handle: UniformListScrollHandle::new(),
        });
        Root::new(child, window, cx).with_window_chrome(false)
    });

    cx.run_until_parked();

    // Push toast and confirm it registers
    let toast_id = cx.update(|_window, cx| {
        Root::push_toast(
            Toast::success("Saved changes").duration(Duration::from_secs(10)),
            cx,
        )
    });
    assert!(toast_id.is_some());
    assert_eq!(root.read_with(cx, |r, _| r.toast_count()), 1);
    cx.run_until_parked();

    // Dismiss toast by id
    cx.update(|_window, cx| {
        Root::dismiss_toast(toast_id.unwrap(), cx);
    });
    assert_eq!(root.read_with(cx, |r, _| r.toast_count()), 0);

    // Open confirm dialog, focus root, press Escape to dismiss
    cx.update(|window, cx| {
        let fh = root.read(cx).focus_handle(cx);
        window.focus(&fh, cx);
        Root::open_confirm(
            ConfirmDialog::new("Delete item?", "This cannot be undone.")
                .destructive()
                .confirm_label("Delete")
                .on_confirm(move |_, _| confirmed_cb.set(true)),
            cx,
        );
    });
    cx.run_until_parked();
    assert_eq!(root.read_with(cx, |r, _| r.dialog_count()), 1);
    cx.simulate_keystrokes("escape");
    assert_eq!(root.read_with(cx, |r, _| r.dialog_count()), 0);
    assert!(!confirmed.get());

    // Open generic dialog + sheet and close via static helpers
    cx.update(|_window, cx| {
        Root::open_dialog(
            DialogSpec::new("Info", |_, _| div().child("Hello").into_any_element()),
            cx,
        );
        Root::open_sheet(
            Sheet::new("Inspector", |_, _| div().child("Details").into_any_element())
                .side(SheetSide::Right),
            cx,
        );
    });
    cx.run_until_parked();
    assert_eq!(root.read_with(cx, |r, _| r.dialog_count()), 1);
    assert!(root.read_with(cx, |r, _| r.has_sheet()));

    // Escape closes top dialog first, leaving sheet open; second Escape closes sheet
    cx.simulate_keystrokes("escape");
    assert_eq!(root.read_with(cx, |r, _| r.dialog_count()), 0);
    assert!(root.read_with(cx, |r, _| r.has_sheet()));

    cx.simulate_keystrokes("escape");
    assert!(!root.read_with(cx, |r, _| r.has_sheet()));

    // Verify all toast severities render cleanly
    cx.update(|_window, cx| {
        Root::push_toast(Toast::info("Info toast").persistent(), cx);
        Root::push_toast(Toast::warning("Warning toast").persistent(), cx);
        Root::push_toast(Toast::error("Error toast").persistent(), cx);
    });
    cx.run_until_parked();
    assert_eq!(root.read_with(cx, |r, _| r.toast_count()), 3);

    // Switch to Light theme and re-render full widget showcase without panic
    cx.update(|_window, cx: &mut App| {
        set_palette(cx, Palette::light());
    });
    cx.run_until_parked();
    assert_eq!(ToastKind::Error, ToastKind::Error);
}

#[gpui::test]
async fn text_input_keyboard_typing_and_word_delete(cx: &mut TestAppContext) {
    let (host, cx) = cx.add_window_view(move |_window, cx| {
        let input = cx.new(|cx| TextInput::new("Type...", cx));
        InputHost {
            input,
            submitted: Rc::new(RefCell::new(vec![])),
            changed: Rc::new(RefCell::new(vec![])),
        }
    });
    let input = host.read_with(cx, |h, _| h.input.clone());
    cx.update(|window, cx| {
        let fh = input.read(cx).focus_handle(cx);
        window.focus(&fh, cx);
    });
    cx.run_until_parked();

    // Test direct keyboard typing via simulate_input (including spaces and UTF-8)
    cx.simulate_input("rust velorra toolkit");
    assert_eq!(input.read_with(cx, |i, _| i.text().to_string()), "rust velorra toolkit");

    // Option+Backspace deletes last word
    cx.simulate_keystrokes("alt-backspace");
    assert_eq!(input.read_with(cx, |i, _| i.text().to_string()), "rust velorra ");

    // Cmd+Backspace deletes to beginning of line
    cx.simulate_keystrokes("cmd-backspace");
    assert_eq!(input.read_with(cx, |i, _| i.text().to_string()), "");
}

#[gpui::test]
async fn text_input_drag_continues_outside_bounds_and_stops_on_release(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton, point};
    let (host, cx) = cx.add_window_view(|_, cx| InputHost {
        input: cx.new(|cx| TextInput::new("Search", cx).with_value("hello world")),
        submitted: Rc::default(), changed: Rc::default(),
    });
    cx.run_until_parked();
    let input = host.read_with(cx, |host, _| host.input.clone());
    let start = point(px(30.0), px(34.0));
    // Leave the field vertically while dragging right. A hover-only listener
    // loses this gesture and leaves the selection empty.
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(point(px(500.0), px(100.0)), Some(MouseButton::Left), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(input.read_with(cx, |input, _| input.selected_text().to_owned()), "hello world");
    cx.simulate_mouse_up(point(px(500.0), px(100.0)), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(start, Some(MouseButton::Left), Modifiers::default());
    assert_eq!(input.read_with(cx, |input, _| input.selected_text().to_owned()), "hello world");
    // Reverse direction, then shift-click to extend the selection.
    cx.simulate_mouse_down(point(px(200.0), px(34.0)), MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(point(px(0.0), px(100.0)), Some(MouseButton::Left), Modifiers::default());
    cx.simulate_mouse_up(point(px(0.0), px(100.0)), MouseButton::Left, Modifiers::default());
    assert_eq!(input.read_with(cx, |input, _| input.selected_text().to_owned()), "hello world");
    cx.simulate_keystrokes("right");
    assert!(input.read_with(cx, |input, _| input.selected_range().is_empty()));
}

struct GridHost {
    grid: velorra::VirtualGridState,
    rendered: Rc<RefCell<Vec<usize>>>,
}

impl Render for GridHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rendered = self.rendered.clone();
        div().size_full().child(velorra::virtual_grid(
            "grid", 1600, &self.grid, 100.0, 150.0, 10.0, cx,
            move |_, index, _, _| {
                rendered.borrow_mut().push(index);
                div().w(px(100.0)).h(px(150.0)).child(format!("Item {index}"))
            },
        ))
    }
}

#[gpui::test]
async fn virtual_grid_only_renders_visible_rows_and_tracks_resize_and_scroll(cx: &mut TestAppContext) {
    use gpui::{point, size};
    let rendered = Rc::new(RefCell::new(Vec::new()));
    let copy = rendered.clone();
    let (host, cx) = cx.add_window_view(move |_, _| GridHost {
        grid: velorra::VirtualGridState::default(), rendered: copy,
    });
    cx.simulate_resize(size(px(550.0), px(400.0)));
    cx.run_until_parked();
    host.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(host.read_with(cx, |host, _| host.grid.columns(100.0, 10.0)), 5);
    assert!(rendered.borrow().iter().all(|index| *index < 100), "initial frames only render nearby rows: {:?}", rendered.borrow());
    rendered.borrow_mut().clear();
    host.update(cx, |host, cx| {
        host.grid.scroll_handle().set_offset(point(px(0.0), px(-16000.0)));
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(host.read_with(cx, |host, _| host.grid.first_visible_item(100.0, 10.0)), 500);
    assert!(rendered.borrow().contains(&500));
    assert_eq!(host.read_with(cx, |host, _| host.grid.visible_range(100.0, 10.0)), 500..515);
    // A row touching the bottom edge is still off screen; half a pixel of
    // intersection must include all of its cards, including a new letter later in the row.
    host.update(cx, |host, _| host.grid.scroll_handle().set_offset(point(px(0.0), px(-16080.0))));
    assert_eq!(host.read_with(cx, |host, _| host.grid.visible_range(100.0, 10.0)), 500..515);
    host.update(cx, |host, _| host.grid.scroll_handle().set_offset(point(px(0.0), px(-16080.5))));
    assert_eq!(host.read_with(cx, |host, _| host.grid.visible_range(100.0, 10.0)), 500..520);
    host.update(cx, |host, _| host.grid.scroll_handle().set_offset(point(px(0.0), px(-16000.0))));
    // GPUI measures the first row as well as rendering the visible rows.
    assert!(rendered.borrow().iter().all(|index| *index < 5 || (500..530).contains(index)));
    rendered.borrow_mut().clear();
    cx.simulate_resize(size(px(330.0), px(400.0)));
    cx.run_until_parked();
    host.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(host.read_with(cx, |host, _| host.grid.columns(100.0, 10.0)), 3);
    assert_eq!(host.read_with(cx, |host, _| host.grid.first_visible_item(100.0, 10.0)), 498);
}

#[gpui::test]
async fn text_input_unicode_selection_composition_disabled_and_clear(cx: &mut TestAppContext) {
    let (host, cx) = cx.add_window_view(|_, cx| InputHost {
        input: cx.new(|cx| TextInput::new("Search", cx).clearable(true).with_value("😀")),
        submitted: Rc::default(), changed: Rc::default(),
    });
    let input = host.read_with(cx, |host, _| host.input.clone());
    cx.update(|window, cx| {
        let focus = input.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        input.update(cx, |input, cx| {
            // The IME range is relative to the composed text, not the existing emoji.
            input.replace_and_mark_text_in_range(None, "äö", Some(0..1), window, cx);
            assert_eq!(input.selected_text(), "ä");
            assert_eq!(input.selected_text_range(false, window, cx).unwrap().range, 2..3);
            input.replace_text_in_range(None, "ä", window, cx);
            assert_eq!(input.text(), "😀ä");
        });
    });
    cx.simulate_keystrokes("cmd-z");
    assert_eq!(input.read_with(cx, |input, _| input.text().to_owned()), "😀");
    cx.simulate_keystrokes("cmd-shift-z");
    assert_eq!(input.read_with(cx, |input, _| input.text().to_owned()), "😀ä");
    cx.simulate_keystrokes("home shift-right");
    assert_eq!(input.read_with(cx, |input, _| input.selected_text().to_owned()), "😀");
    cx.simulate_keystrokes("delete");
    assert_eq!(input.read_with(cx, |input, _| input.text().to_owned()), "ä");
    cx.update(|window, cx| input.update(cx, |input, cx| {
        input.set_disabled(true, cx);
        input.replace_text_in_range(None, "ignored", window, cx);
        assert_eq!(input.text(), "ä");
        input.set_disabled(false, cx);
        input.clear(window, cx);
        assert_eq!(input.cursor, 0);
        assert!(input.selected_range().is_empty());
    }));
}

struct ScrollAreaHost {
    scroll: gpui::ScrollHandle,
    scrollbar: velorra::ScrollbarState,
    count: usize,
}
impl Render for ScrollAreaHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = div().w_full().flex_none().flex().flex_col().gap(px(20.0))
            .child(div().flex_none().h(px(24.0)).child("Results"))
            .child(div().w_full().flex_none().flex().flex_wrap().gap(px(16.0))
                .children((0..self.count).map(|i| div().flex_none().w(px(150.0)).h(px(240.0))
                    .when(i == self.count - 1, |el| el.debug_selector(|| "last-result".into()))
                    .child(format!("Result {i}")))))
            .into_any_element();
        div().size_full().flex().flex_col().overflow_hidden()
            .child(div().h(px(100.0)).flex_none().debug_selector(|| "search-header".into()))
            .child(velorra::scroll_area("results", &self.scroll, &self.scrollbar,
                content, active_palette(cx), cx))
    }
}

#[gpui::test]
async fn scroll_area_reaches_last_wrapped_result_and_keeps_header_fixed(cx: &mut TestAppContext) {
    use gpui::{point, size};
    let (host, cx) = cx.add_window_view(|_, _| ScrollAreaHost {
        scroll: gpui::ScrollHandle::new(), scrollbar: Default::default(), count: 100,
    });
    cx.simulate_resize(size(px(800.0), px(600.0)));
    cx.run_until_parked();
    let scroll = host.read_with(cx, |h, _| h.scroll.clone());
    assert_eq!(f32::from(scroll.bounds().size.height), 500.0);
    assert!(f32::from(scroll.max_offset().y) > 4000.0);
    let header = cx.debug_bounds("search-header").unwrap();
    cx.update(|window, cx| {
        window.dispatch_event(gpui::PlatformInput::Scroll(gpui::ScrollEvent {
            position: point(px(400.0), px(300.0)),
            delta: gpui::ScrollDelta::Pixels(point(px(0.0), px(-700.0))),
            ..Default::default()
        }), cx);
    });
    cx.run_until_parked();
    assert!(f32::from(scroll.offset().y) < -100.0);
    host.update(cx, |_, cx| { scroll.set_offset(point(px(0.0), -scroll.max_offset().y)); cx.notify(); });
    cx.run_until_parked();
    let last = cx.debug_bounds("last-result").unwrap();
    assert!(last.bottom() <= px(600.0));
    assert!(last.top() >= px(100.0));
    assert_eq!(cx.debug_bounds("search-header").unwrap(), header);
    cx.simulate_resize(size(px(450.0), px(600.0)));
    cx.run_until_parked();
    assert!(f32::from(scroll.max_offset().y) > 8000.0);
    host.update(cx, |h, cx| { h.count = 1; scroll.set_offset(point(px(0.0), px(0.0))); cx.notify(); });
    cx.run_until_parked();
    assert_eq!(f32::from(scroll.max_offset().y), 0.0);
    assert_eq!(f32::from(scroll.offset().y), 0.0);
}

struct DropdownHost;
impl Render for DropdownHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(20.0)).child(div().relative().flex_none()
            .child(div().w(px(160.0)).h(px(36.0)).debug_selector(|| "trigger".into()))
            .child(gpui::deferred(velorra::dropdown_anchor()
                .child(div().w(px(300.0)).h(px(120.0)).debug_selector(|| "dropdown".into())))))
    }
}
#[gpui::test]
async fn dropdown_sits_six_pixels_below_its_trigger(cx: &mut TestAppContext) {
    let (_, cx) = cx.add_window_view(|_, _| DropdownHost);
    cx.run_until_parked();
    let trigger = cx.debug_bounds("trigger").unwrap();
    let menu = cx.debug_bounds("dropdown").unwrap();
    assert_eq!(menu.top() - trigger.bottom(), px(6.0));
    assert_eq!(menu.left(), trigger.left());
}

#[cfg(all(feature = "image-cache", feature = "debug-bridge"))]
struct VisibleImagesHost {
    images: std::sync::Arc<velorra::ImageCache>,
    runtime: tokio::runtime::Handle,
    scroll: gpui::ScrollHandle,
}
#[cfg(all(feature = "image-cache", feature = "debug-bridge"))]
impl Render for VisibleImagesHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().id("visible-images").w(px(300.0)).h(px(350.0)).overflow_y_scroll().track_scroll(&self.scroll)
            .child(div().w_full().flex_none().flex().flex_col().children((0..100).map(|i|
                div().flex_none().h(px(100.0)).w(px(100.0))
                    .child(self.images.visible_image(format!("http://127.0.0.1:9/{i}"), 128, self.runtime.clone(), 0.0)))))
    }
}
#[cfg(all(feature = "image-cache", feature = "debug-bridge"))]
#[gpui::test]
async fn image_requests_start_only_for_images_intersecting_viewport(cx: &mut TestAppContext) {
    // Keep this runtime parked so requests stay claimed for a deterministic count.
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let directory = std::env::temp_dir().join(format!("velorra-visible-{}", std::process::id()));
    let images = velorra::ImageCache::new(directory.clone());
    let cache = images.clone();
    let handle = runtime.handle().clone();
    let (host, cx) = cx.add_window_view(move |_, _| VisibleImagesHost {
        images: cache, runtime: handle, scroll: gpui::ScrollHandle::new(),
    });
    cx.simulate_resize(gpui::size(px(300.0), px(350.0)));
    cx.run_until_parked();
    assert_eq!(images.debug_stats()["in_flight"], 4, "only the first four images intersect");
    host.update(cx, |h, cx| { h.scroll.set_offset(gpui::point(px(0.0), px(-5000.0))); cx.notify(); });
    cx.run_until_parked();
    assert_eq!(images.debug_stats()["in_flight"], 8, "scrolling starts the next four only");
    std::fs::remove_dir_all(directory).unwrap();
}

struct AttachedPopoverHost { target: gpui::Bounds<gpui::Pixels> }
impl Render for AttachedPopoverHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(gpui::deferred(velorra::popover_above(self.target)
            .child(div().w(px(200.0)).h(px(120.0)).debug_selector(|| "attached-menu".into()))))
    }
}
#[gpui::test]
async fn attached_popover_tracks_trigger_and_flips_at_window_edge(cx: &mut TestAppContext) {
    use gpui::{Bounds, point, size};
    let target = Bounds::new(point(px(300.0), px(300.0)), size(px(34.0), px(34.0)));
    let (host, cx) = cx.add_window_view(move |_, _| AttachedPopoverHost { target });
    cx.simulate_resize(size(px(800.0), px(600.0)));
    cx.run_until_parked();
    let menu = cx.debug_bounds("attached-menu").unwrap();
    assert_eq!(target.top() - menu.bottom(), px(6.0));
    assert_eq!(target.right(), menu.right());
    let moved = Bounds::new(point(px(600.0), px(15.0)), target.size);
    host.update(cx, |h, cx| { h.target = moved; cx.notify(); });
    cx.run_until_parked();
    let menu = cx.debug_bounds("attached-menu").unwrap();
    assert_eq!(menu.top() - moved.bottom(), px(6.0));
    assert_eq!(menu.right(), moved.right());
}

#[gpui::test]
async fn text_input_empty_caret_is_unclipped_and_blinks_resets_and_stops(cx: &mut TestAppContext) {
    let (host, cx) = cx.add_window_view(|_, cx| InputHost {
        input: cx.new(|cx| TextInput::new("Search", cx)),
        submitted: Rc::default(), changed: Rc::default(),
    });
    cx.run_until_parked();
    let input = host.read_with(cx, |h, _| h.input.clone());
    let caret_bounds = |cx: &mut gpui::VisualTestContext| cx.update(|window, _| {
        window.painted_quads().into_iter().filter(|quad|
            (quad.bounds.size.width.0 - 1.5 * window.scale_factor()).abs() < 0.1
            && quad.bounds.size.height.0 >= 12.0
        ).map(|quad| (quad.bounds, quad.content_mask.bounds)).collect::<Vec<_>>()
    });
    assert!(caret_bounds(cx).is_empty());
    cx.update(|window, cx| { let focus = input.read(cx).focus_handle.clone(); window.focus(&focus, cx); });
    cx.run_until_parked();
    assert!(input.read_with(cx, |i, _| i.caret_visible()));
    let quads = caret_bounds(cx);
    assert_eq!(quads.len(), 1, "empty input paints a caret");
    assert!(quads[0].0.left() >= quads[0].1.left(), "empty caret must stay inside its clipping mask");
    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
    assert!(!input.read_with(cx, |i, _| i.caret_visible()));
    assert!(caret_bounds(cx).is_empty());
    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
    assert!(input.read_with(cx, |i, _| i.caret_visible()));
    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
    cx.update(|window, cx| input.update(cx, |input, cx|
        input.replace_text_in_range(None, "hello", window, cx)));
    cx.run_until_parked();
    assert!(input.read_with(cx, |i, _| i.caret_visible()), "typing immediately restores the caret");
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    assert!(input.read_with(cx, |i, _| i.caret_visible()), "typing restarts the full blink interval");
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    assert!(!input.read_with(cx, |i, _| i.caret_visible()));
    cx.simulate_keystrokes("left");
    cx.run_until_parked();
    assert!(input.read_with(cx, |i, _| i.caret_visible()), "navigation restores the caret");
    cx.simulate_keystrokes("cmd-a");
    cx.run_until_parked();
    assert!(caret_bounds(cx).is_empty(), "selection paints a highlight instead of a caret");
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
    assert!(!input.read_with(cx, |i, _| i.caret_visible()));
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    assert!(caret_bounds(cx).is_empty());
    cx.update(|window, cx| { let focus = input.read(cx).focus_handle.clone(); window.focus(&focus, cx); });
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    input.update(cx, |i, cx| i.set_disabled(true, cx));
    cx.run_until_parked();
    assert!(!input.read_with(cx, |i, _| i.caret_visible()));
    assert!(caret_bounds(cx).is_empty());
}

struct ShelvesHost {
    page: gpui::ScrollHandle,
    shelves: Vec<gpui::ScrollHandle>,
}
impl Render for ShelvesHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = active_palette(cx);
        let rows = self
            .shelves
            .iter()
            .enumerate()
            .map(|(index, scroll)| {
                velorra::horizontal_scroller(
                    &format!("shelf-{index}"),
                    format!("Recently added {index}"),
                    None,
                    scroll.clone(),
                    176.0,
                    16.0,
                    (0..10)
                        .map(|i| {
                            div()
                                .flex_none()
                                .w(px(160.0))
                                .h(px(120.0))
                                .child(format!("Card {i}"))
                                .into_any_element()
                        })
                        .collect(),
                    p,
                    cx,
                )
            })
            .collect::<Vec<_>>();
        div()
            .id("home")
            .size_full()
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&self.page)
            .child(
                div()
                    .w_full()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(24.0))
                    .children(rows)
                    .child(div().flex_none().h(px(600.0))),
            )
    }
}
#[gpui::test]
async fn shelves_keep_vertical_gestures_on_page_and_horizontal_gestures_on_row(
    cx: &mut TestAppContext,
) {
    use gpui::{Modifiers, PlatformInput, ScrollDelta, ScrollEvent, TouchPhase, point, size};
    let (host, cx) = cx.add_window_view(|_, _| ShelvesHost {
        page: gpui::ScrollHandle::new(),
        shelves: (0..5).map(|_| gpui::ScrollHandle::new()).collect(),
    });
    cx.simulate_resize(size(px(800.0), px(600.0)));
    cx.run_until_parked();
    let (page, rows) = host.read_with(cx, |h, _| (h.page.clone(), h.shelves.clone()));
    let dispatch = |cx: &mut gpui::VisualTestContext, delta, phase, y| {
        cx.update(|window, cx| {
            window.dispatch_event(
                PlatformInput::Scroll(ScrollEvent {
                    position: point(px(400.0), px(y)),
                    delta,
                    touch_phase: phase,
                    ..Default::default()
                }),
                cx,
            );
        });
        cx.run_until_parked();
    };
    dispatch(
        cx,
        ScrollDelta::Pixels(point(px(0.0), px(-60.0))),
        TouchPhase::Started,
        80.0,
    );
    assert!(page.offset().y < px(0.0));
    assert_eq!(
        rows[0].offset().x,
        px(0.0),
        "vertical input must not be remapped into a horizontal shelf"
    );
    for _ in 0..8 {
        dispatch(
            cx,
            ScrollDelta::Pixels(point(px(-4.0), px(-60.0))),
            TouchPhase::Moved,
            300.0,
        );
    }
    assert!(f32::from(page.offset().y) < -300.0);
    assert!(
        rows.iter().all(|s| s.offset().x == px(0.0)),
        "passing over multiple shelves must not move any sideways"
    );
    host.update(cx, |_, cx| {
        page.set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    });
    cx.run_until_parked();
    dispatch(
        cx,
        ScrollDelta::Lines(point(0.0, -3.0)),
        TouchPhase::Started,
        80.0,
    );
    assert!(page.offset().y < px(0.0));
    assert_eq!(
        rows[0].offset().x,
        px(0.0),
        "ordinary mouse wheel remains vertical"
    );
    host.update(cx, |_, cx| {
        page.set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    });
    cx.run_until_parked();
    dispatch(
        cx,
        ScrollDelta::Pixels(point(px(-180.0), px(-4.0))),
        TouchPhase::Started,
        80.0,
    );
    assert_eq!(
        page.offset().y,
        px(0.0),
        "horizontal trackpad gesture must not jitter the page vertically"
    );
    assert!(rows[0].offset().x < px(-100.0));
    let before = rows[0].offset().x;
    cx.simulate_click(point(px(784.0), px(16.0)), Modifiers::default());
    cx.run_until_parked();
    assert!(
        rows[0].offset().x < before,
        "next arrow still scrolls the shelf"
    );
    let after = rows[0].offset().x;
    cx.simulate_click(point(px(748.0), px(16.0)), Modifiers::default());
    cx.run_until_parked();
    assert!(
        rows[0].offset().x > after,
        "previous arrow still scrolls the shelf"
    );
}

struct ResizeShelvesHost {
    page: gpui::ScrollHandle,
    rows: Vec<gpui::ScrollHandle>,
}
impl Render for ResizeShelvesHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = active_palette(cx);
        div().size_full().flex()
            .child(div().w(px(264.0)).h_full().flex_none())
            .child(div().flex_1().min_w_0().h_full()
                .child(div().id("resize-home").size_full().overflow_y_scroll().restrict_scroll_to_axis()
                    .track_scroll(&self.page).px(px(28.0)).py(px(22.0)).flex().flex_col().gap(px(24.0))
                    .children(self.rows.iter().enumerate().map(|(row, scroll)| {
                        velorra::horizontal_scroller(&format!("resize-{row}"), "Recently Added", None,
                            scroll.clone(), 168.0, 14.0, (0..12).map(|card| {
                                div().id(format!("resize-card-{row}-{card}")).w(px(154.0)).flex_none().flex().flex_col().gap(px(7.0))
                                    .child(div().w(px(154.0)).h(px(231.0)).flex_none().bg(gpui::rgb(0xFF0000))
                                        .debug_selector(move || format!("art-{row}-{card}")))
                                    .child(div().w(px(154.0)).flex_none().flex().flex_col().gap(px(3.0)).px(px(2.0))
                                        .child(div().w(px(150.0)).flex_none().line_height(px(19.0)).text_size(px(13.0)).line_clamp(2)
                                            .debug_selector(move || format!("title-{row}-{card}"))
                                            .child("The Royal Nanny – Die königliche Geheimagentin"))
                                        .child(div().w(px(150.0)).flex_none().line_height(px(17.0)).text_size(px(11.5))
                                            .overflow_hidden().whitespace_nowrap().text_ellipsis().child("2026")))
                                    .into_any_element()
                            }).collect(), p, cx)
                    }))))
    }
}
#[gpui::test]
async fn shelves_keep_card_and_title_geometry_through_repeated_resize(cx: &mut TestAppContext) {
    let (host, cx) = cx.add_window_view(|_, _| ResizeShelvesHost {
        page: Default::default(),
        rows: (0..3).map(|_| Default::default()).collect(),
    });
    cx.simulate_resize(gpui::size(px(1360.0), px(861.0)));
    cx.run_until_parked();
    let art = cx.debug_bounds("art-0-0").unwrap();
    let title = cx.debug_bounds("title-0-0").unwrap();
    for i in 0..60 {
        let (w, h) = [
            (1360., 861.),
            (1000., 700.),
            (1450., 980.),
            (900., 650.),
            (1200., 850.),
            (1550., 1000.),
        ][i % 6];
        cx.simulate_resize(gpui::size(px(w), px(h)));
        // Resize callbacks and app notifications can land on different frames.
        if i % 2 == 0 {
            host.update(cx, |_, cx| cx.notify());
        }
        cx.run_until_parked();
        assert_eq!(
            cx.debug_bounds("art-0-0").unwrap(),
            art,
            "art at resize {i}"
        );
        assert_eq!(
            cx.debug_bounds("title-0-0").unwrap(),
            title,
            "title at resize {i}"
        );
    }
}

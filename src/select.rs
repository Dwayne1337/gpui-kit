use std::rc::Rc;

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, RenderOnce, SharedString, Window, anchored, canvas, deferred, div, point,
    prelude::*, px,
};

use crate::{
    components::{Icon, IconSource},
    text_input::TextInput,
    theme::{Palette, Size, active_palette},
};

/// Single option item for [`SelectState`] / [`Select`].
#[derive(Clone, Debug)]
pub struct SelectOption<T> {
    pub label: SharedString,
    pub value: T,
    pub description: Option<SharedString>,
    pub icon: Option<SharedString>,
    pub disabled: bool,
}

impl<T> SelectOption<T> {
    pub fn new(label: impl Into<SharedString>, value: T) -> Self {
        Self {
            label: label.into(),
            value,
            description: None,
            icon: None,
            disabled: false,
        }
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into().0);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

type SelectChangeHandler<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

/// Stateful dropdown / combobox model managing open state, keyboard navigation, optional search
/// filtering, and scroll overflow without caller-managed `expanded: bool` flags.
pub struct SelectState<T: Clone + PartialEq + 'static> {
    options: Vec<SelectOption<T>>,
    selected_index: Option<usize>,
    highlighted_index: Option<usize>,
    open: bool,
    searchable: bool,
    search_input: Option<Entity<TextInput>>,
    query: String,
    focus_handle: FocusHandle,
    trigger_bounds: Option<gpui::Bounds<gpui::Pixels>>,
    on_change: Option<SelectChangeHandler<T>>,
}

impl<T: Clone + PartialEq + 'static> SelectState<T> {
    pub fn new(options: Vec<SelectOption<T>>, cx: &mut Context<Self>) -> Self {
        Self {
            options,
            selected_index: None,
            highlighted_index: None,
            open: false,
            searchable: false,
            search_input: None,
            query: String::new(),
            focus_handle: cx.focus_handle(),
            trigger_bounds: None,
            on_change: None,
        }
    }

    pub fn with_selected_value(mut self, value: &T) -> Self {
        self.selected_index = self.options.iter().position(|o| &o.value == value);
        self
    }

    pub fn searchable(mut self, searchable: bool, cx: &mut Context<Self>) -> Self {
        self.searchable = searchable;
        if searchable && self.search_input.is_none() {
            let parent = cx.entity().downgrade();
            let input = cx.new(move |cx| {
                TextInput::new("Filter options...", cx)
                    .with_icon("icons/search.svg")
                    .size(Size::Sm)
                    .on_change(move |text, _, cx| {
                        let q = text.to_string();
                        let _ = parent.update(cx, |state, cx| {
                            state.query = q;
                            state.highlighted_index = state.filtered_indices().first().copied();
                            cx.notify();
                        });
                    })
            });
            self.search_input = Some(input);
        }
        self
    }

    pub fn on_change(mut self, f: impl Fn(&T, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn options(&self) -> &[SelectOption<T>] {
        &self.options
    }

    pub fn set_options(&mut self, options: Vec<SelectOption<T>>, cx: &mut Context<Self>) {
        let prev = self.selected_value().cloned();
        self.options = options;
        self.selected_index = prev
            .as_ref()
            .and_then(|val| self.options.iter().position(|o| &o.value == val));
        cx.notify();
    }

    pub fn selected_option(&self) -> Option<&SelectOption<T>> {
        self.selected_index.and_then(|i| self.options.get(i))
    }

    pub fn selected_value(&self) -> Option<&T> {
        self.selected_option().map(|o| &o.value)
    }

    pub fn set_selected_value(&mut self, value: &T, cx: &mut Context<Self>) {
        self.selected_index = self.options.iter().position(|o| &o.value == value);
        cx.notify();
    }

    pub fn filtered_indices(&self) -> Vec<usize> {
        let q = self.query.trim().to_lowercase();
        self.options
            .iter()
            .enumerate()
            .filter(|(_, opt)| {
                if q.is_empty() {
                    true
                } else {
                    opt.label.to_lowercase().contains(&q)
                        || opt
                            .description
                            .as_ref()
                            .is_some_and(|d| d.to_lowercase().contains(&q))
                }
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn open_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = true;
        self.query.clear();
        if let Some(ref input) = self.search_input {
            let focus = input.read(cx).focus_handle.clone();
            input.update(cx, |inp, cx| inp.set_value("", cx));
            window.focus(&focus, cx);
        } else {
            window.focus(&self.focus_handle, cx);
        }
        self.highlighted_index = self
            .selected_index
            .or_else(|| self.filtered_indices().into_iter().find(|&i| !self.options[i].disabled));
        cx.notify();
    }

    pub fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            self.query.clear();
            cx.notify();
        }
    }

    pub fn toggle_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            self.close_menu(cx);
        } else {
            self.open_menu(window, cx);
        }
    }

    pub fn move_highlight(&mut self, delta: isize, cx: &mut Context<Self>) {
        let visible: Vec<usize> = self
            .filtered_indices()
            .into_iter()
            .filter(|&i| !self.options[i].disabled)
            .collect();
        if visible.is_empty() {
            self.highlighted_index = None;
            return;
        }
        let next = match self
            .highlighted_index
            .and_then(|cur| visible.iter().position(|&i| i == cur))
        {
            Some(pos) => {
                let len = visible.len() as isize;
                ((pos as isize + delta).rem_euclid(len)) as usize
            }
            None => {
                if delta >= 0 {
                    0
                } else {
                    visible.len() - 1
                }
            }
        };
        self.highlighted_index = Some(visible[next]);
        cx.notify();
    }

    pub fn select_index(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(opt) = self.options.get(index) else {
            return;
        };
        if opt.disabled {
            return;
        }
        self.selected_index = Some(index);
        self.highlighted_index = Some(index);
        self.open = false;
        self.query.clear();
        let value = opt.value.clone();
        let handler = self.on_change.clone();
        cx.notify();
        if let Some(handler) = handler {
            handler(&value, window, cx);
        }
    }

    pub fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event.keystroke.key.as_str() {
            "escape" => {
                if self.open {
                    self.close_menu(cx);
                    cx.stop_propagation();
                }
            }
            "down" => {
                if !self.open {
                    self.open_menu(window, cx);
                } else {
                    self.move_highlight(1, cx);
                }
                cx.stop_propagation();
            }
            "up" => {
                if !self.open {
                    self.open_menu(window, cx);
                } else {
                    self.move_highlight(-1, cx);
                }
                cx.stop_propagation();
            }
            "enter" => {
                if self.open {
                    if let Some(idx) = self.highlighted_index {
                        self.select_index(idx, window, cx);
                    }
                    cx.stop_propagation();
                } else {
                    self.open_menu(window, cx);
                    cx.stop_propagation();
                }
            }
            "space" if !self.searchable => {
                if self.open {
                    if let Some(idx) = self.highlighted_index {
                        self.select_index(idx, window, cx);
                    }
                } else {
                    self.open_menu(window, cx);
                }
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}

impl<T: Clone + PartialEq + 'static> Focusable for SelectState<T> {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// Builder-style dropdown / combobox element backed by [`SelectState`].
#[derive(IntoElement)]
pub struct Select<T: Clone + PartialEq + 'static> {
    id: SharedString,
    state: Entity<SelectState<T>>,
    placeholder: SharedString,
    width: f32,
    menu_width: f32,
    max_menu_height: f32,
    disabled: bool,
    palette: Option<Palette>,
}

impl<T: Clone + PartialEq + 'static> Select<T> {
    pub fn new(id: impl Into<SharedString>, state: &Entity<SelectState<T>>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            placeholder: SharedString::from("Select..."),
            width: 190.0,
            menu_width: 232.0,
            max_menu_height: 260.0,
            disabled: false,
            palette: None,
        }
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        if self.menu_width < width {
            self.menu_width = width;
        }
        self
    }

    pub fn menu_width(mut self, width: f32) -> Self {
        self.menu_width = width;
        self
    }

    pub fn max_menu_height(mut self, max_height: f32) -> Self {
        self.max_menu_height = max_height;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }
}

impl<T: Clone + PartialEq + 'static> RenderOnce for Select<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        let state = self.state.clone();
        let (is_open, label, has_selection, focus_handle, filtered, selected_idx, highlighted_idx, search_input) = {
            let s = state.read(cx);
            let sel = s.selected_option();
            (
                s.open && !self.disabled,
                sel.map(|o| o.label.clone())
                    .unwrap_or_else(|| self.placeholder.clone()),
                sel.is_some(),
                s.focus_handle.clone(),
                s.filtered_indices(),
                s.selected_index,
                s.highlighted_index,
                s.search_input.clone(),
            )
        };
        let is_focused = focus_handle.is_focused(window) || is_open;

        let state_measure = state.clone();
        let state_toggle = state.clone();
        let state_key = state.clone();
        let disabled = self.disabled;

        let mut trigger = div()
            .id(SharedString::from(format!("velorra-select-{}", self.id)))
            .relative()
            .track_focus(&focus_handle)
            .h(px(34.0))
            .w(px(self.width))
            .px(px(11.0))
            .rounded(px(8.0))
            .bg(p.surface)
            .border_1()
            .border_color(if is_focused { p.accent } else { p.border })
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .text_size(px(12.5))
            .text_color(if has_selection { p.text } else { p.text_subtle })
            .child(div().truncate().child(label))
            .child(
                Icon::from_path(if is_open {
                    "icons/chevron-up.svg"
                } else {
                    "icons/chevron-down.svg"
                })
                .size(13.0)
                .color(p.text_muted),
            )
            .child(
                canvas(
                    move |bounds, _, cx| {
                        state_measure.update(cx, |s, _| s.trigger_bounds = Some(bounds));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            );

        if disabled {
            trigger = trigger.opacity(0.5);
        } else {
            trigger = trigger
                .cursor_pointer()
                .hover(|s| s.bg(p.surface_hover))
                .on_key_down(move |ev, window, cx| {
                    state_key.update(cx, |s, cx| s.handle_key_down(ev, window, cx));
                })
                .on_click(move |_, window, cx| {
                    state_toggle.update(cx, |s, cx| s.toggle_menu(window, cx));
                });
        }

        let id_str = self.id.clone();
        let menu_w = self.menu_width;
        let max_h = self.max_menu_height;
        let width = self.width;

        div()
            .relative()
            .flex_none()
            .child(trigger)
            .when(is_open, |el| {
                let state_dismiss = state.clone();
                let state_menu_key = state.clone();
                let options_snapshot: Vec<(usize, SelectOption<T>)> = {
                    let s = state.read(cx);
                    filtered
                        .into_iter()
                        .filter_map(|i| s.options.get(i).cloned().map(|o| (i, o)))
                        .collect()
                };
                let is_empty = options_snapshot.is_empty();

                el.child(
                    deferred(
                        anchored()
                            .anchor(gpui::Anchor::TopRight)
                            .position_mode(gpui::AnchoredPositionMode::Local)
                            .position(point(px(width), px(6.0)))
                            .snap_to_window_with_margin(px(8.0))
                            .child(
                                div()
                                    .id(SharedString::from(format!("velorra-select-menu-{id_str}")))
                                    .w(px(menu_w))
                                    .p(px(5.0))
                                    .rounded(px(10.0))
                                    .bg(p.elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .shadow_lg()
                                    .occlude()
                                    .on_key_down(move |ev, window, cx| {
                                        state_menu_key.update(cx, |s, cx| {
                                            s.handle_key_down(ev, window, cx);
                                        });
                                    })
                                    .on_mouse_down_out(move |event: &MouseDownEvent, _, cx| {
                                        let inside_trigger = state_dismiss
                                            .read(cx)
                                            .trigger_bounds
                                            .is_some_and(|b| b.contains(&event.position));
                                        if !inside_trigger {
                                            state_dismiss.update(cx, |s, cx| s.close_menu(cx));
                                        }
                                    })
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .when_some(search_input, |menu, input| {
                                        menu.child(div().pb(px(3.0)).child(input))
                                    })
                                    .child(
                                        div()
                                            .id(SharedString::from(format!(
                                                "velorra-select-scroll-{id_str}"
                                            )))
                                            .max_h(px(max_h))
                                            .overflow_y_scroll()
                                            .flex()
                                            .flex_col()
                                            .when(is_empty, |list| {
                                                list.child(
                                                    div()
                                                        .px(px(10.0))
                                                        .py(px(12.0))
                                                        .text_size(px(12.0))
                                                        .text_color(p.text_subtle)
                                                        .text_center()
                                                        .child("No matching options"),
                                                )
                                            })
                                            .children(options_snapshot.into_iter().map(
                                                |(idx, opt)| {
                                                    let is_selected = selected_idx == Some(idx);
                                                    let is_highlighted = highlighted_idx == Some(idx);
                                                    let state_pick = state.clone();

                                                    let mut row = div()
                                                        .id(SharedString::from(format!(
                                                            "velorra-select-opt-{id_str}-{idx}"
                                                        )))
                                                        .min_h(px(32.0))
                                                        .flex_none()
                                                        .px(px(9.0))
                                                        .py(px(5.0))
                                                        .rounded(px(6.0))
                                                        .when(is_highlighted, |el| {
                                                            el.bg(p.surface_hover)
                                                        })
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap(px(8.0))
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w(px(0.0))
                                                                .flex()
                                                                .items_center()
                                                                .gap(px(8.0))
                                                                .when_some(opt.icon, |el, ic| {
                                                                    el.child(
                                                                        Icon::from_path(ic)
                                                                            .size(14.0)
                                                                            .color(p.text_muted),
                                                                    )
                                                                })
                                                                .child(
                                                                    div()
                                                                        .flex_1()
                                                                        .min_w(px(0.0))
                                                                        .flex()
                                                                        .flex_col()
                                                                        .child(
                                                                            div()
                                                                                .text_size(px(12.5))
                                                                                .text_color(p.text)
                                                                                .truncate()
                                                                                .child(opt.label),
                                                                        )
                                                                        .when_some(
                                                                            opt.description,
                                                                            |el, desc| {
                                                                                el.child(
                                                                                    div()
                                                                                        .text_size(px(11.0))
                                                                                        .text_color(p.text_muted)
                                                                                        .truncate()
                                                                                        .child(desc),
                                                                                )
                                                                            },
                                                                        ),
                                                                ),
                                                        )
                                                        .when(is_selected, |el| {
                                                            el.child(
                                                                Icon::from_path("icons/check.svg")
                                                                    .size(14.0)
                                                                    .color(p.accent),
                                                            )
                                                        });

                                                    if opt.disabled {
                                                        row = row.opacity(0.45);
                                                    } else {
                                                        row = row
                                                            .cursor_pointer()
                                                            .hover(|s| s.bg(p.surface_hover))
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                |_, _, cx| cx.stop_propagation(),
                                                            )
                                                            .on_click(move |_, window, cx| {
                                                                cx.stop_propagation();
                                                                state_pick.update(cx, |s, cx| {
                                                                    s.select_index(idx, window, cx);
                                                                });
                                                            });
                                                    }
                                                    row
                                                },
                                            )),
                                    ),
                            ),
                    )
                    .with_priority(3),
                )
            })
    }
}

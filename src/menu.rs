use std::rc::Rc;

use gpui::{
    AnyElement, App, Anchor, IntoElement, MouseButton, MouseDownEvent, Pixels, Point, RenderOnce,
    SharedString, Window, anchored, deferred, div, point, prelude::*, px,
};

use crate::{
    components::{Icon, IconSource, Kbd},
    theme::{Palette, active_palette},
};

type MenuAction = Rc<dyn Fn(&mut Window, &mut App)>;

/// Single entry inside a [`ContextMenu`] or [`Popover`] action list.
pub enum MenuEntry {
    Item(MenuItem),
    Separator,
    Header(SharedString),
}

/// Interactive menu item with optional icon, keyboard shortcut badge, danger styling, and disabled
/// state.
pub struct MenuItem {
    pub label: SharedString,
    pub icon: Option<SharedString>,
    pub shortcut: Option<SharedString>,
    pub danger: bool,
    pub disabled: bool,
    pub on_select: Option<MenuAction>,
}

impl MenuItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            shortcut: None,
            danger: false,
            disabled: false,
            on_select: None,
        }
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into().0);
        self
    }

    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_select(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl From<MenuItem> for MenuEntry {
    fn from(item: MenuItem) -> Self {
        Self::Item(item)
    }
}

/// Anchored floating popover container with click-outside dismissal.
#[derive(IntoElement)]
pub struct Popover {
    id: SharedString,
    anchor: Anchor,
    offset: Point<Pixels>,
    width: Option<f32>,
    palette: Option<Palette>,
    on_dismiss: Option<MenuAction>,
    content: AnyElement,
}

impl Popover {
    pub fn new(id: impl Into<SharedString>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            anchor: Anchor::TopLeft,
            offset: point(px(0.0), px(6.0)),
            width: None,
            palette: None,
            on_dismiss: None,
            content: content.into_any_element(),
        }
    }

    pub fn anchor(mut self, corner: Anchor) -> Self {
        self.anchor = corner;
        self
    }

    pub fn offset(mut self, x: f32, y: f32) -> Self {
        self.offset = point(px(x), px(y));
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }

    pub fn on_dismiss(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Popover {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        let on_dismiss = self.on_dismiss;

        let mut panel = div()
            .id(SharedString::from(format!("velorra-popover-{}", self.id)))
            .p(px(10.0))
            .rounded(px(11.0))
            .bg(p.elevated)
            .border_1()
            .border_color(p.border_strong)
            .shadow_lg()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.content);

        if let Some(w) = self.width {
            panel = panel.w(px(w));
        }
        if let Some(dismiss) = on_dismiss {
            panel = panel.on_mouse_down_out(move |_: &MouseDownEvent, window, cx| {
                dismiss(window, cx);
            });
        }

        deferred(
            anchored()
                .anchor(self.anchor)
                .position_mode(gpui::AnchoredPositionMode::Local)
                .position(self.offset)
                .snap_to_window_with_margin(px(8.0))
                .child(panel),
        )
        .with_priority(3)
    }
}

/// Floating action / context menu rendered at a window coordinate with keyboard shortcut badges,
/// separators, danger actions, and outside-click dismissal.
#[derive(IntoElement)]
pub struct ContextMenu {
    id: SharedString,
    position: Point<Pixels>,
    width: f32,
    entries: Vec<MenuEntry>,
    palette: Option<Palette>,
    on_dismiss: Option<MenuAction>,
}

impl ContextMenu {
    pub fn new(id: impl Into<SharedString>, position: Point<Pixels>) -> Self {
        Self {
            id: id.into(),
            position,
            width: 216.0,
            entries: Vec::new(),
            palette: None,
            on_dismiss: None,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn entries(mut self, entries: impl IntoIterator<Item = MenuEntry>) -> Self {
        self.entries = entries.into_iter().collect();
        self
    }

    pub fn item(mut self, item: MenuItem) -> Self {
        self.entries.push(MenuEntry::Item(item));
        self
    }

    pub fn separator(mut self) -> Self {
        self.entries.push(MenuEntry::Separator);
        self
    }

    pub fn header(mut self, title: impl Into<SharedString>) -> Self {
        self.entries.push(MenuEntry::Header(title.into()));
        self
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }

    pub fn on_dismiss(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for ContextMenu {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        let id = self.id;
        let on_dismiss = self.on_dismiss;

        let mut panel = div()
            .id(SharedString::from(format!("velorra-ctx-menu-{id}")))
            .w(px(self.width))
            .p(px(5.0))
            .rounded(px(10.0))
            .bg(p.elevated)
            .border_1()
            .border_color(p.border_strong)
            .shadow_lg()
            .occlude()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());

        if let Some(dismiss) = on_dismiss.clone() {
            panel = panel.on_mouse_down_out(move |_: &MouseDownEvent, window, cx| {
                dismiss(window, cx);
            });
        }

        panel = panel.children(self.entries.into_iter().enumerate().map(|(i, entry)| match entry {
            MenuEntry::Separator => div()
                .w_full()
                .h(px(1.0))
                .my(px(3.0))
                .bg(p.border)
                .into_any_element(),
            MenuEntry::Header(title) => div()
                .px(px(9.0))
                .py(px(4.0))
                .text_size(px(10.5))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(p.text_subtle)
                .child(title)
                .into_any_element(),
            MenuEntry::Item(item) => {
                let fg = if item.danger { p.danger } else { p.text };
                let icon_fg = if item.danger { p.danger } else { p.text_muted };
                let hover_bg = if item.danger {
                    p.danger_soft()
                } else {
                    p.surface_hover
                };
                let dismiss_after = on_dismiss.clone();

                let mut row = div()
                    .id(SharedString::from(format!("velorra-ctx-item-{id}-{i}")))
                    .h(px(31.0))
                    .px(px(9.0))
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .text_size(px(12.5))
                            .text_color(fg)
                            .when_some(item.icon, |el, ic| {
                                el.child(Icon::from_path(ic).size(14.0).color(icon_fg))
                            })
                            .child(item.label),
                    )
                    .when_some(item.shortcut, |el, key| {
                        el.child(Kbd::new(key).palette(p))
                    });

                if item.disabled {
                    row = row.opacity(0.45);
                } else {
                    row = row.cursor_pointer().hover(move |s| s.bg(hover_bg));
                    let on_select = item.on_select;
                    row = row.on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        if let Some(ref handler) = on_select {
                            handler(window, cx);
                        }
                        if let Some(ref dismiss) = dismiss_after {
                            dismiss(window, cx);
                        }
                    });
                }
                row.into_any_element()
            }
        }));

        deferred(
            anchored()
                .anchor(Anchor::TopLeft)
                .position_mode(gpui::AnchoredPositionMode::Window)
                .position(self.position)
                .snap_to_window_with_margin(px(8.0))
                .child(panel),
        )
        .with_priority(4)
    }
}

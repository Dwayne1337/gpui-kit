use std::rc::Rc;

use gpui::{AnyElement, App, ElementId, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px};

use crate::{
    components::{Icon, IconSource},
    theme::{Palette, SIDEBAR_WIDTH, active_palette},
    window::WINDOW_TOP_INSET,
};

type SidebarClick = Rc<dyn Fn(&mut Window, &mut App)>;

/// Single navigation row inside a [`Sidebar`].
#[derive(IntoElement)]
pub struct SidebarItem {
    id: ElementId,
    label: SharedString,
    icon: Option<SharedString>,
    badge: Option<SharedString>,
    active: bool,
    disabled: bool,
    palette: Option<Palette>,
    on_click: Option<SidebarClick>,
}

impl SidebarItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            badge: None,
            active: false,
            disabled: false,
            palette: None,
            on_click: None,
        }
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into().0);
        self
    }

    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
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

    pub fn on_click(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for SidebarItem {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        let fg = if self.active { p.text } else { p.text_muted };
        let icon_fg = if self.active { p.accent } else { p.text_muted };

        let mut row = div()
            .id(self.id)
            .w_full()
            .h(px(34.0))
            .px(px(10.0))
            .rounded(px(8.0))
            .when(self.active, |el| el.bg(p.surface_hover))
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
                    .gap(px(9.0))
                    .when_some(self.icon, |el, ic| {
                        el.child(Icon::from_path(ic).size(15.5).color(icon_fg))
                    })
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.0))
                            .font_weight(if self.active {
                                gpui::FontWeight::SEMIBOLD
                            } else {
                                gpui::FontWeight::MEDIUM
                            })
                            .text_color(fg)
                            .child(self.label),
                    ),
            )
            .when_some(self.badge, |el, badge| {
                el.child(
                    div()
                        .px(px(6.0))
                        .py(px(1.5))
                        .rounded_full()
                        .bg(if self.active {
                            p.accent_soft()
                        } else {
                            p.surface
                        })
                        .text_size(px(10.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(if self.active { p.accent } else { p.text_subtle })
                        .child(badge),
                )
            });

        if self.disabled {
            row = row.opacity(0.45);
        } else {
            row = row
                .cursor_pointer()
                .hover(|s| s.bg(p.surface_hover).text_color(p.text));
            if let Some(handler) = self.on_click {
                row = row.on_click(move |_, window, cx| handler(window, cx));
            }
        }

        row
    }
}

/// Labeled section group inside a [`Sidebar`].
#[derive(IntoElement)]
pub struct SidebarSection {
    title: Option<SharedString>,
    items: Vec<AnyElement>,
    palette: Option<Palette>,
}

impl SidebarSection {
    pub fn new() -> Self {
        Self {
            title: None,
            items: Vec::new(),
            palette: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn child(mut self, item: impl IntoElement) -> Self {
        self.items.push(item.into_any_element());
        self
    }

    pub fn children(mut self, items: impl IntoIterator<Item = AnyElement>) -> Self {
        self.items.extend(items);
        self
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }
}

impl Default for SidebarSection {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for SidebarSection {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .when_some(self.title, |el, title| {
                el.child(
                    div()
                        .px(px(10.0))
                        .pb(px(4.0))
                        .pt(px(6.0))
                        .text_size(px(10.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(p.text_subtle)
                        .child(title),
                )
            })
            .children(self.items)
    }
}

/// Edge-to-edge application sidebar with standard macOS traffic-light top inset, scrollable body,
/// and optional pinned footer.
#[derive(IntoElement)]
pub struct Sidebar {
    id: SharedString,
    width: f32,
    top_inset: f32,
    header: Option<AnyElement>,
    sections: Vec<AnyElement>,
    footer: Option<AnyElement>,
    palette: Option<Palette>,
}

impl Sidebar {
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            width: SIDEBAR_WIDTH,
            top_inset: WINDOW_TOP_INSET,
            header: None,
            sections: Vec::new(),
            footer: None,
            palette: None,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn top_inset(mut self, inset: f32) -> Self {
        self.top_inset = inset;
        self
    }

    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }

    pub fn section(mut self, section: impl IntoElement) -> Self {
        self.sections.push(section.into_any_element());
        self
    }

    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }
}

impl RenderOnce for Sidebar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        div()
            .w(px(self.width))
            .min_w(px(self.width))
            .max_w(px(self.width))
            .h_full()
            .flex_none()
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.border)
            .pt(px(self.top_inset))
            .flex()
            .flex_col()
            .when_some(self.header, |el, header| {
                el.child(div().px(px(12.0)).pb(px(10.0)).flex_none().child(header))
            })
            .child(
                div()
                    .id(SharedString::from(format!("velorra-sidebar-{}", self.id)))
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .px(px(10.0))
                    .pb(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .children(self.sections),
            )
            .when_some(self.footer, |el, footer| {
                el.child(
                    div()
                        .flex_none()
                        .px(px(10.0))
                        .py(px(10.0))
                        .border_t_1()
                        .border_color(p.border)
                        .child(footer),
                )
            })
    }
}

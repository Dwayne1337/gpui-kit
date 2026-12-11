use std::rc::Rc;

use gpui::{App, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px};

use crate::{
    components::{Icon, IconSource},
    theme::{Palette, active_palette},
};

/// Visual style for [`Tabs`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabVariant {
    #[default]
    Pill,
    Underline,
    Segmented,
}

/// Descriptor for a single tab in [`Tabs`].
#[derive(Clone, Debug)]
pub struct TabItem<K> {
    pub key: K,
    pub label: SharedString,
    pub icon: Option<SharedString>,
    pub badge: Option<SharedString>,
    pub disabled: bool,
}

impl<K> TabItem<K> {
    pub fn new(key: K, label: impl Into<SharedString>) -> Self {
        Self {
            key,
            label: label.into(),
            icon: None,
            badge: None,
            disabled: false,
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

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

type TabChangeHandler<K> = Rc<dyn Fn(&K, &mut Window, &mut App)>;

/// Reusable horizontal tab bar / segmented control (`RenderOnce` builder).
#[derive(IntoElement)]
pub struct Tabs<K: Clone + PartialEq + 'static> {
    id: SharedString,
    active: K,
    items: Vec<TabItem<K>>,
    variant: TabVariant,
    palette: Option<Palette>,
    on_change: Option<TabChangeHandler<K>>,
}

impl<K: Clone + PartialEq + 'static> Tabs<K> {
    pub fn new(id: impl Into<SharedString>, active: K) -> Self {
        Self {
            id: id.into(),
            active,
            items: Vec::new(),
            variant: TabVariant::Pill,
            palette: None,
            on_change: None,
        }
    }

    pub fn items(mut self, items: impl IntoIterator<Item = TabItem<K>>) -> Self {
        self.items = items.into_iter().collect();
        self
    }

    pub fn variant(mut self, variant: TabVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn pill(self) -> Self {
        self.variant(TabVariant::Pill)
    }

    pub fn underline(self) -> Self {
        self.variant(TabVariant::Underline)
    }

    pub fn segmented(self) -> Self {
        self.variant(TabVariant::Segmented)
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }

    pub fn on_change(mut self, f: impl Fn(&K, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl<K: Clone + PartialEq + 'static> RenderOnce for Tabs<K> {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        let variant = self.variant;
        let id = self.id;
        let active = self.active;
        let on_change = self.on_change;

        let mut container = div()
            .id(SharedString::from(format!("velorra-tabs-{id}")))
            .flex()
            .items_center()
            .overflow_x_scroll();

        container = match variant {
            TabVariant::Pill => container.gap(px(6.0)),
            TabVariant::Underline => container
                .w_full()
                .gap(px(4.0))
                .border_b_1()
                .border_color(p.border),
            TabVariant::Segmented => container
                .p(px(3.0))
                .gap(px(3.0))
                .rounded(px(10.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border),
        };

        container.children(self.items.into_iter().enumerate().map(|(i, item)| {
            let is_active = item.key == active;
            let key = item.key;
            let on_change = on_change.clone();

            let text_col = if is_active {
                match variant {
                    TabVariant::Pill | TabVariant::Underline => p.accent,
                    TabVariant::Segmented => p.text,
                }
            } else {
                p.text_muted
            };

            let mut tab = div()
                .id(SharedString::from(format!("velorra-tab-{id}-{i}")))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(7.0))
                .text_size(px(13.0))
                .font_weight(if is_active {
                    gpui::FontWeight::SEMIBOLD
                } else {
                    gpui::FontWeight::MEDIUM
                })
                .text_color(text_col);

            tab = match variant {
                TabVariant::Pill => tab
                    .h(px(34.0))
                    .px(px(12.0))
                    .rounded(px(8.0))
                    .when(is_active, |el| el.bg(p.accent_soft()))
                    .when(!is_active && !item.disabled, |el| {
                        el.hover(|s| s.bg(p.surface_hover).text_color(p.text))
                    }),
                TabVariant::Underline => tab
                    .h(px(36.0))
                    .px(px(12.0))
                    .border_b_2()
                    .border_color(if is_active {
                        p.accent
                    } else {
                        gpui::rgba(0x00000000)
                    })
                    .when(!is_active && !item.disabled, |el| {
                        el.hover(|s| s.text_color(p.text))
                    }),
                TabVariant::Segmented => tab
                    .h(px(28.0))
                    .px(px(11.0))
                    .rounded(px(7.0))
                    .when(is_active, |el| el.bg(p.elevated).shadow_sm())
                    .when(!is_active && !item.disabled, |el| {
                        el.hover(|s| s.bg(p.surface_hover).text_color(p.text))
                    }),
            };

            if item.disabled {
                tab = tab.opacity(0.45);
            } else {
                tab = tab.cursor_pointer();
                if let Some(handler) = on_change {
                    tab = tab.on_click(move |_, window, cx| handler(&key, window, cx));
                }
            }

            tab.when_some(item.icon, |el, ic| {
                el.child(Icon::from_path(ic).size(14.0).color(text_col))
            })
            .child(item.label)
            .when_some(item.badge, |el, badge| {
                el.child(
                    div()
                        .px(px(6.0))
                        .py(px(1.5))
                        .rounded_full()
                        .bg(if is_active {
                            p.accent_soft()
                        } else {
                            p.surface_hover
                        })
                        .text_size(px(10.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(if is_active { p.accent } else { p.text_muted })
                        .child(badge),
                )
            })
        }))
    }
}

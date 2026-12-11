use gpui::{AnyView, App, Context, Render, SharedString, Window, div, prelude::*, px};

use crate::theme::{Palette, active_palette};

/// Styled native hover tooltip view built for GPUI's `StatefulInteractiveElement::tooltip`.
pub struct Tooltip {
    text: SharedString,
    shortcut: Option<SharedString>,
    palette: Option<Palette>,
}

impl Tooltip {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            shortcut: None,
            palette: None,
        }
    }

    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }

    /// Convenience factory for `div().id(...).tooltip(Tooltip::text("Copy link"))`.
    pub fn text(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
        let text: SharedString = text.into();
        move |_, cx| cx.new(|_| Self::new(text.clone())).into()
    }

    /// Convenience factory for a tooltip with a trailing keyboard shortcut badge.
    pub fn with_shortcut(
        text: impl Into<SharedString>,
        shortcut: impl Into<SharedString>,
    ) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
        let text: SharedString = text.into();
        let shortcut: SharedString = shortcut.into();
        move |_, cx| {
            cx.new(|_| Self::new(text.clone()).shortcut(shortcut.clone()))
                .into()
        }
    }
}

impl Render for Tooltip {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        div()
            .px(px(9.0))
            .py(px(5.0))
            .rounded(px(7.0))
            .bg(p.elevated)
            .border_1()
            .border_color(p.border_strong)
            .shadow_md()
            .flex()
            .items_center()
            .gap(px(8.0))
            .text_size(px(11.5))
            .text_color(p.text)
            .child(self.text.clone())
            .when_some(self.shortcut.clone(), |el, key| {
                el.child(
                    div()
                        .px(px(5.0))
                        .py(px(1.0))
                        .rounded(px(4.0))
                        .bg(p.surface_hover)
                        .border_1()
                        .border_color(p.border)
                        .text_size(px(10.5))
                        .text_color(p.text_muted)
                        .child(key),
                )
            })
    }
}

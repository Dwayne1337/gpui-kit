use std::rc::Rc;

use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, Context, ElementId, IntoElement,
    RenderOnce, Rgba, ScrollHandle, SharedString, Transformation, Window, div, percentage,
    prelude::*, px, rgb, svg,
};

#[cfg(feature = "icons")]
use crate::assets::IconName;
use crate::{
    theme::{Palette, Size, active_palette},
    tooltip::Tooltip,
};

/// Icon path wrapper that accepts either a typed [`IconName`] or any string path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconSource(pub SharedString);

#[cfg(feature = "icons")]
impl From<IconName> for IconSource {
    fn from(icon: IconName) -> Self {
        Self(SharedString::from(icon.path()))
    }
}

impl From<&'static str> for IconSource {
    fn from(path: &'static str) -> Self {
        Self(SharedString::from(path))
    }
}

impl From<SharedString> for IconSource {
    fn from(path: SharedString) -> Self {
        Self(path)
    }
}

impl From<String> for IconSource {
    fn from(path: String) -> Self {
        Self(SharedString::from(path))
    }
}

/// Builder-style SVG icon element (`RenderOnce`), automatically inheriting the active palette when
/// no explicit color is supplied.
#[derive(IntoElement)]
pub struct Icon {
    path: SharedString,
    size_px: f32,
    color: Option<Rgba>,
}

impl Icon {
    pub fn new(icon: impl Into<IconSource>) -> Self {
        Self {
            path: icon.into().0,
            size_px: 15.0,
            color: None,
        }
    }

    pub fn from_path(path: impl Into<SharedString>) -> Self {
        Self {
            path: path.into(),
            size_px: 15.0,
            color: None,
        }
    }

    pub fn size(mut self, size_px: f32) -> Self {
        self.size_px = size_px;
        self
    }

    pub fn with_size(mut self, size: Size) -> Self {
        self.size_px = size.icon_size();
        self
    }

    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }
}

impl RenderOnce for Icon {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or_else(|| active_palette(cx).text_muted);
        svg()
            .path(self.path)
            .size(px(self.size_px))
            .text_color(color)
            .flex_none()
    }
}

/// Button visual variants.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    #[default]
    Secondary,
    Ghost,
    Outline,
    Danger,
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Builder-style button supporting variants, sizes, leading/trailing icons, icon-only mode,
/// disabled/loading/selected states, hover tooltips, and automatic theme palette lookup.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: Option<SharedString>,
    icon: Option<SharedString>,
    trailing_icon: Option<SharedString>,
    variant: ButtonVariant,
    size: Size,
    icon_only: bool,
    disabled: bool,
    loading: bool,
    selected: bool,
    full_width: bool,
    tooltip: Option<SharedString>,
    palette: Option<Palette>,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            icon: None,
            trailing_icon: None,
            variant: ButtonVariant::Secondary,
            size: Size::Md,
            icon_only: false,
            disabled: false,
            loading: false,
            selected: false,
            full_width: false,
            tooltip: None,
            palette: None,
            on_click: None,
        }
    }

    pub fn icon_only(id: impl Into<ElementId>, icon: impl Into<IconSource>) -> Self {
        Self::new(id)
            .ghost()
            .icon(icon)
            .as_icon_only()
    }

    pub fn as_icon_only(mut self) -> Self {
        self.icon_only = true;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into().0);
        self
    }

    pub fn trailing_icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.trailing_icon = Some(icon.into().0);
        self
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn primary(self) -> Self {
        self.variant(ButtonVariant::Primary)
    }

    pub fn secondary(self) -> Self {
        self.variant(ButtonVariant::Secondary)
    }

    pub fn ghost(self) -> Self {
        self.variant(ButtonVariant::Ghost)
    }

    pub fn outline(self) -> Self {
        self.variant(ButtonVariant::Outline)
    }

    pub fn danger(self) -> Self {
        self.variant(ButtonVariant::Danger)
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn xsmall(self) -> Self {
        self.size(Size::Xs)
    }

    pub fn small(self) -> Self {
        self.size(Size::Sm)
    }

    pub fn large(self) -> Self {
        self.size(Size::Lg)
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        let inactive = self.disabled || self.loading;
        let h = if self.variant == ButtonVariant::Primary && self.size == Size::Md && !self.icon_only
        {
            36.0
        } else {
            self.size.control_height()
        };
        let icon_px = self.size.icon_size();

        let (bg, hover_bg, fg, icon_fg, border_col, weight) = match self.variant {
            ButtonVariant::Primary => (
                Some(p.accent),
                None,
                p.accent_text,
                p.accent_text,
                None,
                gpui::FontWeight::SEMIBOLD,
            ),
            ButtonVariant::Secondary => (
                Some(if self.selected {
                    p.accent_soft()
                } else {
                    p.surface
                }),
                Some(if self.selected {
                    p.accent_soft()
                } else {
                    p.surface_hover
                }),
                if self.selected { p.accent } else { p.text },
                if self.selected {
                    p.accent
                } else {
                    p.text_muted
                },
                Some(if self.selected { p.accent } else { p.border }),
                gpui::FontWeight::MEDIUM,
            ),
            ButtonVariant::Ghost => (
                self.selected.then(|| p.accent_soft()),
                Some(p.surface_hover),
                if self.selected { p.accent } else { p.text },
                if self.selected {
                    p.accent
                } else {
                    p.text_muted
                },
                None,
                gpui::FontWeight::MEDIUM,
            ),
            ButtonVariant::Outline => (
                self.selected.then(|| p.accent_soft()),
                Some(p.surface_hover),
                if self.selected { p.accent } else { p.text },
                if self.selected {
                    p.accent
                } else {
                    p.text_muted
                },
                Some(if self.selected {
                    p.accent
                } else {
                    p.border_strong
                }),
                gpui::FontWeight::MEDIUM,
            ),
            ButtonVariant::Danger => (
                Some(p.danger_soft()),
                Some(p.danger_hover()),
                p.danger,
                p.danger,
                None,
                gpui::FontWeight::SEMIBOLD,
            ),
        };

        let mut el = div()
            .id(self.id)
            .h(px(h))
            .flex_none()
            .rounded(px(self.size.radius()))
            .text_color(fg)
            .text_size(px(self.size.text_size()))
            .font_weight(weight)
            .flex()
            .items_center()
            .justify_center()
            .gap(px(7.0));

        if self.icon_only {
            el = el.w(px(h));
        } else {
            el = el.px(px(self.size.px_horizontal()));
        }

        if self.full_width {
            el = el.w_full();
        }
        if let Some(bg) = bg {
            el = el.bg(bg);
        }
        if let Some(border) = border_col {
            el = el.border_1().border_color(border);
        }

        if inactive {
            el = el.opacity(0.5);
        } else {
            el = el.cursor_pointer();
            if self.variant == ButtonVariant::Primary {
                el = el.hover(|s| s.opacity(0.91)).active(|s| s.opacity(0.82));
            } else if let Some(hover) = hover_bg {
                el = el.hover(move |s| s.bg(hover)).active(|s| s.opacity(0.86));
            }
            if let Some(handler) = self.on_click {
                el = el.on_click(move |ev, window, cx| handler(ev, window, cx));
            }
        }

        if self.loading {
            el = el.child(Spinner::new().size(icon_px).color(icon_fg));
        } else if let Some(icon_path) = self.icon {
            el = el.child(Icon::from_path(icon_path).size(icon_px).color(icon_fg));
        }

        if !self.icon_only {
            if let Some(label) = self.label {
                el = el.child(label);
            }
            if let Some(trailing) = self.trailing_icon {
                el = el.child(Icon::from_path(trailing).size(icon_px).color(icon_fg));
            }
        }

        if let Some(tip) = self.tooltip {
            el = el.tooltip(Tooltip::text(tip));
        }

        el
    }
}

/// Semantic variants for [`Badge`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeVariant {
    #[default]
    Neutral,
    Primary,
    Success,
    Warning,
    Danger,
    Info,
}

/// Compact pill badge with semantic theme styling.
#[derive(IntoElement)]
pub struct Badge {
    label: SharedString,
    variant: BadgeVariant,
    icon: Option<SharedString>,
    palette: Option<Palette>,
}

impl Badge {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            variant: BadgeVariant::Neutral,
            icon: None,
            palette: None,
        }
    }

    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn primary(self) -> Self {
        self.variant(BadgeVariant::Primary)
    }

    pub fn success(self) -> Self {
        self.variant(BadgeVariant::Success)
    }

    pub fn warning(self) -> Self {
        self.variant(BadgeVariant::Warning)
    }

    pub fn danger(self) -> Self {
        self.variant(BadgeVariant::Danger)
    }

    pub fn info(self) -> Self {
        self.variant(BadgeVariant::Info)
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into().0);
        self
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }
}

impl RenderOnce for Badge {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        let (bg, fg) = match self.variant {
            BadgeVariant::Neutral => (p.surface_hover, p.text_muted),
            BadgeVariant::Primary => (p.accent_soft(), p.accent),
            BadgeVariant::Success => (p.success_soft(), p.success),
            BadgeVariant::Warning => (p.warning_soft(), p.warning),
            BadgeVariant::Danger => (p.danger_soft(), p.danger),
            BadgeVariant::Info => (p.info_soft(), p.info),
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(4.0))
            .px(px(7.0))
            .py(px(2.5))
            .rounded(px(5.0))
            .bg(bg)
            .text_color(fg)
            .text_size(px(10.5))
            .font_weight(gpui::FontWeight::BOLD)
            .when_some(self.icon, |el, ic| {
                el.child(Icon::from_path(ic).size(11.0).color(fg))
            })
            .child(self.label)
    }
}

type BoolHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Builder-style toggle switch with optional label and disabled state.
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    checked: bool,
    disabled: bool,
    small: bool,
    label: Option<SharedString>,
    palette: Option<Palette>,
    on_change: Option<BoolHandler>,
}

impl Switch {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            checked: false,
            disabled: false,
            small: false,
            label: None,
            palette: None,
            on_change: None,
        }
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }

    pub fn on_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        let (w, h, knob) = if self.small {
            (34.0, 20.0, 14.0)
        } else {
            (42.0, 24.0, 17.0)
        };
        let next_value = !self.checked;

        let track = div()
            .w(px(w))
            .h(px(h))
            .flex_none()
            .p(px(2.5))
            .rounded_full()
            .bg(if self.checked {
                p.accent
            } else {
                p.border_strong
            })
            .flex()
            .items_center()
            .when(self.checked, |el| el.justify_end())
            .when(!self.checked, |el| el.justify_start())
            .child(div().w(px(knob)).h(px(knob)).rounded_full().bg(rgb(0xFFFFFF)));

        let mut row = div()
            .id(self.id)
            .flex_none()
            .flex()
            .items_center()
            .gap(px(9.0))
            .child(track)
            .when_some(self.label, |el, label| {
                el.child(div().text_size(px(13.0)).text_color(p.text).child(label))
            });

        if self.disabled {
            row = row.opacity(0.5);
        } else {
            row = row.cursor_pointer();
            if let Some(handler) = self.on_change {
                row = row.on_click(move |_, window, cx| handler(next_value, window, cx));
            }
        }
        row
    }
}

/// Checkbox control with checked, indeterminate, disabled, and label states.
#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    checked: bool,
    indeterminate: bool,
    disabled: bool,
    label: Option<SharedString>,
    palette: Option<Palette>,
    on_change: Option<BoolHandler>,
}

impl Checkbox {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            checked: false,
            indeterminate: false,
            disabled: false,
            label: None,
            palette: None,
            on_change: None,
        }
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }

    pub fn on_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        let active = self.checked || self.indeterminate;
        let next_value = !self.checked;

        let box_el = div()
            .w(px(17.0))
            .h(px(17.0))
            .flex_none()
            .rounded(px(5.0))
            .border_1()
            .border_color(if active { p.accent } else { p.border_strong })
            .bg(if active { p.accent } else { p.surface })
            .flex()
            .items_center()
            .justify_center()
            .when(self.indeterminate, |el| {
                el.child(div().w(px(9.0)).h(px(2.0)).rounded_full().bg(p.accent_text))
            })
            .when(self.checked && !self.indeterminate, |el| {
                el.child(Icon::from_path("icons/check.svg").size(12.0).color(p.accent_text))
            });

        let mut row = div()
            .id(self.id)
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(box_el)
            .when_some(self.label, |el, label| {
                el.child(div().text_size(px(13.0)).text_color(p.text).child(label))
            });

        if self.disabled {
            row = row.opacity(0.5);
        } else {
            row = row.cursor_pointer();
            if let Some(handler) = self.on_change {
                row = row.on_click(move |_, window, cx| handler(next_value, window, cx));
            }
        }
        row
    }
}

/// Option descriptor for [`RadioGroup`].
#[derive(Clone, Debug)]
pub struct RadioOption {
    pub value: SharedString,
    pub label: SharedString,
    pub description: Option<SharedString>,
    pub disabled: bool,
}

impl RadioOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            description: None,
            disabled: false,
        }
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

type StringHandler = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Single-select radio group supporting vertical or horizontal layout.
#[derive(IntoElement)]
pub struct RadioGroup {
    id: SharedString,
    selected: SharedString,
    options: Vec<RadioOption>,
    horizontal: bool,
    palette: Option<Palette>,
    on_change: Option<StringHandler>,
}

impl RadioGroup {
    pub fn new(id: impl Into<SharedString>, selected: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            selected: selected.into(),
            options: Vec::new(),
            horizontal: false,
            palette: None,
            on_change: None,
        }
    }

    pub fn options(mut self, options: impl IntoIterator<Item = RadioOption>) -> Self {
        self.options = options.into_iter().collect();
        self
    }

    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }

    pub fn on_change(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for RadioGroup {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        let container = if self.horizontal {
            div().flex().flex_row().flex_wrap().gap(px(16.0))
        } else {
            div().flex().flex_col().gap(px(10.0))
        };

        container.children(self.options.into_iter().enumerate().map(|(i, opt)| {
            let is_selected = opt.value == self.selected;
            let on_change = self.on_change.clone();
            let value = opt.value.clone();

            let mut item = div()
                .id(SharedString::from(format!("radio-{}-{i}", self.id)))
                .flex()
                .items_start()
                .gap(px(9.0))
                .child(
                    div()
                        .mt(px(1.5))
                        .w(px(17.0))
                        .h(px(17.0))
                        .flex_none()
                        .rounded_full()
                        .border_1()
                        .border_color(if is_selected {
                            p.accent
                        } else {
                            p.border_strong
                        })
                        .bg(p.surface)
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(is_selected, |el| {
                            el.child(div().w(px(9.0)).h(px(9.0)).rounded_full().bg(p.accent))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(p.text)
                                .child(opt.label),
                        )
                        .when_some(opt.description, |el, desc| {
                            el.child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(p.text_muted)
                                    .child(desc),
                            )
                        }),
                );

            if opt.disabled {
                item = item.opacity(0.5);
            } else {
                item = item.cursor_pointer();
                if let Some(handler) = on_change {
                    item = item.on_click(move |_, window, cx| handler(&value, window, cx));
                }
            }
            item
        }))
    }
}

/// Keycap pill for displaying keyboard shortcuts (`⌘K`, `Esc`, `⇧⌘P`).
#[derive(IntoElement)]
pub struct Kbd {
    text: SharedString,
    palette: Option<Palette>,
}

impl Kbd {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            palette: None,
        }
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }
}

impl RenderOnce for Kbd {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        div()
            .flex_none()
            .px(px(6.0))
            .py(px(2.0))
            .rounded(px(5.0))
            .bg(p.surface)
            .border_1()
            .border_color(p.border_strong)
            .text_size(px(11.0))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(p.text_muted)
            .child(self.text)
    }
}

/// Smooth GPU-animated loading spinner.
#[derive(IntoElement)]
pub struct Spinner {
    size_px: f32,
    color: Option<Rgba>,
}

impl Spinner {
    pub fn new() -> Self {
        Self {
            size_px: 16.0,
            color: None,
        }
    }

    pub fn size(mut self, size_px: f32) -> Self {
        self.size_px = size_px;
        self
    }

    pub fn with_size(mut self, size: Size) -> Self {
        self.size_px = size.icon_size();
        self
    }

    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }
}

impl Default for Spinner {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for Spinner {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or_else(|| active_palette(cx).accent);
        svg()
            .path("icons/loader.svg")
            .size(px(self.size_px))
            .text_color(color)
            .flex_none()
            .with_animation(
                "velorra-spinner",
                Animation::new(std::time::Duration::from_millis(850)).repeat(),
                |el, delta| el.with_transformation(Transformation::rotate(percentage(delta))),
            )
    }
}

/// Determinate horizontal progress bar (`0.0..=1.0`).
#[derive(IntoElement)]
pub struct ProgressBar {
    value: f32,
    height_px: f32,
    color: Option<Rgba>,
    label: Option<SharedString>,
    palette: Option<Palette>,
}

impl ProgressBar {
    pub fn new(value: f32) -> Self {
        Self {
            value: value.clamp(0.0, 1.0),
            height_px: 6.0,
            color: None,
            label: None,
            palette: None,
        }
    }

    pub fn height(mut self, height_px: f32) -> Self {
        self.height_px = height_px;
        self
    }

    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        let fill_color = self.color.unwrap_or(p.accent);
        let pct = (self.value * 100.0).round() as u32;

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .when_some(self.label, |el, label| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(12.0))
                        .child(div().text_color(p.text_muted).child(label))
                        .child(
                            div()
                                .text_color(p.text_subtle)
                                .child(SharedString::from(format!("{pct}%"))),
                        ),
                )
            })
            .child(
                div()
                    .w_full()
                    .h(px(self.height_px))
                    .rounded_full()
                    .overflow_hidden()
                    .bg(p.track_bg())
                    .child(
                        div()
                            .h_full()
                            .w(gpui::relative(self.value))
                            .rounded_full()
                            .bg(fill_color),
                    ),
            )
    }
}

/// Placeholder skeleton block for loading states.
#[derive(IntoElement)]
pub struct Skeleton {
    width: Option<f32>,
    height: f32,
    radius: f32,
    circle: bool,
    palette: Option<Palette>,
}

impl Skeleton {
    pub fn new(height: f32) -> Self {
        Self {
            width: None,
            height,
            radius: 8.0,
            circle: false,
            palette: None,
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    pub fn circle(mut self, diameter: f32) -> Self {
        self.width = Some(diameter);
        self.height = diameter;
        self.circle = true;
        self
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }
}

impl RenderOnce for Skeleton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        let mut el = div().h(px(self.height)).bg(p.surface_hover).flex_none();
        if let Some(w) = self.width {
            el = el.w(px(w));
        } else {
            el = el.w_full();
        }
        if self.circle {
            el = el.rounded_full();
        } else {
            el = el.rounded(px(self.radius));
        }
        el
    }
}

/// Centered empty-state panel with icon, title, subtitle, and optional action element.
#[derive(IntoElement)]
pub struct EmptyState {
    icon: Option<SharedString>,
    title: SharedString,
    description: Option<SharedString>,
    action: Option<AnyElement>,
    palette: Option<Palette>,
}

impl EmptyState {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            icon: None,
            title: title.into(),
            description: None,
            action: None,
            palette: None,
        }
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into().0);
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        div()
            .w_full()
            .py(px(40.0))
            .px(px(24.0))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.0))
            .when_some(self.icon, |el, ic| {
                el.child(
                    div()
                        .w(px(46.0))
                        .h(px(46.0))
                        .rounded(px(12.0))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::from_path(ic).size(22.0).color(p.text_muted)),
                )
            })
            .child(
                div()
                    .text_size(px(15.5))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(self.title),
            )
            .when_some(self.description, |el, desc| {
                el.child(
                    div()
                        .max_w(px(360.0))
                        .text_size(px(12.5))
                        .text_color(p.text_muted)
                        .text_center()
                        .child(desc),
                )
            })
            .when_some(self.action, |el, action| {
                el.child(div().pt(px(6.0)).child(action))
            })
    }
}

// ---------------------------------------------------------------------------
// Backwards-compatible functional helpers
// ---------------------------------------------------------------------------

pub fn icon_svg(path: &'static str, size_px: f32, color: Rgba) -> impl IntoElement {
    svg()
        .path(path)
        .size(px(size_px))
        .text_color(color)
        .flex_none()
}

pub fn badge_pill(label: impl Into<String>, bg: Rgba, text_col: Rgba) -> impl IntoElement {
    div()
        .px(px(7.0))
        .py(px(2.5))
        .rounded(px(5.0))
        .bg(bg)
        .text_color(text_col)
        .text_size(px(10.5))
        .font_weight(gpui::FontWeight::BOLD)
        .child(SharedString::from(label.into()))
}

pub fn primary_button<V: 'static>(
    id: impl Into<SharedString>,
    label: impl Into<String>,
    p: Palette,
    on_click: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> impl IntoElement {
    primary_icon_button(id, None, label, p, on_click, cx)
}

pub fn primary_icon_button<V: 'static>(
    id: impl Into<SharedString>,
    icon: Option<&'static str>,
    label: impl Into<String>,
    p: Palette,
    on_click: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> impl IntoElement {
    div()
        .id(id.into())
        .h(px(36.0))
        .flex_none()
        .px(px(15.0))
        .rounded(px(9.0))
        .bg(p.accent)
        .hover(|s| s.opacity(0.91))
        .active(|s| s.opacity(0.82))
        .text_color(p.accent_text)
        .text_size(px(13.0))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(7.0))
        .when_some(icon, |el, ic| el.child(icon_svg(ic, 14.5, p.accent_text)))
        .child(SharedString::from(label.into()))
        .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
}

pub fn secondary_button<V: 'static>(
    id: impl Into<SharedString>,
    label: impl Into<String>,
    p: Palette,
    on_click: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> impl IntoElement {
    secondary_icon_button(id, None, label, p, on_click, cx)
}

pub fn secondary_icon_button<V: 'static>(
    id: impl Into<SharedString>,
    icon: Option<&'static str>,
    label: impl Into<String>,
    p: Palette,
    on_click: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> impl IntoElement {
    div()
        .id(id.into())
        .h(px(34.0))
        .flex_none()
        .px(px(12.0))
        .rounded(px(9.0))
        .bg(p.surface)
        .hover(|s| s.bg(p.surface_hover))
        .text_color(p.text)
        .text_size(px(12.5))
        .font_weight(gpui::FontWeight::MEDIUM)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(7.0))
        .when_some(icon, |el, ic| el.child(icon_svg(ic, 14.0, p.text_muted)))
        .child(SharedString::from(label.into()))
        .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
}

pub fn icon_only_button<V: 'static>(
    id: impl Into<SharedString>,
    icon: &'static str,
    p: Palette,
    on_click: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> impl IntoElement {
    div()
        .id(id.into())
        .w(px(34.0))
        .h(px(34.0))
        .flex_none()
        .rounded(px(9.0))
        .hover(|s| s.bg(p.surface_hover))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(icon_svg(icon, 15.0, p.text_muted))
        .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
}

pub fn danger_button<V: 'static>(
    id: impl Into<SharedString>,
    label: impl Into<String>,
    p: Palette,
    on_click: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> impl IntoElement {
    danger_icon_button(id, None, label, p, on_click, cx)
}

pub fn danger_icon_button<V: 'static>(
    id: impl Into<SharedString>,
    icon: Option<&'static str>,
    label: impl Into<String>,
    p: Palette,
    on_click: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> impl IntoElement {
    let bg = p.danger_soft();
    let hover_bg = p.danger_hover();
    div()
        .id(id.into())
        .h(px(34.0))
        .flex_none()
        .px(px(12.0))
        .rounded(px(9.0))
        .bg(bg)
        .hover(move |s| s.bg(hover_bg))
        .text_color(p.danger)
        .text_size(px(12.5))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(6.0))
        .when_some(icon, |el, ic| el.child(icon_svg(ic, 14.0, p.danger)))
        .child(SharedString::from(label.into()))
        .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
}

/// Native-feeling pill toggle switch with sliding knob.
pub fn toggle_switch<V: 'static>(
    id: impl Into<SharedString>,
    on: bool,
    p: Palette,
    on_click: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> AnyElement {
    div()
        .id(id.into())
        .w(px(42.0))
        .h(px(24.0))
        .flex_none()
        .p(px(2.5))
        .rounded_full()
        .cursor_pointer()
        .bg(if on { p.accent } else { p.border_strong })
        .flex()
        .items_center()
        .when(on, |el| el.justify_end())
        .when(!on, |el| el.justify_start())
        .child(
            div()
                .w(px(17.0))
                .h(px(17.0))
                .rounded_full()
                .bg(rgb(0xFFFFFF)),
        )
        .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
        .into_any_element()
}

/// Scroll a horizontal `ScrollHandle` by a viewport-aligned multiple of `stride` pixels.
pub fn scroll_horizontal_by(scroll: &ScrollHandle, direction: f32, stride: f32) {
    let width = f32::from(scroll.bounds().size.width);
    let step = (width / stride).floor().max(1.0) * stride;
    let x = (f32::from(scroll.offset().x) - direction * step)
        .clamp(-f32::from(scroll.max_offset().x), 0.0);
    scroll.set_offset(gpui::point(px(x), px(0.0)));
}

/// Horizontal scrolling card shelf with header, optional count label, and prev/next buttons.
#[allow(clippy::too_many_arguments)]
pub fn horizontal_scroller<V: 'static>(
    row_id: &str,
    title: impl Into<SharedString>,
    count_label: Option<SharedString>,
    scroll: ScrollHandle,
    stride: f32,
    gap: f32,
    cards: Vec<AnyElement>,
    p: Palette,
    cx: &mut Context<V>,
) -> AnyElement {
    let count = cards.len();
    let previous = scroll.clone();
    let next = scroll.clone();

    div()
        .flex_none()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(17.5))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(p.text)
                        .child(title.into()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .when_some(count_label, |el, label| {
                            el.child(
                                div()
                                    .mr(px(8.0))
                                    .text_size(px(12.0))
                                    .text_color(p.text_subtle)
                                    .child(label),
                            )
                        })
                        .child(icon_only_button(
                            format!("row-prev-{row_id}"),
                            "icons/chevron-left.svg",
                            p,
                            move |_, _, cx| {
                                scroll_horizontal_by(&previous, -1.0, stride);
                                cx.notify();
                            },
                            cx,
                        ))
                        .child(icon_only_button(
                            format!("row-next-{row_id}"),
                            "icons/chevron-right.svg",
                            p,
                            move |_, _, cx| {
                                scroll_horizontal_by(&next, 1.0, stride);
                                cx.notify();
                            },
                            cx,
                        )),
                ),
        )
        .child(
            div()
                .id(SharedString::from(format!("row-scroll-{row_id}")))
                .track_scroll(&scroll)
                .w_full()
                .overflow_x_scroll()
                .restrict_scroll_to_axis()
                .pb(px(6.0))
                .child(
                    div()
                        .w(px((count as f32 * stride - gap).max(0.0)))
                        .flex_none()
                        .flex()
                        .gap(px(gap))
                        .children(cards),
                ),
        )
        .into_any_element()
}

/// Floating bottom-right status toast that dismisses on click.
pub fn toast_banner<V: 'static>(
    id: impl Into<SharedString>,
    message: impl Into<SharedString>,
    p: Palette,
    on_dismiss: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> AnyElement {
    div()
        .id(id.into())
        .absolute()
        .bottom(px(24.0))
        .right(px(24.0))
        .px(px(16.0))
        .py(px(10.0))
        .rounded(px(10.0))
        .bg(p.elevated)
        .border_1()
        .border_color(p.accent)
        .shadow_md()
        .text_size(px(13.0))
        .text_color(p.text)
        .cursor_pointer()
        .child(message.into())
        .on_click(cx.listener(move |this, _, window, cx| on_dismiss(this, window, cx)))
        .into_any_element()
}

/// Floating bottom-left error toast banner that dismisses on click.
pub fn error_toast_banner<V: 'static>(
    id: impl Into<SharedString>,
    message: impl Into<SharedString>,
    left_offset: f32,
    p: Palette,
    on_dismiss: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> AnyElement {
    div()
        .id(id.into())
        .absolute()
        .bottom(px(24.0))
        .left(px(left_offset))
        .px(px(16.0))
        .py(px(10.0))
        .rounded(px(10.0))
        .bg(p.toast_error_bg())
        .border_1()
        .border_color(p.danger)
        .shadow_md()
        .text_size(px(13.0))
        .text_color(p.danger)
        .cursor_pointer()
        .child(message.into())
        .on_click(cx.listener(move |this, _, window, cx| on_dismiss(this, window, cx)))
        .into_any_element()
}

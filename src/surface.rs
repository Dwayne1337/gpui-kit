use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, App, ElementId, IntoElement, MouseButton, MouseDownEvent,
    RenderOnce, Rgba, Window, div, prelude::*, px, rgb,
};

use crate::{
    components::{Icon, IconSource},
    theme::active_palette,
};

type PressHandler = Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

/// Icon control for a draggable surface. Activates on mouse-down and consumes that
/// press, so a parent drag gesture cannot swallow it before GPUI recognizes a click.
#[derive(IntoElement)]
pub struct PressIconButton {
    id: ElementId,
    icon: IconSource,
    size: f32,
    icon_size: f32,
    color: Rgba,
    occlude: bool,
    on_press: Option<PressHandler>,
}

impl PressIconButton {
    pub fn new(id: impl Into<ElementId>, icon: impl Into<IconSource>) -> Self {
        Self {
            id: id.into(),
            icon: icon.into(),
            size: 34.0,
            icon_size: 16.0,
            color: rgb(0xFFFFFF),
            occlude: false,
            on_press: None,
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = size;
        self
    }
    pub fn color(mut self, color: Rgba) -> Self {
        self.color = color;
        self
    }

    /// Use for controls over a native window drag region. Leave disabled for an
    /// in-app panel whose parent tracks hover: occlusion would hide its parent's hitbox.
    pub fn occlude(mut self) -> Self {
        self.occlude = true;
        self
    }

    pub fn on_press(
        mut self,
        handler: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_press = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for PressIconButton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .id(self.id)
            .size(px(self.size))
            .flex_none()
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .hover(|s| s.opacity(0.7))
            .when(self.occlude, |el| el.occlude())
            .child(Icon::new(self.icon).size(self.icon_size).color(self.color))
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                cx.stop_propagation();
                if let Some(handler) = &self.on_press {
                    handler(event, window, cx);
                }
            })
    }
}

/// A fading outline layer for hover-revealed content in a relative-positioned card.
/// The consumer supplies visibility and content; the kit owns the visual treatment.
#[derive(IntoElement)]
pub struct HoverOverlay {
    id: ElementId,
    content: AnyElement,
    border_color: Option<Rgba>,
    radius: f32,
    duration: Duration,
}

impl HoverOverlay {
    pub fn new(id: impl Into<ElementId>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            content: content.into_any_element(),
            border_color: None,
            radius: 11.0,
            duration: Duration::from_millis(160),
        }
    }

    pub fn border_color(mut self, color: Rgba) -> Self {
        self.border_color = Some(color);
        self
    }
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }
}

impl RenderOnce for HoverOverlay {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .absolute()
            .inset_0()
            .border_2()
            .border_color(
                self.border_color
                    .unwrap_or_else(|| active_palette(cx).accent),
            )
            .rounded(px(self.radius))
            .child(self.content)
            .with_animation(self.id, Animation::new(self.duration), |el, delta| {
                el.opacity(delta)
            })
    }
}

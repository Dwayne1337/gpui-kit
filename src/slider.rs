use std::{cell::Cell, rc::Rc};

use gpui::{
    App, Bounds, ElementId, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, RenderOnce, SharedString, Window, canvas, div, fill, point, prelude::*, px, rgb, size,
};

use crate::theme::{Palette, active_palette};

/// Clamp `value` into `min..=max` and optionally snap to increments of `step`.
pub fn snap_slider_value(value: f64, min: f64, max: f64, step: Option<f64>) -> f64 {
    if max <= min {
        return min;
    }
    let clamped = value.clamp(min, max);
    match step {
        Some(s) if s > 0.0 => {
            let steps = ((clamped - min) / s).round();
            (min + steps * s).clamp(min, max)
        }
        _ => clamped,
    }
}

type SliderHandler = Rc<dyn Fn(f64, &mut Window, &mut App)>;

/// Interactive horizontal slider with click-to-seek, smooth drag tracking (even when pointer moves
/// vertically outside the bar), optional step snapping, optional label/value readout, and
/// theme-aware track + thumb.
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    value: f64,
    min: f64,
    max: f64,
    step: Option<f64>,
    label: Option<SharedString>,
    value_label: Option<SharedString>,
    disabled: bool,
    show_thumb: bool,
    track_height: f32,
    palette: Option<Palette>,
    on_change: Option<SliderHandler>,
}

impl Slider {
    pub fn new(id: impl Into<ElementId>, value: f64, min: f64, max: f64) -> Self {
        Self {
            id: id.into(),
            value,
            min,
            max,
            step: None,
            label: None,
            value_label: None,
            disabled: false,
            show_thumb: true,
            track_height: 4.5,
            palette: None,
            on_change: None,
        }
    }

    pub fn step(mut self, step: f64) -> Self {
        self.step = Some(step);
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn value_label(mut self, label: impl Into<SharedString>) -> Self {
        self.value_label = Some(label.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn show_thumb(mut self, show: bool) -> Self {
        self.show_thumb = show;
        self
    }

    pub fn track_height(mut self, height_px: f32) -> Self {
        self.track_height = height_px.max(2.0);
        self
    }

    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
        self
    }

    pub fn on_change(mut self, f: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Slider {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette.unwrap_or_else(|| active_palette(cx));
        let min = self.min;
        let max = self.max;
        let step = self.step;
        let span = (max - min).max(f64::EPSILON);
        let fraction = ((self.value - min) / span).clamp(0.0, 1.0) as f32;
        let disabled = self.disabled;
        let show_thumb = self.show_thumb;
        let track_h = self.track_height;
        let on_change = self.on_change;

        let bar = div()
            .id(self.id)
            .w_full()
            .h(px(24.0))
            .flex_none()
            .when(disabled, |el| el.opacity(0.5))
            .when(!disabled, |el| el.cursor_pointer())
            .child(
                canvas(
                    move |_, window, _| {
                        // Scope state to the slider's element ID, retaining an active
                        // gesture when on_change causes the consumer to rebuild us.
                        window.with_global_id("slider-drag".into(), |id, window| {
                            window.with_element_state(id, |previous: Option<Rc<Cell<bool>>>, _| {
                                let dragging = previous.unwrap_or_default();
                                if disabled {
                                    dragging.set(false);
                                }
                                (dragging.clone(), dragging)
                            })
                        })
                    },
                    move |bounds: Bounds<Pixels>, dragging, window, _| {
                        let w = f32::from(bounds.size.width).max(1.0);
                        let h = f32::from(bounds.size.height);
                        let thumb_d = if show_thumb { 14.0 } else { 0.0 };
                        let pad = thumb_d * 0.5;
                        let usable_w = (w - thumb_d).max(1.0);
                        let track_y = (h - track_h) * 0.5;

                        // Track background
                        window.paint_quad(
                            fill(
                                Bounds::new(
                                    point(bounds.left() + px(pad), bounds.top() + px(track_y)),
                                    size(px(usable_w), px(track_h)),
                                ),
                                p.track_bg(),
                            )
                            .corner_radii(px(track_h * 0.5)),
                        );

                        // Active filled portion
                        let filled_w = (usable_w * fraction).max(0.0);
                        if filled_w > 0.5 {
                            window.paint_quad(
                                fill(
                                    Bounds::new(
                                        point(bounds.left() + px(pad), bounds.top() + px(track_y)),
                                        size(px(filled_w), px(track_h)),
                                    ),
                                    p.accent,
                                )
                                .corner_radii(px(track_h * 0.5)),
                            );
                        }

                        // Circular thumb
                        if show_thumb {
                            let thumb_x = pad + filled_w - thumb_d * 0.5;
                            let thumb_y = (h - thumb_d) * 0.5;
                            let outer = fill(
                                Bounds::new(
                                    point(bounds.left() + px(thumb_x), bounds.top() + px(thumb_y)),
                                    size(px(thumb_d), px(thumb_d)),
                                ),
                                rgb(0xFFFFFF),
                            )
                            .corner_radii(px(thumb_d * 0.5));
                            window.paint_quad(outer);

                            let inner_d = 6.0;
                            let inner_off = (thumb_d - inner_d) * 0.5;
                            window.paint_quad(
                                fill(
                                    Bounds::new(
                                        point(
                                            bounds.left() + px(thumb_x + inner_off),
                                            bounds.top() + px(thumb_y + inner_off),
                                        ),
                                        size(px(inner_d), px(inner_d)),
                                    ),
                                    p.accent,
                                )
                                .corner_radii(px(inner_d * 0.5)),
                            );
                        }

                        if disabled {
                            return;
                        }
                        let Some(on_change) = on_change.clone() else {
                            return;
                        };

                        let value_for_x = move |pos_x: Pixels| -> f64 {
                            let rel = f32::from(pos_x - bounds.left()) - pad;
                            let frac = (rel / usable_w).clamp(0.0, 1.0) as f64;
                            snap_slider_value(min + frac * (max - min), min, max, step)
                        };

                        window.on_mouse_event({
                            let dragging = dragging.clone();
                            let on_change = on_change.clone();
                            move |ev: &MouseDownEvent, phase, window, cx| {
                                if !phase.bubble()
                                    || ev.button != MouseButton::Left
                                    || !bounds.contains(&ev.position)
                                {
                                    return;
                                }
                                dragging.set(true);
                                let next = value_for_x(ev.position.x);
                                on_change(next, window, cx);
                                cx.stop_propagation();
                            }
                        });

                        window.on_mouse_event({
                            let dragging = dragging.clone();
                            move |ev: &MouseUpEvent, _, _, _| {
                                if ev.button == MouseButton::Left {
                                    dragging.set(false);
                                }
                            }
                        });

                        window.on_mouse_event({
                            let dragging = dragging.clone();
                            let on_change = on_change.clone();
                            move |ev: &MouseMoveEvent, phase, window, cx| {
                                if !phase.bubble() {
                                    return;
                                }
                                if !ev.dragging() {
                                    dragging.set(false);
                                    return;
                                }
                                if !dragging.get() && !bounds.contains(&ev.position) {
                                    return;
                                }
                                if dragging.get() {
                                    let next = value_for_x(ev.position.x);
                                    on_change(next, window, cx);
                                    cx.stop_propagation();
                                }
                            }
                        });
                    },
                )
                .size_full(),
            );

        if self.label.is_none() && self.value_label.is_none() {
            return div().w_full().child(bar);
        }

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(12.5))
                    .when_some(self.label, |el, lbl| {
                        el.child(div().text_color(p.text).child(lbl))
                    })
                    .when_some(self.value_label, |el, val| {
                        el.child(div().text_color(p.text_muted).child(val))
                    }),
            )
            .child(bar)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snaps_and_clamps_slider_values() {
        assert_eq!(snap_slider_value(50.0, 0.0, 100.0, None), 50.0);
        assert_eq!(snap_slider_value(-10.0, 0.0, 100.0, None), 0.0);
        assert_eq!(snap_slider_value(120.0, 0.0, 100.0, None), 100.0);
        assert_eq!(snap_slider_value(13.0, 0.0, 100.0, Some(5.0)), 15.0);
        assert_eq!(snap_slider_value(12.0, 0.0, 100.0, Some(5.0)), 10.0);
        assert!((snap_slider_value(1.26, 0.5, 2.0, Some(0.25)) - 1.25).abs() < 1e-6);
    }
}

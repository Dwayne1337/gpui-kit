use std::{cell::RefCell, rc::Rc};

use gpui::{
    AnyElement, Bounds, Context, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    ScrollHandle, SharedString, canvas, div, fill, point, prelude::*, px, size,
};

use crate::theme::Palette;

#[derive(Default)]
struct ScrollbarInner {
    drag_grab: Option<f32>,
    hovered: bool,
}

#[derive(Clone, Default)]
pub struct ScrollbarState(Rc<RefCell<ScrollbarInner>>);

/// Keep a usable grab target even for very large virtualized content.
fn vertical_geometry(track: Bounds<Pixels>, scroll: &ScrollHandle) -> (f32, f32, f32) {
    let height = f32::from(track.size.height).max(0.0);
    let viewport = f32::from(scroll.bounds().size.height);
    let max = f32::from(scroll.max_offset().y).max(0.0);
    let thumb = (height * viewport / (viewport + max).max(1.0))
        .max(48.0)
        .min(height);
    let travel = (height - thumb).max(0.0);
    let top = if max > 0.0 {
        -f32::from(scroll.offset().y) / max * travel
    } else {
        0.0
    };
    (top.clamp(0.0, travel), thumb, travel)
}

fn horizontal_geometry(track: Bounds<Pixels>, scroll: &ScrollHandle) -> (f32, f32, f32) {
    let width = f32::from(track.size.width).max(0.0);
    let viewport = f32::from(scroll.bounds().size.width);
    let max = f32::from(scroll.max_offset().x).max(0.0);
    let thumb = (width * viewport / (viewport + max).max(1.0))
        .max(32.0)
        .min(width);
    let travel = (width - thumb).max(0.0);
    let left = if max > 0.0 {
        -f32::from(scroll.offset().x) / max * travel
    } else {
        0.0
    };
    (left.clamp(0.0, travel), thumb, travel)
}

/// A constrained viewport with intrinsic-height content and a draggable scrollbar.
/// The parent must provide a bounded height (for example a full-height flex column).
/// Content stays in a non-shrinking wrapper so wrapped grids retain their scroll extent.
pub fn scroll_area<V: 'static>(
    id: impl Into<SharedString>,
    scroll: &ScrollHandle,
    state: &ScrollbarState,
    content: AnyElement,
    p: Palette,
    cx: &mut Context<V>,
) -> AnyElement {
    let id = id.into();
    div().flex_1().min_h(px(0.0)).w_full().overflow_hidden().flex()
        .child(div().id(id.clone()).flex_1().min_w(px(0.0)).h_full()
            .overflow_y_scroll().track_scroll(scroll)
            .child(div().w_full().flex_none().child(content)))
        .child(vertical_scrollbar(format!("{id}-bar"), scroll, state, p, cx))
        .into_any_element()
}

/// Interactive draggable vertical scrollbar bound to a `ScrollHandle` for any GPUI view `V`.
/// Expands and brightens subtly on hover or active drag.
pub fn vertical_scrollbar<V: 'static>(
    id: impl Into<SharedString>,
    scroll: &ScrollHandle,
    state: &ScrollbarState,
    p: Palette,
    cx: &mut Context<V>,
) -> AnyElement {
    let scroll = scroll.clone();
    let state = state.clone();
    let owner = cx.entity().downgrade();
    div()
        .id(id.into())
        .w(px(14.0))
        .h_full()
        .flex_none()
        .py(px(8.0))
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let (top, thumb, _) = vertical_geometry(bounds, &scroll);
                    let max = f32::from(scroll.max_offset().y);
                    if max <= 0.0 {
                        return;
                    }
                    let (dragging, hovered) = {
                        let inner = state.0.borrow();
                        (inner.drag_grab.is_some(), inner.hovered)
                    };
                    let active = dragging || hovered;
                    let thumb_w = if active { 9.0 } else { 6.0 };
                    let thumb_x = (f32::from(bounds.size.width) - thumb_w) * 0.5;
                    let thumb_color = if dragging {
                        p.text_muted
                    } else if hovered {
                        Palette::with_alpha(p.text_muted, 0.78)
                    } else {
                        Palette::with_alpha(p.text_subtle, 0.72)
                    };

                    window.paint_quad(
                        fill(
                            Bounds::new(
                                point(bounds.left() + px(thumb_x), bounds.top() + px(top)),
                                size(px(thumb_w), px(thumb)),
                            ),
                            thumb_color,
                        )
                        .corner_radii(px(thumb_w * 0.5)),
                    );

                    window.on_mouse_event({
                        let scroll = scroll.clone();
                        let state = state.clone();
                        let owner = owner.clone();
                        move |event: &MouseDownEvent, phase, _, cx| {
                            if !phase.bubble()
                                || event.button != MouseButton::Left
                                || !bounds.contains(&event.position)
                            {
                                return;
                            }
                            let (top, thumb, travel) = vertical_geometry(bounds, &scroll);
                            let y = f32::from(event.position.y - bounds.top());
                            let grab = if y >= top && y <= top + thumb {
                                y - top
                            } else {
                                thumb / 2.0
                            };
                            state.0.borrow_mut().drag_grab = Some(grab);
                            let fraction = ((y - grab) / travel.max(1.0)).clamp(0.0, 1.0);
                            let cur_x = scroll.offset().x;
                            scroll.set_offset(point(cur_x, -scroll.max_offset().y * fraction));
                            let _ = owner.update(cx, |_, cx| cx.notify());
                            cx.stop_propagation();
                        }
                    });
                    window.on_mouse_event({
                        let state = state.clone();
                        let owner = owner.clone();
                        move |event: &MouseUpEvent, _, _, cx| {
                            if event.button == MouseButton::Left
                                && state.0.borrow_mut().drag_grab.take().is_some()
                            {
                                let _ = owner.update(cx, |_, cx| cx.notify());
                            }
                        }
                    });
                    window.on_mouse_event({
                        let scroll = scroll.clone();
                        let state = state.clone();
                        let owner = owner.clone();
                        move |event: &MouseMoveEvent, phase, _, cx| {
                            if !phase.bubble() {
                                return;
                            }
                            let now_hovered = bounds.contains(&event.position);
                            let hover_changed = {
                                let mut inner = state.0.borrow_mut();
                                let prev = inner.hovered;
                                inner.hovered = now_hovered;
                                prev != now_hovered
                            };
                            if hover_changed {
                                let _ = owner.update(cx, |_, cx| cx.notify());
                            }
                            if !event.dragging() {
                                state.0.borrow_mut().drag_grab = None;
                                return;
                            }
                            let Some(grab) = state.0.borrow().drag_grab else {
                                return;
                            };
                            let (_, _, travel) = vertical_geometry(bounds, &scroll);
                            let fraction = ((f32::from(event.position.y - bounds.top()) - grab)
                                / travel.max(1.0))
                            .clamp(0.0, 1.0);
                            let cur_x = scroll.offset().x;
                            scroll.set_offset(point(cur_x, -scroll.max_offset().y * fraction));
                            let _ = owner.update(cx, |_, cx| cx.notify());
                        }
                    });
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// Interactive draggable horizontal scrollbar bound to a `ScrollHandle` for any GPUI view `V`.
pub fn horizontal_scrollbar<V: 'static>(
    id: impl Into<SharedString>,
    scroll: &ScrollHandle,
    state: &ScrollbarState,
    p: Palette,
    cx: &mut Context<V>,
) -> AnyElement {
    let scroll = scroll.clone();
    let state = state.clone();
    let owner = cx.entity().downgrade();
    div()
        .id(id.into())
        .h(px(14.0))
        .w_full()
        .flex_none()
        .px(px(8.0))
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let (left, thumb, _) = horizontal_geometry(bounds, &scroll);
                    let max = f32::from(scroll.max_offset().x);
                    if max <= 0.0 {
                        return;
                    }
                    let (dragging, hovered) = {
                        let inner = state.0.borrow();
                        (inner.drag_grab.is_some(), inner.hovered)
                    };
                    let active = dragging || hovered;
                    let thumb_h = if active { 7.0 } else { 5.0 };
                    let thumb_y = (f32::from(bounds.size.height) - thumb_h) * 0.5;
                    let thumb_color = if dragging {
                        p.text_muted
                    } else if hovered {
                        Palette::with_alpha(p.text_muted, 0.78)
                    } else {
                        Palette::with_alpha(p.text_subtle, 0.72)
                    };

                    window.paint_quad(
                        fill(
                            Bounds::new(
                                point(bounds.left() + px(left), bounds.top() + px(thumb_y)),
                                size(px(thumb), px(thumb_h)),
                            ),
                            thumb_color,
                        )
                        .corner_radii(px(thumb_h * 0.5)),
                    );

                    window.on_mouse_event({
                        let scroll = scroll.clone();
                        let state = state.clone();
                        let owner = owner.clone();
                        move |event: &MouseDownEvent, phase, _, cx| {
                            if !phase.bubble()
                                || event.button != MouseButton::Left
                                || !bounds.contains(&event.position)
                            {
                                return;
                            }
                            let (left, thumb, travel) = horizontal_geometry(bounds, &scroll);
                            let x = f32::from(event.position.x - bounds.left());
                            let grab = if x >= left && x <= left + thumb {
                                x - left
                            } else {
                                thumb / 2.0
                            };
                            state.0.borrow_mut().drag_grab = Some(grab);
                            let fraction = ((x - grab) / travel.max(1.0)).clamp(0.0, 1.0);
                            let cur_y = scroll.offset().y;
                            scroll.set_offset(point(-scroll.max_offset().x * fraction, cur_y));
                            let _ = owner.update(cx, |_, cx| cx.notify());
                            cx.stop_propagation();
                        }
                    });
                    window.on_mouse_event({
                        let state = state.clone();
                        let owner = owner.clone();
                        move |event: &MouseUpEvent, _, _, cx| {
                            if event.button == MouseButton::Left
                                && state.0.borrow_mut().drag_grab.take().is_some()
                            {
                                let _ = owner.update(cx, |_, cx| cx.notify());
                            }
                        }
                    });
                    window.on_mouse_event({
                        let scroll = scroll.clone();
                        let state = state.clone();
                        let owner = owner.clone();
                        move |event: &MouseMoveEvent, phase, _, cx| {
                            if !phase.bubble() {
                                return;
                            }
                            let now_hovered = bounds.contains(&event.position);
                            let hover_changed = {
                                let mut inner = state.0.borrow_mut();
                                let prev = inner.hovered;
                                inner.hovered = now_hovered;
                                prev != now_hovered
                            };
                            if hover_changed {
                                let _ = owner.update(cx, |_, cx| cx.notify());
                            }
                            if !event.dragging() {
                                state.0.borrow_mut().drag_grab = None;
                                return;
                            }
                            let Some(grab) = state.0.borrow().drag_grab else {
                                return;
                            };
                            let (_, _, travel) = horizontal_geometry(bounds, &scroll);
                            let fraction = ((f32::from(event.position.x - bounds.left()) - grab)
                                / travel.max(1.0))
                            .clamp(0.0, 1.0);
                            let cur_y = scroll.offset().y;
                            scroll.set_offset(point(-scroll.max_offset().x * fraction, cur_y));
                            let _ = owner.update(cx, |_, cx| cx.notify());
                        }
                    });
                },
            )
            .size_full(),
        )
        .into_any_element()
}

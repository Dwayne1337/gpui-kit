use std::ops::Range;

use gpui::{
    AnyElement, Context, ElementId, IntoElement, UniformListScrollHandle, Window, div, prelude::*,
    uniform_list,
};

/// Virtualized fixed-height vertical list wrapper around GPUI's `uniform_list`.
/// Only renders visible rows in the viewport, keeping 10k+ item lists fast at 120 FPS.
pub fn virtual_list<V, R, F>(
    id: impl Into<ElementId>,
    item_count: usize,
    scroll_handle: &UniformListScrollHandle,
    cx: &mut Context<V>,
    render_range: F,
) -> AnyElement
where
    V: 'static,
    R: IntoElement,
    F: 'static + Fn(&mut V, Range<usize>, &mut Window, &mut Context<V>) -> Vec<R>,
{
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(
            uniform_list(id, item_count, cx.processor(render_range))
                .track_scroll(scroll_handle)
                .flex_1()
                .size_full(),
        )
        .into_any_element()
}

/// Persistent geometry and scroll position for a responsive, fixed-height card grid.
#[derive(Clone, Default)]
pub struct VirtualGridState {
    pub scroll: UniformListScrollHandle,
    width: std::rc::Rc<std::cell::Cell<gpui::Pixels>>,
    row_height: std::rc::Rc<std::cell::Cell<f32>>,
    rendered_columns: std::rc::Rc<std::cell::Cell<usize>>,
    item_count: std::rc::Rc<std::cell::Cell<usize>>,
}

impl VirtualGridState {
    pub fn columns(&self, item_width: f32, gap: f32) -> usize {
        ((f32::from(self.width.get()) + gap) / (item_width + gap))
            .floor()
            .max(1.0) as usize
    }

    pub fn first_visible_item(&self, item_width: f32, gap: f32) -> usize {
        let row = (-f32::from(self.scroll_handle().offset().y) / self.row_height.get().max(1.0))
            .max(0.0)
            .floor() as usize;
        (row * self.columns(item_width, gap)).min(self.item_count.get().saturating_sub(1))
    }

    /// All cards whose rows intersect the viewport, including a partially visible
    /// bottom row. The range excludes rows merely rendered for measurement.
    pub fn visible_range(&self, item_width: f32, gap: f32) -> Range<usize> {
        let count = self.item_count.get();
        let handle = self.scroll_handle();
        let height = f32::from(handle.bounds().size.height);
        if count == 0 || height <= 0.0 {
            return 0..0;
        }
        let stride = self.row_height.get().max(1.0);
        let top = (-f32::from(handle.offset().y)).max(0.0);
        let columns = self.columns(item_width, gap);
        let start = (top / stride).floor() as usize * columns;
        let end = ((top + height) / stride).ceil() as usize * columns;
        start.min(count)..end.min(count)
    }

    pub fn scroll_handle(&self) -> gpui::ScrollHandle {
        self.scroll.0.borrow().base_handle.clone()
    }
}

/// Render only visible rows of fixed-width cards. `item_height` reserves room for
/// the tallest card (including wrapped labels), so image loads never move rows.
#[allow(
    clippy::too_many_arguments,
    reason = "Preserve the public grid API and its explicit layout metrics"
)]
pub fn virtual_grid<V, R, F>(
    id: impl Into<ElementId>,
    item_count: usize,
    state: &VirtualGridState,
    item_width: f32,
    item_height: f32,
    gap: f32,
    cx: &mut Context<V>,
    render_item: F,
) -> AnyElement
where
    V: 'static,
    R: IntoElement,
    F: 'static + Fn(&mut V, usize, &mut Window, &mut Context<V>) -> R,
{
    assert!(item_width.is_finite() && item_width > 0.0);
    assert!(item_height.is_finite() && item_height > 0.0);
    assert!(gap.is_finite() && gap >= 0.0);
    state.row_height.set(item_height + gap);
    state.item_count.set(item_count);
    let columns = state.columns(item_width, gap);
    let previous_columns = state.rendered_columns.replace(columns);
    if previous_columns > 0 && previous_columns != columns {
        // Keep the first visible card in view when the window changes width.
        let handle = state.scroll_handle();
        let offset = handle.offset();
        let stride = item_height + gap;
        let row = (-f32::from(offset.y) / stride).max(0.0).floor() as usize;
        let first = row * previous_columns;
        handle.set_offset(gpui::point(
            offset.x,
            gpui::px(-((first / columns) as f32 * stride)),
        ));
    }
    let width = state.width.clone();
    let owner = cx.entity().downgrade();
    div()
        .relative()
        .size_full()
        .min_h(gpui::px(0.0))
        .child(
            gpui::canvas(
                move |bounds, window, _cx| {
                    let previous = width.replace(bounds.size.width);
                    if previous != bounds.size.width {
                        let owner = owner.clone();
                        window.on_next_frame(move |_, cx| {
                            let _ = owner.update(cx, |_, cx| cx.notify());
                        });
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        )
        .child(
            uniform_list(
                id,
                item_count.div_ceil(columns),
                cx.processor(move |view, rows: Range<usize>, window, cx| {
                    rows.map(|row| {
                        div()
                            .h(gpui::px(item_height + gap))
                            .w_full()
                            .flex()
                            .gap(gpui::px(gap))
                            .children(
                                (row * columns..((row + 1) * columns).min(item_count))
                                    .map(|index| render_item(view, index, window, cx)),
                            )
                    })
                    .collect()
                }),
            )
            .track_scroll(&state.scroll)
            .size_full(),
        )
        .into_any_element()
}

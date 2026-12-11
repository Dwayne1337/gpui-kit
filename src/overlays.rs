use gpui::{AnyElement, Context, SharedString, Window, div, prelude::*, px, rgba};

use crate::{
    components::{icon_only_button, icon_svg},
    theme::Palette,
};

/// Attach a dropdown immediately after its trigger in a relative column.
/// Local anchored coordinates begin at the trigger's trailing layout position;
/// adding the trigger height again creates an unwanted gap.
pub fn dropdown_anchor() -> gpui::Anchored {
    gpui::anchored().anchor(gpui::Anchor::TopLeft)
        .position_mode(gpui::AnchoredPositionMode::Local)
        .position(gpui::point(px(0.0), px(6.0)))
        .snap_to_window_with_margin(px(10.0))
}

/// Attach a menu above a measured trigger, flipping below it at the window edge.
pub fn popover_above(target: gpui::Bounds<gpui::Pixels>) -> gpui::Anchored {
    gpui::anchored().anchor(gpui::Anchor::BottomRight)
        .attach(target, gpui::Anchor::TopRight)
        .offset(gpui::point(px(0.0), px(-6.0)))
        .position_mode(gpui::AnchoredPositionMode::Window)
        .snap_to_window_with_margin(px(10.0))
}

/// Full-window translucent backdrop that centers a modal dialog and absorbs scroll events.
pub fn modal_backdrop(body: AnyElement) -> AnyElement {
    div()
        .id("modal-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00000099))
        .occlude()
        .on_scroll(|_, _, cx| cx.stop_propagation())
        .flex()
        .items_center()
        .justify_center()
        .child(body)
        .into_any_element()
}

/// Theme-aware variant of [`modal_backdrop`] using [`Palette::backdrop`].
pub fn modal_backdrop_styled(body: AnyElement, p: Palette) -> AnyElement {
    div()
        .id("modal-backdrop")
        .absolute()
        .inset_0()
        .bg(p.backdrop())
        .occlude()
        .on_scroll(|_, _, cx| cx.stop_propagation())
        .flex()
        .items_center()
        .justify_center()
        .child(body)
        .into_any_element()
}

/// Standard modal dialog card with title header, close button, and body slot.
pub fn modal_shell<V: 'static>(
    title: impl Into<SharedString>,
    width: f32,
    p: Palette,
    body: AnyElement,
    on_close: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> AnyElement {
    div()
        .w(px(width))
        .p(px(22.0))
        .rounded(px(16.0))
        .bg(p.sidebar)
        .shadow_lg()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(17.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(p.text)
                        .child(title.into()),
                )
                .child(icon_only_button(
                    "modal-close-x",
                    "icons/x.svg",
                    p,
                    on_close,
                    cx,
                )),
        )
        .child(body)
        .into_any_element()
}

/// Section heading used above settings groups or forms.
pub fn section_heading(title: impl Into<SharedString>, p: Palette) -> impl IntoElement {
    div()
        .text_size(px(17.0))
        .font_weight(gpui::FontWeight::BOLD)
        .text_color(p.text)
        .child(title.into())
}

/// Vertical list of rows separated by subtle hairline dividers.
pub fn section_card(p: Palette, children: Vec<AnyElement>) -> impl IntoElement {
    div()
        .w_full()
        .flex_none()
        .flex()
        .flex_col()
        .children(children.into_iter().enumerate().map(|(i, row)| {
            div()
                .w_full()
                .flex_none()
                .py(px(18.0))
                .when(i > 0, |el| el.border_t_1().border_color(p.border))
                .child(row)
        }))
}

/// Two-column settings row with title + subtitle on the left and a control widget on the right.
pub fn setting_row(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    control: AnyElement,
    p: Palette,
) -> AnyElement {
    div()
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(24.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(p.text)
                        .child(title.into()),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .line_height(px(18.0))
                        .text_color(p.text_muted)
                        .child(subtitle.into()),
                ),
        )
        .child(div().flex_none().child(control))
        .into_any_element()
}

/// Anchored dropdown select menu with outside-click dismissal and active checkmark indicator.
#[allow(clippy::too_many_arguments)]
pub fn select_menu<V: 'static, T: Clone + 'static>(
    id: &'static str,
    selected_label: impl Into<SharedString>,
    expanded: bool,
    options: Vec<(SharedString, T)>,
    p: Palette,
    on_toggle: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    on_dismiss: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
    on_select: impl Fn(&mut V, T, &mut Window, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> AnyElement {
    let selected_label: SharedString = selected_label.into();
    let on_select = std::rc::Rc::new(on_select);
    let trigger_bounds = std::rc::Rc::new(std::cell::Cell::new(None::<gpui::Bounds<gpui::Pixels>>));
    let measured_trigger_bounds = std::rc::Rc::clone(&trigger_bounds);

    div()
        .relative()
        .flex_none()
        .child(
            div()
                .id(SharedString::from(format!("select-{id}")))
                .relative()
                .h(px(34.0))
                .w(px(170.0))
                .px(px(11.0))
                .rounded(px(7.0))
                .bg(p.surface)
                .hover(|s| s.bg(p.surface_hover))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .text_size(px(12.5))
                .text_color(p.text)
                .child(selected_label.clone())
                .child(icon_svg("icons/chevron-down.svg", 13.0, p.text_muted))
                .child(
                    gpui::canvas(
                        move |bounds, _, _| measured_trigger_bounds.set(Some(bounds)),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
                .on_click(cx.listener(move |this, _, window, cx| on_toggle(this, window, cx))),
        )
        .when(expanded, |el| {
            let selected_label = selected_label.clone();
            el.child(
                gpui::deferred(
                    gpui::anchored()
                        .anchor(gpui::Anchor::TopRight)
                        .position_mode(gpui::AnchoredPositionMode::Local)
                        .position(gpui::point(px(170.0), px(6.0)))
                        .snap_to_window_with_margin(px(8.0))
                        .child(
                            div()
                                .id(SharedString::from(format!("options-{id}")))
                                .w(px(224.0))
                                .p(px(5.0))
                                .rounded(px(10.0))
                                .bg(p.sidebar)
                                .shadow_lg()
                                .occlude()
                                .on_mouse_down_out(cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                                    // The trigger toggles on click. Dismissing on its mouse-down
                                    // would rerender it closed before mouse-up, reopening it.
                                    if !trigger_bounds.get().is_some_and(|bounds| bounds.contains(&event.position)) {
                                        on_dismiss(this, window, cx);
                                    }
                                }))
                                .flex()
                                .flex_col()
                                .children(options.into_iter().enumerate().map(|(i, (text, value))| {
                                    let is_selected = text == selected_label;
                                    let on_select = std::rc::Rc::clone(&on_select);
                                    div()
                                        .id(SharedString::from(format!("option-{id}-{i}")))
                                        .h(px(34.0))
                                        .flex_none()
                                        .px(px(9.0))
                                        .rounded(px(5.0))
                                        .hover(|s| s.bg(p.surface_hover))
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .text_size(px(12.5))
                                        .text_color(p.text)
                                        .child(text)
                                        .when(is_selected, |el| {
                                            el.child(icon_svg("icons/check.svg", 14.0, p.accent))
                                        })
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            on_select(this, value.clone(), window, cx);
                                        }))
                                        .into_any_element()
                                })),
                        ),
                )
                .with_priority(2),
            )
        })
        .into_any_element()
}

use std::{collections::HashMap, rc::Rc, time::Duration};

use gpui::{
    AnyElement, AnyView, App, Context, Entity, FocusHandle, Focusable, KeyDownEvent, MouseButton,
    Render, SharedString, Subscription, WeakEntity, Window, div, prelude::*, px,
};

use crate::{
    components::{Button, ButtonVariant, Icon},
    theme::{Palette, ThemeMode, active_palette, observe_system_theme, set_palette},
    window::{WindowControlsPosition, set_window_controls_visible, window_drag_area},
};

/// Severity style for toasts rendered by [`Root`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastKind {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

/// Toast notification queued onto a window [`Root`].
#[derive(Clone, Debug)]
pub struct Toast {
    pub id: u64,
    pub message: SharedString,
    pub kind: ToastKind,
    pub duration: Option<Duration>,
}

impl Toast {
    pub fn info(message: impl Into<SharedString>) -> Self {
        Self {
            id: 0,
            message: message.into(),
            kind: ToastKind::Info,
            duration: Some(Duration::from_secs(4)),
        }
    }

    pub fn success(message: impl Into<SharedString>) -> Self {
        Self {
            id: 0,
            message: message.into(),
            kind: ToastKind::Success,
            duration: Some(Duration::from_secs(3)),
        }
    }

    pub fn warning(message: impl Into<SharedString>) -> Self {
        Self {
            id: 0,
            message: message.into(),
            kind: ToastKind::Warning,
            duration: Some(Duration::from_secs(5)),
        }
    }

    pub fn error(message: impl Into<SharedString>) -> Self {
        Self {
            id: 0,
            message: message.into(),
            kind: ToastKind::Error,
            duration: Some(Duration::from_secs(6)),
        }
    }

    pub fn persistent(mut self) -> Self {
        self.duration = None;
        self
    }

    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = Some(duration);
        self
    }
}

/// Side edge for a slide-over [`Sheet`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SheetSide {
    Left,
    #[default]
    Right,
}

type OverlayBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type VoidHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Modal dialog entry managed by [`Root`].
pub struct DialogSpec {
    pub title: SharedString,
    pub width: f32,
    pub close_on_backdrop: bool,
    pub close_on_escape: bool,
    pub body: OverlayBuilder,
}

impl DialogSpec {
    pub fn new(
        title: impl Into<SharedString>,
        body: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            title: title.into(),
            width: 440.0,
            close_on_backdrop: true,
            close_on_escape: true,
            body: Rc::new(body),
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn close_on_backdrop(mut self, enabled: bool) -> Self {
        self.close_on_backdrop = enabled;
        self
    }

    pub fn close_on_escape(mut self, enabled: bool) -> Self {
        self.close_on_escape = enabled;
        self
    }
}

/// Ready-made confirmation / destructive-action modal dialog builder.
pub struct ConfirmDialog {
    pub title: SharedString,
    pub message: SharedString,
    pub confirm_label: SharedString,
    pub cancel_label: SharedString,
    pub destructive: bool,
    pub width: f32,
    pub on_confirm: Option<VoidHandler>,
    pub on_cancel: Option<VoidHandler>,
}

impl ConfirmDialog {
    pub fn new(title: impl Into<SharedString>, message: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            message: message.into(),
            confirm_label: SharedString::from("Confirm"),
            cancel_label: SharedString::from("Cancel"),
            destructive: false,
            width: 420.0,
            on_confirm: None,
            on_cancel: None,
        }
    }

    pub fn confirm_label(mut self, label: impl Into<SharedString>) -> Self {
        self.confirm_label = label.into();
        self
    }

    pub fn cancel_label(mut self, label: impl Into<SharedString>) -> Self {
        self.cancel_label = label.into();
        self
    }

    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn on_confirm(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(f));
        self
    }

    pub fn on_cancel(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }
}

/// Slide-over drawer / sheet panel hosted by [`Root`].
pub struct Sheet {
    pub title: SharedString,
    pub side: SheetSide,
    pub width: f32,
    pub close_on_backdrop: bool,
    pub body: OverlayBuilder,
}

impl Sheet {
    pub fn new(
        title: impl Into<SharedString>,
        body: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            title: title.into(),
            side: SheetSide::Right,
            width: 380.0,
            close_on_backdrop: true,
            body: Rc::new(body),
        }
    }

    pub fn side(mut self, side: SheetSide) -> Self {
        self.side = side;
        self
    }

    pub fn left(self) -> Self {
        self.side(SheetSide::Left)
    }

    pub fn right(self) -> Self {
        self.side(SheetSide::Right)
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub fn close_on_backdrop(mut self, enabled: bool) -> Self {
        self.close_on_backdrop = enabled;
        self
    }
}

struct RootRegistry {
    roots: Vec<WeakEntity<Root>>,
}

impl gpui::Global for RootRegistry {}

/// Window-level overlay & chrome host.
///
/// Wrap your app's main view in `Root::new(view, window, cx)` to get:
/// - Stacked auto-dismissing toasts (`Root::push_toast`)
/// - Modal dialog stack + `ConfirmDialog` (`Root::open_dialog`, `Root::open_confirm`)
/// - Slide-over `Sheet` drawers (`Root::open_sheet`)
/// - Automatic `Escape` key dismissal for active overlays
/// - Optional automatic `window_drag_area()` and macOS traffic-light positioning
/// - Optional automatic `ThemeMode::System` OS appearance tracking
pub struct Root {
    view: AnyView,
    focus_handle: FocusHandle,
    dialogs: Vec<DialogSpec>,
    sheet: Option<Sheet>,
    toasts: Vec<Toast>,
    toast_tasks: HashMap<u64, gpui::Task<()>>,
    next_toast_id: u64,
    with_window_chrome: bool,
    window_controls_pos: WindowControlsPosition,
    _appearance_sub: Option<Subscription>,
}

impl Root {
    pub fn new(view: impl Into<AnyView>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let entity = cx.entity().downgrade();
        if cx.has_global::<RootRegistry>() {
            let reg = cx.global_mut::<RootRegistry>();
            reg.roots.retain(|r| r.upgrade().is_some());
            reg.roots.push(entity);
        } else {
            cx.set_global(RootRegistry {
                roots: vec![entity],
            });
        }

        let _ = window;
        Self {
            view: view.into(),
            focus_handle: cx.focus_handle(),
            dialogs: Vec::new(),
            sheet: None,
            toasts: Vec::new(),
            toast_tasks: HashMap::new(),
            next_toast_id: 1,
            with_window_chrome: true,
            window_controls_pos: WindowControlsPosition::default(),
            _appearance_sub: None,
        }
    }

    /// Enable or disable the default top-strip `window_drag_area()` and traffic light positioning.
    pub fn with_window_chrome(mut self, enabled: bool) -> Self {
        self.with_window_chrome = enabled;
        self
    }

    /// Override the native macOS traffic-light origin, measured from the content's
    /// top-left corner. The default remains `WindowControlsPosition::default()`.
    /// Use the same position in `window_options_with_controls_position` at creation.
    pub fn with_window_controls_position(mut self, position: WindowControlsPosition) -> Self {
        self.window_controls_pos = position;
        self
    }

    /// Automatically observe OS light/dark appearance changes and refresh the global `Palette`
    /// whenever `mode` is `ThemeMode::System`.
    pub fn observe_system_theme(
        mut self,
        mode: ThemeMode,
        accent_hex: impl Into<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let accent_hex = accent_hex.into();
        set_palette(cx, Palette::for_window(mode, &accent_hex, window));
        let root = cx.entity().downgrade();
        self._appearance_sub = Some(observe_system_theme(window, move |window, cx| {
            set_palette(cx, Palette::for_window(mode, &accent_hex, window));
            let _ = root.update(cx, |_, cx| cx.notify());
        }));
        self
    }

    pub fn active_root(cx: &App) -> Option<Entity<Root>> {
        cx.try_global::<RootRegistry>()
            .and_then(|reg| reg.roots.iter().rev().find_map(|w| w.upgrade()))
    }

    /// Push a toast onto the active window [`Root`] (returning its toast id).
    pub fn push_toast(toast: Toast, cx: &mut App) -> Option<u64> {
        let root = Self::active_root(cx)?;
        Some(root.update(cx, |r, cx| r.add_toast(toast, cx)))
    }

    /// Dismiss a specific toast id on the active window [`Root`].
    pub fn dismiss_toast(id: u64, cx: &mut App) {
        if let Some(root) = Self::active_root(cx) {
            root.update(cx, |r, cx| r.remove_toast(id, cx));
        }
    }

    /// Open a modal dialog on the active window [`Root`].
    pub fn open_dialog(dialog: DialogSpec, cx: &mut App) {
        if let Some(root) = Self::active_root(cx) {
            root.update(cx, |r, cx| r.push_dialog(dialog, cx));
        }
    }

    /// Open a ready-made confirmation dialog on the active window [`Root`].
    pub fn open_confirm(confirm: ConfirmDialog, cx: &mut App) {
        if let Some(root) = Self::active_root(cx) {
            root.update(cx, |r, cx| r.push_confirm(confirm, cx));
        }
    }

    /// Open a slide-over sheet drawer on the active window [`Root`].
    pub fn open_sheet(sheet: Sheet, cx: &mut App) {
        if let Some(root) = Self::active_root(cx) {
            root.update(cx, |r, cx| {
                r.sheet = Some(sheet);
                cx.notify();
            });
        }
    }

    /// Close the topmost modal dialog on the active window [`Root`].
    pub fn close_dialog(cx: &mut App) {
        if let Some(root) = Self::active_root(cx) {
            root.update(cx, |r, cx| {
                r.dialogs.pop();
                cx.notify();
            });
        }
    }

    /// Close any open slide-over sheet on the active window [`Root`].
    pub fn close_sheet(cx: &mut App) {
        if let Some(root) = Self::active_root(cx) {
            root.update(cx, |r, cx| {
                r.sheet = None;
                cx.notify();
            });
        }
    }

    pub fn add_toast(&mut self, mut toast: Toast, cx: &mut Context<Self>) -> u64 {
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        toast.id = id;
        let duration = toast.duration;
        self.toasts.push(toast);
        if self.toasts.len() > 5 {
            let removed = self.toasts.remove(0);
            self.toast_tasks.remove(&removed.id);
        }
        if let Some(dur) = duration {
            let task = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(dur).await;
                let _ = this.update(cx, |r, cx| r.remove_toast(id, cx));
            });
            // The root owns only timers for visible toasts. Replacing or
            // dismissing a toast (or closing the window) cancels its timer.
            self.toast_tasks.insert(id, task);
        }
        cx.notify();
        id
    }

    pub fn remove_toast(&mut self, id: u64, cx: &mut Context<Self>) {
        let before = self.toasts.len();
        self.toasts.retain(|t| t.id != id);
        self.toast_tasks.remove(&id);
        if self.toasts.len() != before {
            cx.notify();
        }
    }

    pub fn toast_count(&self) -> usize {
        self.toasts.len()
    }

    pub fn dialog_count(&self) -> usize {
        self.dialogs.len()
    }

    pub fn has_sheet(&self) -> bool {
        self.sheet.is_some()
    }

    pub fn push_dialog(&mut self, dialog: DialogSpec, cx: &mut Context<Self>) {
        self.dialogs.push(dialog);
        cx.notify();
    }

    pub fn push_confirm(&mut self, confirm: ConfirmDialog, cx: &mut Context<Self>) {
        let message = confirm.message;
        let confirm_label = confirm.confirm_label;
        let cancel_label = confirm.cancel_label;
        let destructive = confirm.destructive;
        let on_confirm = confirm.on_confirm;
        let on_cancel = confirm.on_cancel;
        let root = cx.entity().downgrade();

        let dialog = DialogSpec::new(confirm.title, move |_window, cx| {
            let p = active_palette(cx);
            let root_cancel = root.clone();
            let root_confirm = root.clone();
            let on_cancel = on_cancel.clone();
            let on_confirm = on_confirm.clone();

            div()
                .flex()
                .flex_col()
                .gap(px(18.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .line_height(px(20.0))
                        .text_color(p.text_muted)
                        .child(message.clone()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(8.0))
                        .child(
                            Button::new("velorra-confirm-cancel")
                                .secondary()
                                .label(cancel_label.clone())
                                .on_click(move |_, window, cx| {
                                    let _ = root_cancel.update(cx, |r, cx| {
                                        r.dialogs.pop();
                                        cx.notify();
                                    });
                                    if let Some(ref cb) = on_cancel {
                                        cb(window, cx);
                                    }
                                }),
                        )
                        .child(
                            Button::new("velorra-confirm-ok")
                                .variant(if destructive {
                                    ButtonVariant::Danger
                                } else {
                                    ButtonVariant::Primary
                                })
                                .label(confirm_label.clone())
                                .on_click(move |_, window, cx| {
                                    let _ = root_confirm.update(cx, |r, cx| {
                                        r.dialogs.pop();
                                        cx.notify();
                                    });
                                    if let Some(ref cb) = on_confirm {
                                        cb(window, cx);
                                    }
                                }),
                        ),
                )
                .into_any_element()
        })
        .width(confirm.width);

        self.push_dialog(dialog, cx);
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key.as_str() == "escape" {
            if let Some(top) = self.dialogs.last()
                && top.close_on_escape
            {
                self.dialogs.pop();
                cx.stop_propagation();
                cx.notify();
                return;
            }
            if self.sheet.is_some() {
                self.sheet = None;
                cx.stop_propagation();
                cx.notify();
            }
        }
    }
}

impl Focusable for Root {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = active_palette(cx);
        if self.with_window_chrome {
            set_window_controls_visible(window, true, self.window_controls_pos);
        }

        let dialog_layer = self.dialogs.last().map(|spec| {
            let body = (spec.body)(window, cx);
            let close_on_backdrop = spec.close_on_backdrop;
            let title = spec.title.clone();
            let width = spec.width;
            let root_close = cx.entity().downgrade();

            div()
                .id("velorra-root-dialog-backdrop")
                .absolute()
                .inset_0()
                .bg(p.backdrop())
                .occlude()
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .when(close_on_backdrop, |el| {
                    el.on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.dialogs.pop();
                            cx.notify();
                        }),
                    )
                })
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .id("velorra-root-dialog-card")
                        .w(px(width))
                        .p(px(22.0))
                        .rounded(px(16.0))
                        .bg(p.elevated)
                        .border_1()
                        .border_color(p.border_strong)
                        .shadow_lg()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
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
                                        .child(title),
                                )
                                .child(
                                    Button::icon_only("velorra-root-dialog-close", "icons/x.svg")
                                        .on_click(move |_, _, cx| {
                                            let _ = root_close.update(cx, |r, cx| {
                                                r.dialogs.pop();
                                                cx.notify();
                                            });
                                        }),
                                ),
                        )
                        .child(body),
                )
        });

        let sheet_layer = self.sheet.as_ref().map(|sheet| {
            let body = (sheet.body)(window, cx);
            let title = sheet.title.clone();
            let width = sheet.width;
            let side = sheet.side;
            let close_on_backdrop = sheet.close_on_backdrop;
            let root_close = cx.entity().downgrade();

            div()
                .id("velorra-root-sheet-backdrop")
                .absolute()
                .inset_0()
                .bg(p.backdrop())
                .occlude()
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .when(close_on_backdrop, |el| {
                    el.on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.sheet = None;
                            cx.notify();
                        }),
                    )
                })
                .flex()
                .when(side == SheetSide::Left, |el| el.justify_start())
                .when(side == SheetSide::Right, |el| el.justify_end())
                .child(
                    div()
                        .id("velorra-root-sheet-panel")
                        .w(px(width))
                        .h_full()
                        .p(px(22.0))
                        .bg(p.elevated)
                        .when(side == SheetSide::Left, |el| {
                            el.border_r_1().border_color(p.border_strong)
                        })
                        .when(side == SheetSide::Right, |el| {
                            el.border_l_1().border_color(p.border_strong)
                        })
                        .shadow_lg()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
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
                                        .text_size(px(16.5))
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(p.text)
                                        .child(title),
                                )
                                .child(
                                    Button::icon_only("velorra-root-sheet-close", "icons/x.svg")
                                        .on_click(move |_, _, cx| {
                                            let _ = root_close.update(cx, |r, cx| {
                                                r.sheet = None;
                                                cx.notify();
                                            });
                                        }),
                                ),
                        )
                        .child(div().flex_1().min_h(px(0.0)).child(body)),
                )
        });

        let toasts = self.toasts.clone();

        div()
            .id("velorra-root")
            .relative()
            .size_full()
            .bg(p.bg)
            .text_color(p.text)
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .child(self.view.clone())
            .when(self.with_window_chrome, |el| el.child(window_drag_area()))
            .when_some(sheet_layer, |el, sheet| el.child(sheet))
            .when_some(dialog_layer, |el, dialog| el.child(dialog))
            .when(!toasts.is_empty(), |el| {
                el.child(
                    div()
                        .absolute()
                        .bottom(px(20.0))
                        .right(px(20.0))
                        .flex()
                        .flex_col()
                        .items_end()
                        .gap(px(8.0))
                        .children(toasts.into_iter().map(|toast| {
                            let (bg, border, fg, icon) = match toast.kind {
                                ToastKind::Info => (p.elevated, p.accent, p.text, "icons/info.svg"),
                                ToastKind::Success => {
                                    (p.elevated, p.success, p.text, "icons/check-circle.svg")
                                }
                                ToastKind::Warning => {
                                    (p.elevated, p.warning, p.text, "icons/alert-triangle.svg")
                                }
                                ToastKind::Error => (
                                    p.toast_error_bg(),
                                    p.danger,
                                    p.danger,
                                    "icons/alert-circle.svg",
                                ),
                            };
                            let icon_col = match toast.kind {
                                ToastKind::Info => p.accent,
                                ToastKind::Success => p.success,
                                ToastKind::Warning => p.warning,
                                ToastKind::Error => p.danger,
                            };
                            let id = toast.id;
                            div()
                                .id(SharedString::from(format!("velorra-toast-{id}")))
                                .max_w(px(380.0))
                                .px(px(14.0))
                                .py(px(10.0))
                                .rounded(px(10.0))
                                .bg(bg)
                                .border_1()
                                .border_color(border)
                                .shadow_lg()
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .gap(px(9.0))
                                .text_size(px(13.0))
                                .text_color(fg)
                                .child(Icon::from_path(icon).size(15.0).color(icon_col))
                                .child(toast.message)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.remove_toast(id, cx);
                                }))
                        })),
                )
            })
    }
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;

    struct EmptyView;

    impl Render for EmptyView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    #[gpui::test]
    async fn replaced_and_dismissed_toasts_cancel_their_timers(cx: &mut gpui::TestAppContext) {
        let (root, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|_| EmptyView);
            Root::new(view, window, cx).with_window_chrome(false)
        });
        root.update(cx, |root, cx| {
            for _ in 0..1000 {
                root.add_toast(Toast::info("Queued").duration(Duration::from_secs(60)), cx);
            }
            assert_eq!(root.toasts.len(), 5);
            assert_eq!(root.toast_tasks.len(), 5);
            let ids: Vec<_> = root.toasts.iter().map(|toast| toast.id).collect();
            for id in ids {
                root.remove_toast(id, cx);
            }
            assert!(root.toast_tasks.is_empty());
            root.add_toast(Toast::info("Expires").duration(Duration::from_secs(1)), cx);
        });
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
        root.read_with(cx, |root, _| {
            assert!(root.toasts.is_empty());
            assert!(root.toast_tasks.is_empty());
        });
    }
}

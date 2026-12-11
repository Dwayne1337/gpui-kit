use gpui::{
    AnyElement, App, Div, ElementId, MouseButton, MouseDownEvent, SharedString, Stateful,
    TitlebarOptions, Window, WindowControlArea, WindowOptions, div, point, prelude::*, px,
};

/// Keep app controls below the native traffic lights and draggable top strip.
pub const WINDOW_TOP_INSET: f32 = 46.0;

/// Standard kit window defaults: content extends to the top edge, with a transparent
/// native titlebar and consistent traffic light positioning.
///
/// Use this instead of `gpui::WindowOptions::default()` for main application windows.
/// Other options remain GPUI defaults and can be overridden with struct update syntax.
/// Borderless players, floating windows and other specialized windows can still use
/// GPUI's options directly.
pub fn window_options(title: impl Into<SharedString>) -> WindowOptions {
    window_options_with_controls_position(title, WindowControlsPosition::default())
}

/// Standard window defaults with a custom macOS traffic-light origin.
/// Pair with `Root::with_window_controls_position` to retain the origin after
/// AppKit relayouts, resizing, or restoring the native controls.
pub fn window_options_with_controls_position(
    title: impl Into<SharedString>,
    pos: WindowControlsPosition,
) -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(pos.left), px(pos.top))),
        }),
        #[cfg(target_os = "linux")]
        window_decorations: Some(gpui::WindowDecorations::Client),
        ..WindowOptions::default()
    }
}

/// A native draggable region. Double-click zooms the containing window.
pub fn window_drag_region(id: impl Into<ElementId>) -> Stateful<Div> {
    window_drag_region_with_double_click(id, |_, window, _| window.zoom_window())
}

/// A draggable surface whose double-click action belongs to the consumer.
/// Interactive children on a native drag region must occlude the surface hitbox.
pub fn window_drag_region_with_double_click(
    id: impl Into<ElementId>,
    on_double_click: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .window_control_area(WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            if event.click_count >= 2 {
                on_double_click(event, window, cx);
            } else {
                window.start_window_move();
            }
        })
}

/// Defaults for a resizable, titlebar-free floating utility window.
/// Consumers provide bounds, minimum size and display selection.
pub fn floating_window_options() -> WindowOptions {
    WindowOptions {
        // X11 PopUp bypasses the WM; Floating is transient and gets hidden when
        // its parent is minimized. PiP must be independently managed instead.
        kind: if cfg!(target_os = "linux") {
            gpui::WindowKind::Normal
        } else {
            gpui::WindowKind::PopUp
        },
        #[cfg(target_os = "linux")]
        window_decorations: Some(gpui::WindowDecorations::Client),
        is_minimizable: false,
        focus: false,
        titlebar: None,
        ..WindowOptions::default()
    }
}

/// A reserved title strip with native traffic-light space on macOS and window
/// control hit regions elsewhere. The consumer owns close/quit policy.
pub fn window_titlebar(
    window: &Window,
    p: crate::theme::Palette,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    // X11 without a compositor may reject client decorations. Let the WM supply
    // its frame in that case instead of drawing a second set of controls.
    if cfg!(target_os = "linux") && matches!(window.window_decorations(), gpui::Decorations::Server)
    {
        return div().into_any_element();
    }
    let controls = window_drag_region("velorra-titlebar-sidebar")
        .w(px(crate::theme::SIDEBAR_WIDTH))
        .h_full()
        .flex_none()
        .bg(p.sidebar)
        .border_r_1()
        .border_color(p.border)
        .flex()
        .items_center();
    #[cfg(not(target_os = "macos"))]
    let controls = {
        let on_close = std::rc::Rc::new(on_close);
        controls.children(
            [
                ("window-close", "icons/x.svg", WindowControlArea::Close),
                ("window-minimize", "icons/minus.svg", WindowControlArea::Min),
                (
                    "window-maximize",
                    "icons/maximize.svg",
                    WindowControlArea::Max,
                ),
            ]
            .into_iter()
            .map(|(id, icon, area)| {
                let on_close = on_close.clone();
                div()
                    .id(id)
                    .w(px(46.0))
                    .h_full()
                    .occlude()
                    .window_control_area(area)
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(|style| style.bg(p.surface_hover))
                    .child(crate::components::icon_svg(icon, 16.0, p.text))
                    .on_click(move |_, window, cx| match area {
                        WindowControlArea::Min => window.minimize_window(),
                        WindowControlArea::Max => window.zoom_window(),
                        WindowControlArea::Close => on_close(window, cx),
                        _ => {}
                    })
            }),
        )
    };
    #[cfg(target_os = "macos")]
    let _ = on_close;
    div()
        .id("velorra-titlebar")
        .w_full()
        .h(px(WINDOW_TOP_INSET))
        .flex_none()
        .bg(p.bg)
        .flex()
        .items_center()
        .child(controls)
        .child(
            window_drag_region("velorra-titlebar-drag")
                .flex_1()
                .h_full(),
        )
        .into_any_element()
}

/// Resize edges for Linux client-decorated windows. Add last to a relative root.
/// Native frames on other platforms already provide their own resize hit regions.
pub fn window_resize_handles(window: &Window) -> AnyElement {
    #[cfg(target_os = "linux")]
    if let gpui::Decorations::Client { tiling } = window.window_decorations() {
        use gpui::{CursorStyle, ResizeEdge};
        let edge_size = px(5.0);
        let mut handles = div().absolute().inset_0();
        for (index, edge, enabled) in [
            (0usize, ResizeEdge::Top, !tiling.top),
            (1, ResizeEdge::Bottom, !tiling.bottom),
            (2, ResizeEdge::Left, !tiling.left),
            (3, ResizeEdge::Right, !tiling.right),
            (4, ResizeEdge::TopLeft, !tiling.top && !tiling.left),
            (5, ResizeEdge::TopRight, !tiling.top && !tiling.right),
            (6, ResizeEdge::BottomLeft, !tiling.bottom && !tiling.left),
            (7, ResizeEdge::BottomRight, !tiling.bottom && !tiling.right),
        ] {
            if !enabled {
                continue;
            }
            let handle = div().id(("window-resize", index)).absolute().occlude();
            let handle = match edge {
                ResizeEdge::Top => handle.top_0().left(edge_size).right(edge_size).h(edge_size),
                ResizeEdge::Bottom => handle
                    .bottom_0()
                    .left(edge_size)
                    .right(edge_size)
                    .h(edge_size),
                ResizeEdge::Left => handle
                    .left_0()
                    .top(edge_size)
                    .bottom(edge_size)
                    .w(edge_size),
                ResizeEdge::Right => handle
                    .right_0()
                    .top(edge_size)
                    .bottom(edge_size)
                    .w(edge_size),
                ResizeEdge::TopLeft => handle.top_0().left_0().size(edge_size),
                ResizeEdge::TopRight => handle.top_0().right_0().size(edge_size),
                ResizeEdge::BottomLeft => handle.bottom_0().left_0().size(edge_size),
                ResizeEdge::BottomRight => handle.bottom_0().right_0().size(edge_size),
            };
            handles = handles.child(
                handle
                    .cursor(match edge {
                        ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
                        ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
                        ResizeEdge::TopLeft | ResizeEdge::BottomRight => {
                            CursorStyle::ResizeUpLeftDownRight
                        }
                        ResizeEdge::TopRight | ResizeEdge::BottomLeft => {
                            CursorStyle::ResizeUpRightDownLeft
                        }
                    })
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        cx.stop_propagation();
                        window.start_window_resize(edge);
                    }),
            );
        }
        return handles.into_any_element();
    }
    let _ = window;
    div().into_any_element()
}

/// Transparent overlay for the top of a relative-positioned root view. Add it after
/// the app content to support window dragging and double-click zoom. Native traffic
/// lights remain managed by the platform. Keep interactive app controls below
/// `WINDOW_TOP_INSET` in this strip.
pub fn window_drag_area() -> impl IntoElement {
    window_drag_region("velorra-window-drag-area")
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(WINDOW_TOP_INSET))
}

/// Desired origin of macOS standard window controls (traffic lights) inside the content view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowControlsPosition {
    pub left: f32,
    pub top: f32,
}

impl Default for WindowControlsPosition {
    fn default() -> Self {
        Self {
            left: 14.0,
            top: 22.0,
        }
    }
}

/// Keep the previous Metal drawable at its original scale during native resizing.
/// Call once after creating a window, before its first frame. AppKit otherwise
/// stretches the old drawable between layout and presentation, making fixed-size
/// cards and text jump until the next frame arrives. No-op outside macOS.
pub fn stabilize_window_resize(window: &Window) {
    #[cfg(all(target_os = "macos", feature = "macos-window"))]
    macos::stabilize_window_resize(window);
    #[cfg(not(all(target_os = "macos", feature = "macos-window")))]
    let _ = window;
}

/// Show or hide native macOS window controls (traffic lights) and restore custom traffic light
/// positioning after AppKit lays out the titlebar. No-op on non-macOS platforms.
pub fn set_window_controls_visible(window: &Window, visible: bool, pos: WindowControlsPosition) {
    #[cfg(all(target_os = "macos", feature = "macos-window"))]
    macos::set_window_controls_visible(window, visible, pos);
    #[cfg(not(all(target_os = "macos", feature = "macos-window")))]
    {
        let _ = (window, visible, pos);
    }
}

/// Configure a borderless window to stay above other windows on macOS and X11.
/// Wayland stacking remains controlled by the compositor.
pub fn configure_floating_window(window: &Window) {
    #[cfg(all(target_os = "macos", feature = "macos-window"))]
    macos::configure_floating_window(window);
    #[cfg(target_os = "linux")]
    let _ = linux::configure_floating_window(window);
    #[cfg(not(all(target_os = "macos", feature = "macos-window")))]
    {
        let _ = window;
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use x11rb::{
        connection::Connection,
        protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, PropMode},
        wrapper::ConnectionExt as _,
    };

    pub(super) fn configure_floating_window(
        window: &gpui::Window,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let id = match HasWindowHandle::window_handle(window)?.as_raw() {
            RawWindowHandle::Xcb(handle) => handle.window.get(),
            RawWindowHandle::Xlib(handle) => handle.window.try_into()?,
            _ => return Ok(()),
        };
        let (connection, _) = x11rb::connect(None)?;
        let root = connection.query_tree(id)?.reply()?.root;
        let state = connection
            .intern_atom(false, b"_NET_WM_STATE")?
            .reply()?
            .atom;
        let above = connection
            .intern_atom(false, b"_NET_WM_STATE_ABOVE")?
            .reply()?
            .atom;
        let skip_taskbar = connection
            .intern_atom(false, b"_NET_WM_STATE_SKIP_TASKBAR")?
            .reply()?
            .atom;
        // Preserve existing states and cover both pre-map and already managed windows.
        let mut states: Vec<u32> = connection
            .get_property(false, id, state, AtomEnum::ATOM, 0, u32::MAX)?
            .reply()?
            .value32()
            .into_iter()
            .flatten()
            .collect();
        for atom in [above, skip_taskbar] {
            if !states.contains(&atom) {
                states.push(atom);
            }
        }
        connection.change_property32(PropMode::REPLACE, id, state, AtomEnum::ATOM, &states)?;
        connection.send_event(
            false,
            root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            ClientMessageEvent::new(32, id, state, [1, above, skip_taskbar, 1, 0]),
        )?;
        connection.flush()?;
        Ok(())
    }
}

/// Hide a window without destroying it (uses AppKit `orderOut:` on macOS, falls back to minimize).
pub fn hide_window(window: &Window) {
    #[cfg(all(target_os = "macos", feature = "macos-window"))]
    if macos::set_visible(window, false) {
        return;
    }
    window.minimize_window();
}

/// Restore a previously hidden/minimized window, refreshing GPUI and optionally activating it.
pub fn show_window(window: &mut Window, activate: bool) {
    #[cfg(all(target_os = "macos", feature = "macos-window"))]
    macos::set_visible(window, true);
    window.refresh();
    if activate {
        window.activate_window();
    }
}

#[cfg(all(target_os = "macos", feature = "macos-window"))]
mod macos {
    use gpui::Window;
    use objc2::msg_send;
    use objc2_foundation::{NSPoint, NSRect};
    use raw_window_handle::HasWindowHandle;

    use super::WindowControlsPosition;

    pub fn stabilize_window_resize(window: &Window) {
        if let Ok(handle) = HasWindowHandle::window_handle(window)
            && let raw_window_handle::RawWindowHandle::AppKit(handle) = handle.as_raw()
        {
            // SAFETY: GPUI owns the view and backing layer; this runs on its UI
            // thread and borrows both only for this synchronous configuration.
            unsafe {
                let view = handle.ns_view.as_ptr() as *mut objc2::runtime::AnyObject;
                let layer: *mut objc2::runtime::AnyObject = msg_send![view, layer];
                if !layer.is_null() {
                    let gravity = objc2_foundation::NSString::from_str("topLeft");
                    let _: () = msg_send![layer, setContentsGravity: &*gravity];
                }
            }
        }
    }

    pub fn set_window_controls_visible(
        window: &Window,
        visible: bool,
        pos: WindowControlsPosition,
    ) {
        if let Ok(handle) = HasWindowHandle::window_handle(window)
            && let raw_window_handle::RawWindowHandle::AppKit(handle) = handle.as_raw()
        {
            // SAFETY: GPUI owns the AppKit view and calls this on its UI thread.
            // All returned objects are borrowed only for this synchronous update.
            unsafe {
                let view = handle.ns_view.as_ptr() as *mut objc2::runtime::AnyObject;
                let native: *mut objc2::runtime::AnyObject = msg_send![view, window];
                if native.is_null() {
                    return;
                }
                let mut restored = false;
                for kind in 0..3usize {
                    let button: *mut objc2::runtime::AnyObject =
                        msg_send![native, standardWindowButton: kind];
                    if !button.is_null() {
                        let hidden: bool = msg_send![button, isHidden];
                        if hidden == visible {
                            let _: () = msg_send![button, setHidden: !visible];
                            restored |= visible;
                        }
                    }
                }
                if visible && !window.is_fullscreen() {
                    // Showing a standard button can make AppKit restore its default
                    // titlebar layout. Finish that layout before restoring our positions.
                    let content: *mut objc2::runtime::AnyObject = msg_send![native, contentView];
                    if content.is_null() {
                        return;
                    }
                    let frame_view: *mut objc2::runtime::AnyObject = msg_send![content, superview];
                    if restored && !frame_view.is_null() {
                        let _: () = msg_send![frame_view, layoutSubtreeIfNeeded];
                    }
                    let view_bounds: NSRect = msg_send![view, bounds];
                    let flipped: bool = msg_send![view, isFlipped];
                    for kind in 0..3usize {
                        let button: *mut objc2::runtime::AnyObject =
                            msg_send![native, standardWindowButton: kind];
                        if button.is_null() {
                            continue;
                        }
                        let parent: *mut objc2::runtime::AnyObject = msg_send![button, superview];
                        if parent.is_null() {
                            continue;
                        }
                        let current: NSRect = msg_send![button, frame];
                        let y = if flipped {
                            f64::from(pos.top)
                        } else {
                            view_bounds.size.height - f64::from(pos.top) - current.size.height
                        };
                        let desired = NSRect::new(
                            NSPoint::new(f64::from(pos.left) + kind as f64 * 23.0, y),
                            current.size,
                        );
                        let positioned: NSRect =
                            msg_send![parent, convertRect: desired, fromView: view];
                        if (current.origin.x - positioned.origin.x).abs() > 0.01
                            || (current.origin.y - positioned.origin.y).abs() > 0.01
                        {
                            let _: () = msg_send![button, setFrame: positioned];
                        }
                    }
                }
            }
        }
    }

    pub fn configure_floating_window(window: &Window) {
        if let Ok(handle) = HasWindowHandle::window_handle(window)
            && let raw_window_handle::RawWindowHandle::AppKit(handle) = handle.as_raw()
        {
            // SAFETY: The live GPUI window keeps its AppKit objects alive on
            // the UI thread. No borrowed pointer escapes this function.
            unsafe {
                let view = handle.ns_view.as_ptr() as *mut objc2::runtime::AnyObject;
                let native: *mut objc2::runtime::AnyObject = msg_send![view, window];
                if native.is_null() {
                    return;
                }
                // Stay visible when another app becomes active, floating above regular windows
                // without covering system menus.
                let _: () = msg_send![native, setHidesOnDeactivate: false];
                let _: () = msg_send![native, setLevel: 3isize];
                // GPUI's titlebar-free windows omit native resize/close flags.
                // Restore those behaviors while keeping every titlebar control hidden.
                let mask: usize = msg_send![native, styleMask];
                let _: () = msg_send![native, setStyleMask: mask | 2 | 8];
                for kind in 0..3usize {
                    let button: *mut objc2::runtime::AnyObject =
                        msg_send![native, standardWindowButton: kind];
                    if !button.is_null() {
                        let _: () = msg_send![button, setHidden: true];
                    }
                }
            }
        }
    }

    pub fn set_visible(window: &Window, visible: bool) -> bool {
        if let Ok(handle) = HasWindowHandle::window_handle(window)
            && let raw_window_handle::RawWindowHandle::AppKit(handle) = handle.as_raw()
        {
            // SAFETY: These synchronous AppKit calls borrow the live GPUI
            // window on its UI thread and do not transfer ownership.
            unsafe {
                let view = handle.ns_view.as_ptr() as *mut objc2::runtime::AnyObject;
                let native: *mut objc2::runtime::AnyObject = msg_send![view, window];
                if native.is_null() {
                    return false;
                }
                let nil = std::ptr::null_mut::<objc2::runtime::AnyObject>();
                if visible {
                    let minimized: bool = msg_send![native, isMiniaturized];
                    if minimized {
                        let _: () = msg_send![native, deminiaturize: nil];
                    }
                    // orderFront restores the window without activating another app.
                    let _: () = msg_send![native, orderFront: nil];
                } else {
                    let _: () = msg_send![native, orderOut: nil];
                }
                return true;
            }
        }
        false
    }
}

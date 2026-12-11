//! Opt-in agent debugging, background-window visual verification, and automation bridge.
//!
//! This module is compiled **only** when the opt-in `debug-bridge` Cargo feature is enabled
//! (disabled by default so production release builds never include automation hooks).
//!
//! At runtime, the bridge activates **only** when the `VELORRA_DEBUG_DIR` environment variable is
//! set; otherwise [`attach_debug_bridge`] is a no-op.
//!
//! When active, the bridge polls `<VELORRA_DEBUG_DIR>/command.json`, executes built-in window /
//! mouse / keyboard commands (or app-specific commands registered via [`DebugHooks`]), forces a
//! background layer flush on macOS so headless/occluded windows stay rendered for ScreenCaptureKit,
//! writes `<VELORRA_DEBUG_DIR>/response.json`, and continuously updates
//! `<VELORRA_DEBUG_DIR>/state.json`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::{App, Context, Keystroke, Modifiers, Render, Window, px, size};
use serde_json::{Value, json};

/// Environment variable pointing to the directory used for `command.json`, `response.json`, and
/// `state.json`.
pub const DEBUG_DIR_ENV: &str = "VELORRA_DEBUG_DIR";

/// Environment variable (alternative to `--background`) that keeps the app from stealing focus.
pub const BACKGROUND_ENV: &str = "VELORRA_BACKGROUND";

/// Environment variable overriding initial window size in `<width>x<height>` logical pixels
/// (for example `1440x900`) during debug/test runs.
pub const WINDOW_SIZE_ENV: &str = "VELORRA_WINDOW_SIZE";

/// Returns `true` when the app was launched in non-focus-stealing background verification mode
/// (`--background` CLI flag or `VELORRA_BACKGROUND=1`).
pub fn is_background_launch() -> bool {
    std::env::args().any(|arg| arg == "--background")
        || std::env::var(BACKGROUND_ENV)
            .ok()
            .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
}

/// Returns the configured debug bridge directory from [`DEBUG_DIR_ENV`], if set and non-empty.
pub fn debug_dir_from_env() -> Option<PathBuf> {
    std::env::var(DEBUG_DIR_ENV)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

/// Parses a `<width>x<height>` window size string into finite positive logical pixel dimensions.
pub fn parse_window_size(raw: &str) -> Option<(f32, f32)> {
    let trimmed = raw.trim();
    let (w, h) = trimmed
        .split_once('x')
        .or_else(|| trimmed.split_once('X'))?;
    let width = w.trim().parse::<f32>().ok()?;
    let height = h.trim().parse::<f32>().ok()?;
    (width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0)
        .then_some((width, height))
}

/// Returns an optional initial window size override from [`WINDOW_SIZE_ENV`] (`WxH`).
pub fn window_size_from_env() -> Option<(f32, f32)> {
    std::env::var(WINDOW_SIZE_ENV)
        .ok()
        .and_then(|raw| parse_window_size(&raw))
}

type StateHook<V> = Box<dyn Fn(&V, &Window, &App) -> Value>;
type CommandHook<V> =
    Box<dyn Fn(&str, &Value, &mut V, &mut Window, &mut Context<V>) -> Result<Value, String>>;

/// App-specific state inspector and command handler attached to the debug bridge.
pub struct DebugHooks<V> {
    on_state: Option<StateHook<V>>,
    on_command: Option<CommandHook<V>>,
    poll_interval: Duration,
}

impl<V> Default for DebugHooks<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V> DebugHooks<V> {
    pub fn new() -> Self {
        Self {
            on_state: None,
            on_command: None,
            poll_interval: Duration::from_millis(50),
        }
    }

    /// Provide custom JSON serialized under the `"app"` key of `state.json`.
    pub fn on_state(mut self, f: impl Fn(&V, &Window, &App) -> Value + 'static) -> Self {
        self.on_state = Some(Box::new(f));
        self
    }

    /// Handle app-specific commands (e.g. navigation, opening modals, toggling views).
    /// Returning `Ok(value)` responds with `{"ok": true, "result": value}`.
    pub fn on_command(
        mut self,
        f: impl Fn(&str, &Value, &mut V, &mut Window, &mut Context<V>) -> Result<Value, String>
        + 'static,
    ) -> Self {
        self.on_command = Some(Box::new(f));
        self
    }

    /// Override the command polling interval (defaults to 50ms).
    pub fn poll_interval(mut self, interval: Duration) -> Self {
        self.poll_interval = interval.max(Duration::from_millis(10));
        self
    }
}

/// Attach the file-based automation & inspection bridge for root view `V` if `VELORRA_DEBUG_DIR`
/// is set. Does nothing in normal app runs.
pub fn attach_debug_bridge<V: Render + 'static>(cx: &mut App, hooks: DebugHooks<V>) {
    let Some(dir) = debug_dir_from_env() else {
        return;
    };
    attach_debug_bridge_in(cx, dir, hooks);
}

/// Attach the debug bridge in an explicit directory (useful for tests or custom CLI flags).
pub fn attach_debug_bridge_in<V: Render + 'static>(
    cx: &mut App,
    dir: PathBuf,
    hooks: DebugHooks<V>,
) {
    let _ = std::fs::create_dir_all(&dir);
    let poll_interval = hooks.poll_interval;
    let command_path = dir.join("command.json");
    let response_path = dir.join("response.json");
    let state_path = dir.join("state.json");

    cx.spawn(async move |cx| {
        let mut tick: u64 = 0;
        loop {
            cx.background_executor().timer(poll_interval).await;
            tick = tick.wrapping_add(1);
            cx.update(|cx| {
                let main = cx
                    .windows()
                    .into_iter()
                    .find_map(|window| window.downcast::<V>());

                let mut handled_command = false;
                if let Ok(raw) = std::fs::read_to_string(&command_path) {
                    let _ = std::fs::remove_file(&command_path);
                    handled_command = true;
                    match serde_json::from_str::<Value>(&raw) {
                        Err(err) => {
                            let _ = write_json_atomic(
                                &response_path,
                                &json!({
                                    "ok": false,
                                    "error": format!("Invalid command JSON: {err}"),
                                }),
                            );
                        }
                        Ok(cmd) => {
                            let id = cmd.get("id").cloned();
                            let action = cmd
                                .get("action")
                                .and_then(Value::as_str)
                                .unwrap_or_default();

                            if action == "quit" {
                                let _ = write_json_atomic(
                                    &response_path,
                                    &build_response(id, Ok(json!({ "quitting": true }))),
                                );
                                cx.quit();
                                return;
                            }

                            if action == "ping" {
                                let _ = write_json_atomic(
                                    &response_path,
                                    &build_response(id, Ok(json!({ "pid": std::process::id() }))),
                                );
                            } else if let Some(main_handle) = main {
                                let result = main_handle
                                    .update(cx, |view, window, cx| {
                                        execute_command(action, &cmd, view, window, cx, &hooks)
                                    })
                                    .unwrap_or_else(|e| Err(format!("Window update failed: {e}")));

                                cx.refresh_windows();
                                let _ = main_handle.update(cx, |_, window, _| {
                                    flush_window_layer(window);
                                });

                                let _ =
                                    write_json_atomic(&response_path, &build_response(id, result));
                            } else {
                                let _ = write_json_atomic(
                                    &response_path,
                                    &build_response(
                                        id,
                                        Err("No active window found for debug target".into()),
                                    ),
                                );
                            }
                        }
                    }
                }

                // Periodically refresh state.json and keep background Metal frames flushed.
                if let Some(main_handle) = main
                    && (handled_command || tick.is_multiple_of(4))
                {
                    if handled_command {
                        cx.refresh_windows();
                    }
                    if let Ok(report) = main_handle.update(cx, |view, window, cx| {
                        flush_window_layer(window);
                        build_state_snapshot(view, window, cx, &hooks)
                    }) {
                        let _ = write_json_atomic(&state_path, &report);
                    }
                }
            });
        }
    })
    .detach();
}

fn execute_command<V: Render + 'static>(
    action: &str,
    cmd: &Value,
    view: &mut V,
    window: &mut Window,
    cx: &mut Context<V>,
    hooks: &DebugHooks<V>,
) -> Result<Value, String> {
    match action {
        "state" => Ok(build_state_snapshot(view, window, cx, hooks)),
        "flush" => {
            cx.notify();
            flush_window_layer(window);
            Ok(json!({ "flushed": true }))
        }
        "resize" => {
            let width =
                cmd.get("width")
                    .and_then(Value::as_f64)
                    .ok_or_else(|| "Missing numeric `width`".to_string())? as f32;
            let height =
                cmd.get("height")
                    .and_then(Value::as_f64)
                    .ok_or_else(|| "Missing numeric `height`".to_string())? as f32;
            window.resize(size(px(width), px(height)));
            cx.notify();
            Ok(json!({ "width": width, "height": height }))
        }
        "fullscreen" => {
            window.toggle_fullscreen();
            cx.notify();
            Ok(json!({ "is_fullscreen": window.is_fullscreen() }))
        }
        "activate" => {
            window.activate_window();
            Ok(json!({ "activated": true }))
        }
        "hide" => {
            crate::window::hide_window(window);
            Ok(json!({ "hidden": true }))
        }
        "show" => {
            let activate = cmd
                .get("activate")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            crate::window::show_window(window, activate);
            Ok(json!({ "shown": true, "activated": activate }))
        }
        "click" => {
            let x = cmd
                .get("x")
                .and_then(Value::as_f64)
                .ok_or_else(|| "Missing numeric `x`".to_string())?;
            let y = cmd
                .get("y")
                .and_then(Value::as_f64)
                .ok_or_else(|| "Missing numeric `y`".to_string())?;
            let clicks = cmd
                .get("clicks")
                .and_then(Value::as_i64)
                .unwrap_or(1)
                .max(1) as isize;
            let right_button = cmd
                .get("button")
                .and_then(Value::as_str)
                .is_some_and(|b| b.eq_ignore_ascii_case("right"));
            dispatch_mouse_click(window, x, y, clicks, right_button)?;
            Ok(json!({ "clicked": [x, y], "clicks": clicks }))
        }
        "move" => {
            let x = cmd
                .get("x")
                .and_then(Value::as_f64)
                .ok_or_else(|| "Missing numeric `x`".to_string())?;
            let y = cmd
                .get("y")
                .and_then(Value::as_f64)
                .ok_or_else(|| "Missing numeric `y`".to_string())?;
            dispatch_mouse_move(window, x, y)?;
            Ok(json!({ "moved": [x, y] }))
        }
        "scroll" => {
            let number = |name| {
                cmd.get(name)
                    .and_then(Value::as_f64)
                    .map(|value| value as f32)
                    .ok_or_else(|| format!("Missing numeric `{name}`"))
            };
            let position = gpui::point(px(number("x")?), px(number("y")?));
            let delta = gpui::ScrollDelta::Pixels(gpui::point(
                px(number("delta_x")?),
                px(number("delta_y")?),
            ));
            let touch_phase = match cmd.get("phase").and_then(Value::as_str).unwrap_or("moved") {
                "started" => gpui::TouchPhase::Started,
                "moved" => gpui::TouchPhase::Moved,
                "ended" => gpui::TouchPhase::Ended,
                _ => return Err("Invalid scroll phase: expected started, moved, or ended".into()),
            };
            window.defer(cx, move |window, cx| {
                window.dispatch_event(
                    gpui::PlatformInput::Scroll(gpui::ScrollEvent {
                        position,
                        delta,
                        touch_phase,
                        ..Default::default()
                    }),
                    cx,
                );
            });
            Ok(json!({ "scrolled": true }))
        }
        "drag" => {
            let from_x = cmd
                .get("from_x")
                .and_then(Value::as_f64)
                .ok_or_else(|| "Missing numeric `from_x`".to_string())?;
            let from_y = cmd
                .get("from_y")
                .and_then(Value::as_f64)
                .ok_or_else(|| "Missing numeric `from_y`".to_string())?;
            let to_x = cmd
                .get("to_x")
                .and_then(Value::as_f64)
                .ok_or_else(|| "Missing numeric `to_x`".to_string())?;
            let to_y = cmd
                .get("to_y")
                .and_then(Value::as_f64)
                .ok_or_else(|| "Missing numeric `to_y`".to_string())?;
            let steps = cmd
                .get("steps")
                .and_then(Value::as_u64)
                .unwrap_or(6)
                .clamp(1, 60) as usize;
            dispatch_mouse_drag(window, from_x, from_y, to_x, to_y, steps)?;
            Ok(json!({ "dragged": [[from_x, from_y], [to_x, to_y]] }))
        }
        "key" => {
            let key_str = cmd
                .get("key")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing string `key`".to_string())?;
            let key = Keystroke::parse_with_os(key_str, cx.platform_info().os)
                .map_err(|e| e.to_string())?;
            window.defer(cx, move |window, cx| {
                window.dispatch_keystroke(key, cx);
            });
            cx.notify();
            Ok(json!({ "key": key_str }))
        }
        "type" => {
            let text = cmd
                .get("text")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing string `text`".to_string())?
                .to_owned();
            let typed = text.clone();
            window.defer(cx, move |window, cx| {
                window.dispatch_keystroke(
                    Keystroke {
                        key: String::new(),
                        key_char: Some(text),
                        modifiers: Modifiers::default(),
                    },
                    cx,
                );
            });
            cx.notify();
            Ok(json!({ "typed": typed }))
        }
        other => {
            if let Some(handler) = &hooks.on_command {
                let res = handler(other, cmd, view, window, cx)?;
                cx.notify();
                Ok(res)
            } else {
                Err(format!("Unknown debug action: `{other}`"))
            }
        }
    }
}

fn build_state_snapshot<V>(view: &V, window: &Window, cx: &App, hooks: &DebugHooks<V>) -> Value {
    let viewport = window.viewport_size();
    let app_state = hooks
        .on_state
        .as_ref()
        .map(|f| f(view, window, cx))
        .unwrap_or(Value::Null);

    json!({
        "pid": std::process::id(),
        "viewport": {
            "width": f32::from(viewport.width),
            "height": f32::from(viewport.height),
        },
        "scale_factor": window.scale_factor(),
        "is_fullscreen": window.is_fullscreen(),
        "window_controls_hidden": window_controls_hidden(window),
        "app": app_state,
    })
}

fn build_response(id: Option<Value>, result: Result<Value, String>) -> Value {
    match result {
        Ok(value) => json!({
            "id": id,
            "ok": true,
            "result": value,
        }),
        Err(error) => json!({
            "id": id,
            "ok": false,
            "error": error,
        }),
    }
}

fn write_json_atomic(path: &Path, value: &Value) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    let body = serde_json::to_string_pretty(value)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(&tmp, body)?;
    std::fs::rename(tmp, path)
}

fn flush_window_layer(window: &Window) {
    #[cfg(all(target_os = "macos", feature = "macos-window"))]
    macos_debug::flush_window_layer(window);
    #[cfg(not(all(target_os = "macos", feature = "macos-window")))]
    {
        let _ = window;
    }
}

fn window_controls_hidden(window: &Window) -> Option<[bool; 3]> {
    #[cfg(all(target_os = "macos", feature = "macos-window"))]
    {
        macos_debug::window_controls_hidden(window)
    }
    #[cfg(not(all(target_os = "macos", feature = "macos-window")))]
    {
        let _ = window;
        None
    }
}

fn dispatch_mouse_click(
    window: &Window,
    x: f64,
    y: f64,
    clicks: isize,
    right_button: bool,
) -> Result<(), String> {
    #[cfg(all(target_os = "macos", feature = "macos-window"))]
    {
        macos_debug::dispatch_mouse_click(window, x, y, clicks, right_button)
    }
    #[cfg(not(all(target_os = "macos", feature = "macos-window")))]
    {
        let _ = (window, x, y, clicks, right_button);
        Err("Synthetic mouse events require macOS with the `macos-window` feature".into())
    }
}

fn dispatch_mouse_move(window: &Window, x: f64, y: f64) -> Result<(), String> {
    #[cfg(all(target_os = "macos", feature = "macos-window"))]
    {
        macos_debug::dispatch_mouse_move(window, x, y)
    }
    #[cfg(not(all(target_os = "macos", feature = "macos-window")))]
    {
        let _ = (window, x, y);
        Err("Synthetic mouse events require macOS with the `macos-window` feature".into())
    }
}

fn dispatch_mouse_drag(
    window: &Window,
    from_x: f64,
    from_y: f64,
    to_x: f64,
    to_y: f64,
    steps: usize,
) -> Result<(), String> {
    #[cfg(all(target_os = "macos", feature = "macos-window"))]
    {
        macos_debug::dispatch_mouse_drag(window, from_x, from_y, to_x, to_y, steps)
    }
    #[cfg(not(all(target_os = "macos", feature = "macos-window")))]
    {
        let _ = (window, from_x, from_y, to_x, to_y, steps);
        Err("Synthetic mouse events require macOS with the `macos-window` feature".into())
    }
}

#[cfg(all(target_os = "macos", feature = "macos-window"))]
mod macos_debug {
    use gpui::Window;
    use objc2::{class, msg_send, sel};
    use objc2_foundation::NSPoint;
    use raw_window_handle::HasWindowHandle;

    // SAFETY: Callers run on GPUI's UI thread and must not keep these borrowed
    // pointers beyond the synchronous operation on the supplied live window.
    unsafe fn appkit_view_and_window(
        window: &Window,
    ) -> Result<
        (
            *mut objc2::runtime::AnyObject,
            *mut objc2::runtime::AnyObject,
        ),
        String,
    > {
        let handle = HasWindowHandle::window_handle(window)
            .map_err(|e| format!("Could not read window handle: {e}"))?;
        let raw_window_handle::RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return Err("Window is not backed by AppKit".into());
        };
        let view = handle.ns_view.as_ptr() as *mut objc2::runtime::AnyObject;
        let native: *mut objc2::runtime::AnyObject = unsafe { msg_send![view, window] };
        if native.is_null() {
            return Err("NSView has no attached NSWindow".into());
        }
        Ok((view, native))
    }

    pub fn flush_window_layer(window: &Window) {
        unsafe {
            if let Ok((view, _)) = appkit_view_and_window(window) {
                let layer: *mut objc2::runtime::AnyObject = msg_send![view, layer];
                if !layer.is_null() {
                    let _: () = msg_send![
                        view,
                        performSelector: sel!(displayLayer:),
                        withObject: layer,
                        afterDelay: 0.01f64,
                    ];
                }
            }
        }
    }

    pub fn window_controls_hidden(window: &Window) -> Option<[bool; 3]> {
        unsafe {
            let (_, native) = appkit_view_and_window(window).ok()?;
            let mut hidden = [false; 3];
            for (kind, slot) in hidden.iter_mut().enumerate() {
                let button: *mut objc2::runtime::AnyObject =
                    msg_send![native, standardWindowButton: kind];
                if !button.is_null() {
                    *slot = msg_send![button, isHidden];
                }
            }
            Some(hidden)
        }
    }

    pub fn dispatch_mouse_move(window: &Window, x: f64, y: f64) -> Result<(), String> {
        unsafe {
            let (view, native) = appkit_view_and_window(window)?;
            let number: isize = msg_send![native, windowNumber];
            let h = f64::from(f32::from(window.viewport_size().height));
            let event: *mut objc2::runtime::AnyObject = msg_send![
                class!(NSEvent),
                mouseEventWithType: 5u64,
                location: NSPoint::new(x, h - y),
                modifierFlags: 0u64,
                timestamp: 0f64,
                windowNumber: number,
                context: std::ptr::null_mut::<objc2::runtime::AnyObject>(),
                eventNumber: 1isize,
                clickCount: 0isize,
                pressure: 0f32,
            ];
            let _: () = msg_send![
                view,
                performSelector: sel!(mouseMoved:),
                withObject: event,
                afterDelay: 0.01f64,
            ];
            Ok(())
        }
    }

    pub fn dispatch_mouse_click(
        window: &Window,
        x: f64,
        y: f64,
        clicks: isize,
        right_button: bool,
    ) -> Result<(), String> {
        unsafe {
            let (view, native) = appkit_view_and_window(window)?;
            let number: isize = msg_send![native, windowNumber];
            let h = f64::from(f32::from(window.viewport_size().height));
            let (down_kind, down_sel, up_kind, up_sel) = if right_button {
                (3u64, sel!(rightMouseDown:), 4u64, sel!(rightMouseUp:))
            } else {
                (1u64, sel!(mouseDown:), 2u64, sel!(mouseUp:))
            };
            let steps = [
                (5u64, sel!(mouseMoved:), 0.01f64, 0isize),
                (down_kind, down_sel, 0.03f64, clicks),
                (up_kind, up_sel, 0.09f64, clicks),
            ];
            for (kind, selector, delay, click_count) in steps {
                let event: *mut objc2::runtime::AnyObject = msg_send![
                    class!(NSEvent),
                    mouseEventWithType: kind,
                    location: NSPoint::new(x, h - y),
                    modifierFlags: 0u64,
                    timestamp: 0f64,
                    windowNumber: number,
                    context: std::ptr::null_mut::<objc2::runtime::AnyObject>(),
                    eventNumber: 1isize,
                    clickCount: click_count,
                    pressure: 1f32,
                ];
                let _: () = msg_send![
                    view,
                    performSelector: selector,
                    withObject: event,
                    afterDelay: delay,
                ];
            }
            Ok(())
        }
    }

    pub fn dispatch_mouse_drag(
        window: &Window,
        from_x: f64,
        from_y: f64,
        to_x: f64,
        to_y: f64,
        steps: usize,
    ) -> Result<(), String> {
        unsafe {
            let (view, native) = appkit_view_and_window(window)?;
            let number: isize = msg_send![native, windowNumber];
            let h = f64::from(f32::from(window.viewport_size().height));

            let send = |kind: u64, selector: objc2::runtime::Sel, x: f64, y: f64, delay: f64| {
                let event: *mut objc2::runtime::AnyObject = msg_send![
                    class!(NSEvent),
                    mouseEventWithType: kind,
                    location: NSPoint::new(x, h - y),
                    modifierFlags: 0u64,
                    timestamp: 0f64,
                    windowNumber: number,
                    context: std::ptr::null_mut::<objc2::runtime::AnyObject>(),
                    eventNumber: 1isize,
                    clickCount: 1isize,
                    pressure: 1f32,
                ];
                let _: () = msg_send![
                    view,
                    performSelector: selector,
                    withObject: event,
                    afterDelay: delay,
                ];
            };

            send(5, sel!(mouseMoved:), from_x, from_y, 0.01);
            send(1, sel!(mouseDown:), from_x, from_y, 0.03);
            for i in 1..=steps {
                let t = i as f64 / steps as f64;
                let x = from_x + (to_x - from_x) * t;
                let y = from_y + (to_y - from_y) * t;
                send(6, sel!(mouseDragged:), x, y, 0.04 + t * 0.14);
            }
            send(2, sel!(mouseUp:), to_x, to_y, 0.20);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_json_atomic_replaces_file_cleanly() {
        let dir = std::env::temp_dir().join(format!("velorra-debug-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let target = dir.join("state.json");
        write_json_atomic(&target, &json!({ "step": 1 })).unwrap();
        write_json_atomic(&target, &json!({ "step": 2 })).unwrap();
        let parsed: Value =
            serde_json::from_str(&std::fs::read_to_string(&target).unwrap()).unwrap();
        assert_eq!(parsed["step"], 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn response_format_wraps_ok_and_err() {
        let ok = build_response(Some(json!("r1")), Ok(json!({"done": true})));
        assert_eq!(ok["ok"], true);
        assert_eq!(ok["id"], "r1");
        assert_eq!(ok["result"]["done"], true);

        let err = build_response(None, Err("boom".into()));
        assert_eq!(err["ok"], false);
        assert_eq!(err["error"], "boom");
    }

    #[test]
    fn parse_window_size_handles_valid_and_invalid_values() {
        assert_eq!(parse_window_size("1440x900"), Some((1440.0, 900.0)));
        assert_eq!(parse_window_size(" 1280X720 "), Some((1280.0, 720.0)));
        assert_eq!(parse_window_size("0x900"), None);
        assert_eq!(parse_window_size("-100x900"), None);
        assert_eq!(parse_window_size("NaNx900"), None);
        assert_eq!(parse_window_size("1440"), None);
    }
}

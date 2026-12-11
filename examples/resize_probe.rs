//! Native regression probe for AppKit stretching a stale Metal drawable.
//! Build with `--all-features` on macOS and use the debug bridge's `hold_resize`
//! command to compare `anchor:false` with `anchor:true`. It intentionally holds
//! the next frame for two seconds, allowing ScreenCaptureKit to capture the
//! intermediate compositor state that headless layout tests cannot exercise.

#[cfg(all(target_os = "macos", feature = "debug-bridge", feature = "image-cache"))]
mod probe {
    use gpui::{prelude::*, *};
    use objc2::{class, msg_send};
    use objc2_foundation::{NSSize, NSString};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use serde_json::json;
    struct Probe;
    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .bg(rgb(0))
                .flex()
                .child(div().w(px(264.0)).h_full().flex_none().bg(rgb(0x151515)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .p(px(28.0))
                        .flex()
                        .gap(px(14.0))
                        .children((0..4).map(|i| {
                            div()
                                .w(px(154.0))
                                .flex_none()
                                .flex()
                                .flex_col()
                                .gap(px(7.0))
                                .child(div().w(px(154.0)).h(px(231.0)).bg(rgb(if i % 2 == 0 {
                                    0xFF3333
                                } else {
                                    0x3366FF
                                })))
                                .child(div().text_color(rgb(0xFFFFFF)).child(format!("Card {i}")))
                        })),
                )
        }
    }
    pub fn run() {
        gpui_platform::application().run(|cx| {
            cx.open_window(
                WindowOptions {
                    focus: false,
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: point(px(200.0), px(100.0)),
                        size: size(px(1000.0), px(600.0)),
                    })),
                    ..velorra::window_options("Resize probe")
                },
                |_, cx| cx.new(|_| Probe),
            )
            .detach();
            velorra::attach_debug_bridge(
                cx,
                velorra::DebugHooks::<Probe>::new().on_command(|action, cmd, _, window, _| {
                    if action != "hold_resize" {
                        return Err("Unknown action".into());
                    }
                    let RawWindowHandle::AppKit(raw) =
                        HasWindowHandle::window_handle(window).unwrap().as_raw()
                    else {
                        unreachable!()
                    };
                    unsafe {
                        let view = raw.ns_view.as_ptr() as *mut objc2::runtime::AnyObject;
                        let native: *mut objc2::runtime::AnyObject = msg_send![view, window];
                        let layer: *mut objc2::runtime::AnyObject = msg_send![view, layer];
                        if cmd["anchor"].as_bool().unwrap_or(false) {
                            velorra::stabilize_window_resize(window);
                        } else {
                            let gravity = NSString::from_str("resize");
                            let _: () = msg_send![layer, setContentsGravity: &*gravity];
                        }
                        let width = cmd["width"].as_f64().unwrap();
                        let _: () = msg_send![native, setContentSize: NSSize::new(width,600.0)];
                        let _: () = msg_send![class!(CATransaction), flush];
                        std::fs::write("/tmp/velorra-resize-frozen", "ready").unwrap();
                        std::thread::sleep(std::time::Duration::from_secs(2));
                    }
                    Ok(json!({"resized":true}))
                }),
            );
        });
    }
}
#[cfg(all(target_os = "macos", feature = "debug-bridge", feature = "image-cache"))]
fn main() {
    probe::run();
}
#[cfg(not(all(target_os = "macos", feature = "debug-bridge", feature = "image-cache")))]
fn main() {
    eprintln!("Requires macOS, debug-bridge and image-cache");
}

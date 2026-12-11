# Velorra

A reusable Rust + [GPUI](https://www.gpui.rs/) desktop UI toolkit with native text
editing, themed controls, overlays, virtual lists, image caching, and desktop
window helpers.

Velorra is an independent project. Its origins and third-party components are
documented in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Modules

- **`theme`**: `Palette`, `ThemeMode` (`System`, `Dark`, `Oled`, `Light`), `Size`, live OS appearance resolution (`Palette::for_window`, `observe_system_theme`), derived semantic color helpers (`accent_soft`, `danger_soft`, `toast_error_bg`, `backdrop`, `track_bg`, `selection_bg`), `ActiveTheme`, and global palette helpers (`set_palette`, `active_palette`).
- **`components`**: Builder-style `RenderOnce` controls (`Button`, `Icon`, `Badge`, `Switch`, `Checkbox`, `RadioGroup`, `Kbd`, `Spinner`, `ProgressBar`, `Skeleton`, `EmptyState`) plus backwards-compatible functional helpers (`icon_svg`, `primary_button`, `secondary_button`, `danger_button`, `toggle_switch`, `horizontal_scroller`, `toast_banner`, `error_toast_banner`).
- **`text_input`**: `TextInput` GPUI entity with native IME (`EntityInputHandler`), shaped-line rendering, click/drag/double-click/triple-click selection, word navigation, undo/redo stack, horizontal auto-scroll, a focus-aware blinking caret (including empty fields), clipboard support, clearable button, password masking + visibility toggle, disabled/invalid states, and automatic active-palette styling.
- **`text_area`**: `TextArea` multiline input with native IME, UTF-16 range conversion, mouse/keyboard selection, clipboard, undo/redo, caret-following scrollbars, optional line numbers/monospace, and opt-in indentation. Its `set_value` is silent; user edits call `on_change`.
- **`select`**: Stateful `SelectState<T>` + `Select` dropdown/combobox with keyboard navigation (`Up`/`Down`/`Enter`/`Escape`), optional inline search filter, scroll overflow, and click-outside dismissal.
- **`slider`**: Interactive `Slider` with smooth drag tracking, optional step snapping (`snap_slider_value`), circular thumb, and label/value readout.
- **`tabs`**: `Tabs` + `TabItem` supporting `Pill`, `Underline`, and `Segmented` variants with icons and badges.
- **`tooltip` & `menu`**: Native hover `Tooltip` (with optional shortcut badge), anchored `Popover`, and floating `ContextMenu` (`MenuItem`, `MenuEntry`).
- **`root`**: Window-level `Root` overlay & chrome host managing stacked auto-dismissing `Toast` notifications, modal `DialogSpec` / `ConfirmDialog` stacks, slide-over `Sheet` drawers, `Escape` dismissal, optional `window_drag_area()`, and `ThemeMode::System` tracking.
- **`sidebar` & `virtual_list`**: Edge-to-edge `Sidebar` / `SidebarSection` / `SidebarItem` layout and `virtual_list` wrapper over GPUI's `uniform_list`, plus responsive `virtual_grid` / `VirtualGridState` for fixed-size cards. Grids only create visible rows and keep the first visible card in view when resized.
- **`scrollbar`**: Hover-expanding draggable `vertical_scrollbar` and `horizontal_scrollbar` + `ScrollbarState` for any `gpui::ScrollHandle`, plus `scroll_area` for constrained viewports containing wrapped results.
- **`overlays`**: `modal_backdrop`, `modal_backdrop_styled`, `modal_shell`, `section_heading`, `section_card`, `setting_row`, `select_menu`, and `dropdown_anchor` (six-pixel trigger gap).
- **`assets`** *(feature `icons`, default)*: Typed `IconName` enum + embedded 24×24 SVG icon set (`KitAssets`), including Lucide and Feather-derived artwork under their [original licenses](licenses/LUCIDE-LICENSE), plus `CompositeAssets` and `StaticAssets` so apps can layer custom SVGs on top.
- **`images`** *(feature `image-cache`, optional)*: `ImageCache` (memory + SHA-256 disk-cached async remote loader returning GPU-ready BGRA `Arc<RenderImage>`s, plus refreshable keyed/avatar slots) and `decode_to_bgra_render_image`.
- **`window`** *(feature `macos-window`, default)*: Standard edge-to-edge window defaults (`window_options`, `window_drag_area`, `WINDOW_TOP_INSET`) and cross-platform window helpers (`set_window_controls_visible`, `configure_floating_window`, `hide_window`, `show_window`) with native macOS AppKit support.
- **`debug`** *(feature `debug-bridge`, **opt-in / disabled by default**)*: Compile-time opt-in agent debugging, keyboard/mouse automation, and background-window visual verification bridge (`is_background_launch`, `window_size_from_env`, `attach_debug_bridge`, `DebugHooks`), paired with `tools/capture.swift` (macOS ScreenCaptureKit background-window capture) and `tools/velorra-debug.py`. Disabled by default so signed production release builds never contain debug or automation hooks.

## Usage

```toml
[dependencies]
velorra = { path = "../velorra", features = ["image-cache"] }
gpui = { package = "gpui-pre", version = "=0.3.16" }
gpui_platform = { package = "gpui-pre-platform", version = "=0.3.16", features = ["runtime_shaders", "font-kit", "x11", "wayland"] }
```

The example assumes adjacent local checkouts. For a Git dependency, use
`https://github.com/Dwayne1337/velorra` and pin a reviewed commit with `rev`.
Keep the explicit `gpui` and `gpui_platform` aliases: the pinned GPUI procedural
macros generate paths through those names. Velorra continues to re-export the
framework types, and applications start with `gpui_platform::application()`.

## License

Velorra 0.3.0 project code is licensed under the
**GNU General Public License, version 3 only** (`GPL-3.0-only`). See [LICENSE](LICENSE)
for the complete terms and [COPYRIGHT](COPYRIGHT) for the project notice.

Bundled third-party material retains its original licenses and notices, including
Lucide/Feather icons and GPUI. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)
and the complete texts in [`licenses/`](licenses/). Earlier releases retain any
license grants already made; this release does not revoke them.

## Component Gallery & Tests

Run the full unit + headless GPUI UI integration test suite:

```bash
cargo test --all-features --locked
```

The checked-in lockfile makes the gallery and CI checks reproducible. Run
`cargo clippy --all-targets --all-features --locked -- -D warnings` for the
toolkit lint gate. [Runtime maintenance notes](docs/runtime-maintenance-2026-12-10.md)
describe the lifecycle regressions, dependency upgrades, and resource limits.

Run the interactive component gallery across Dark, OLED, Light, and System themes:

```bash
cargo run --example gallery
# Or with the opt-in agent debug/screenshot bridge enabled:
cargo run --example gallery --features debug-bridge
```

## Standard app windows

Use `window_options` as the default for main application windows. It enables the
transparent titlebar and content extending to the top edge, with consistent
traffic light positioning. Apps only need to provide their title, bounds and
other app-specific options:

```rust
use gpui::{WindowOptions, prelude::*};
use velorra::{window_options, window_drag_area, WINDOW_TOP_INSET};

let options = WindowOptions {
    // Set app-specific bounds, minimum size, focus, etc. here.
    ..window_options("My App")
};
```

Wrap your root view in `Root::new(view, window, cx)` (or add `.child(window_drag_area())`
manually after content) for top-edge dragging, double-click zoom, and unified
toast/dialog/sheet overlays.

The traffic-light origin defaults to 14 px from the left and 22 px from the top.
Apps with a shorter title row can override it without changing other apps:

```rust
let controls = velorra::WindowControlsPosition { top: 16.0, ..Default::default() };
let options = velorra::window_options_with_controls_position("My App", controls);
// In the window's root constructor:
let root = Root::new(view, window, cx).with_window_controls_position(controls);
```

The position is measured from the content view's top-left corner. Root reapplies
it after native layout changes, including resizing and fullscreen restoration.

## Agent Debugging & Visual Verification

The debug/automation bridge is **strictly opt-in at compile time** via the `debug-bridge` Cargo feature (disabled by default in `velorra`). Production release builds MUST NOT enable `debug-bridge`, ensuring that neither the bridge nor app-specific debug hooks are compiled into finished signed apps.

Forward the feature in your consumer app's `Cargo.toml`:

```toml
[features]
debug-bridge = ["velorra/debug-bridge"]
```

Gate background launch and hook registration behind `#[cfg(feature = "debug-bridge")]` in `main.rs`:

```rust
#[cfg(feature = "debug-bridge")]
let background = velorra::is_background_launch();
#[cfg(not(feature = "debug-bridge"))]
let background = false;

if !background {
    cx.activate(true);
}

#[cfg(feature = "debug-bridge")]
velorra::attach_debug_bridge(
    cx,
    velorra::DebugHooks::<MyApp>::new()
        .on_state(|app, _window, _cx| serde_json::json!({ "route": format!("{:?}", app.route) }))
        .on_command(|action, cmd, app, window, cx| match action {
            "home" => { app.go_home(cx); Ok(serde_json::json!({ "route": "home" })) }
            _ => Err(format!("Unknown action: {action}")),
        }),
);
```

Built-in bridge actions include `ping`, `quit`, `state`, `flush`, `resize`, `fullscreen`, `activate`, `hide`, `show`, `click`, `move`, `drag`, `scroll` (pixel `delta_x`/`delta_y` at `x`/`y`), `key` (GPUI keystroke string, e.g. `"cmd-b"` or `"tab"`), and `type` (Unicode text input). Optional environment overrides (compiled only when `debug-bridge` is enabled):
- `VELORRA_DEBUG_DIR`: enables the file bridge (`command.json`, `response.json`, `state.json`)
- `VELORRA_BACKGROUND=1` (or `--background`): suppresses window focus activation
- `VELORRA_WINDOW_SIZE=WxH`: optional initial logical window size (via `window_size_from_env()`)

Build and drive a test binary with `tools/velorra-debug.py`:

```bash
cargo build --features debug-bridge
python3 tools/velorra-debug.py launch --bin ./target/debug/my-app --dir /tmp/my-app-dbg
python3 tools/velorra-debug.py cmd --dir /tmp/my-app-dbg '{"action":"state"}'
python3 tools/velorra-debug.py screenshot --dir /tmp/my-app-dbg --out /tmp/my-app-dbg/screen.png
python3 tools/velorra-debug.py quit --dir /tmp/my-app-dbg
```

Audit finished production release binaries to enforce that no debug-bridge markers were compiled in:

```bash
python3 tools/velorra-debug.py verify-release --bin ./target/release/MyApp.app/Contents/MacOS/MyApp
```

## GPUI 0.3 migration

This toolkit uses `gpui-pre` 0.3.16, a published snapshot of Zed commit `344bcda06a42124147911e689684d48a8853ef6b`. Applications must alias `gpui-pre` as `gpui` and use the matching
`gpui-pre-platform` 0.3.16 package as `gpui_platform` and start with `gpui_platform::application()`.
Runtime shader and native backend features now belong to `gpui_platform`.
Window creation returns a task and must be awaited; the gallery demonstrates
startup, and toolkit tests cover the updated focus, text, menu and scroll APIs.

## Large image grids

Keep `VirtualGridState` in the view and give `virtual_grid` the complete item count
before exposing the list. This fixes the scroll extent from the first populated
frame; scrolling only creates visible rows. Fetching more poster images must not
append items or change the grid's height.

For remote artwork, use `ImageCache::image_source` with `gpui::img`:

```rust,ignore
let source = images.image_source(poster_url, 512, tokio_handle.clone());
let poster = gpui::img(source).w(px(156.0)).h(px(234.0));
```

This reusable image source schedules its own loading and redraws. It uses
[Moka](https://docs.rs/moka/) with LRU eviction and a 256 MiB decoded-memory budget,
shares original disk bytes across thumbnail sizes, limits pending requests to 32
and concurrent downloads to 12 / decodes to six, and releases evicted GPU atlas images in all
application windows. Choose a decode size appropriate for the display (including
Retina scale) instead of loading every small card at full poster resolution.

`with_memory_budget` configures the decoded-memory budget. Existing
`with_capacity` callers retain entry-count capacity. Applications using the
lower-level `get_or_claim` / `fetch_and_store` APIs should call
`release_evicted(cx)` after completions or from their UI tick.

Construct a loader future immediately after claiming a request. The future owns
the claim and releases it even when dropped before its first poll. Avatar work
shares the same request, download, and decode limits. Cancelling an async waiter
does not release a running blocking decoder's permit until that decoder finishes.

HTTP bodies and cached input files are limited to 32 MiB per image. Decoding
rejects source dimensions above 16,384 pixels per axis and source/RGBA buffers
above 128 MiB, and supplies a 128 MiB allocation budget to the decoder. Codec
working-memory limits are best effort; these are not a total-process RSS ceiling.
Oversized artwork is treated as unavailable. Persistent disk-cache retention is
separate from these memory/input limits.

For nonvirtualized grids and cast carousels, use `visible_image` inside an explicitly
sized parent. It checks the current viewport after layout, so offscreen images do
not consume download slots:

```rust,ignore
let poster = gpui::div().w(px(156.0)).h(px(234.0))
    .child(images.visible_image(poster_url, 512, tokio_handle.clone(), 10.0));
```

The final argument is the image corner radius in logical pixels (52 for a 104px
circular cast portrait). Downloads are bounded to 12 concurrent requests and
decodes to six; disk hits bypass the download queue. Use `scroll_area` in a bounded
flex column to keep the header fixed while wrapped results scroll at their full
intrinsic height. Reset its `ScrollHandle` when replacing the query results.

`popover_above` attaches a menu to measured trigger bounds with a six-pixel gap,
keeps its right edge aligned, and flips below the trigger when space is limited.

## Multiline editing

```rust
let notes = cx.new(|cx| {
    TextArea::new("Write a note…", cx)
        .with_value("First line\nSecond line")
        .on_change(|value, _, _| println!("{} bytes", value.len()))
});
// A bounded parent gives the editor a scrollable viewport.
div().h(px(240.)).child(notes)
```

For configuration/code input, opt into `.monospace(true).line_numbers(true)`
and `.tab_size(2).auto_indent(true)`. Tab otherwise remains available for focus
traversal. `select_range` accepts UTF-8 byte offsets, clamped to character
boundaries. GPUI's native input handler converts IME ranges from UTF-16.

Both `TextInput` and `TextArea` install local Undo/Redo/Backspace/Delete bindings
in their own key contexts (`VelorraTextInput` / `VelorraTextArea`). A focused
field therefore keeps text editing ahead of ancestor application shortcuts,
such as deleting a selected graph node. Bindings are installed once per app.

## Shared desktop surfaces

For a reserved title strip, use `window_titlebar(window, palette, on_close)` above the
application's content in a column. It paints the sidebar portion separately from
the content background, keeps the full strip draggable, and puts window controls
on the left inside the sidebar width. It reserves macOS traffic-light space and
provides native minimize/maximize/close hit regions on Windows, plus window
dragging and double-click zoom. The close callback lets each application choose
whether to close one window or quit for custom controls. Native OS close requests
continue through `Window::on_window_should_close`. Use `window_options("App title")` when opening
the main window so its native titlebar configuration matches the strip. On Linux,
this requests client decorations and falls back to the system frame when the window
manager cannot provide them. Add `window_resize_handles(window)` last in the relative
root to retain edge/corner resizing with Linux client decorations.

```rust,ignore
div().size_full().flex().flex_col()
    .child(velorra::window_titlebar(window, palette, |_, cx| cx.quit()))
    .child(content)
    .child(velorra::window_resize_handles(window));
```

`window_drag_region(id)` also works on custom title bars.
`window_drag_region_with_double_click(id, handler)` supports draggable utility
surfaces with a consumer-specific double-click action. Use
`floating_window_options()` and `configure_floating_window(window)` for a
borderless floating window; bounds, minimum size and display stay with the app.
Linux uses an independent managed window so it remains visible when the main window
is minimized. X11 requests above/skip-taskbar states; Wayland stacking follows
compositor policy. The window manager handles movement and resizing.

`PressIconButton` consumes its mouse press before a parent surface starts dragging.
Use `.occlude()` when placing it over a native window drag region. For in-app
panels, leave occlusion off so the parent's hover state remains visible. Standard
buttons should continue to use `Button` and its release-based click behavior.

`HoverOverlay` supplies a fading outline without darkening artwork around arbitrary card
content. The caller chooses when it is visible and supplies the content; border
color, radius and animation duration are configurable.

`FloatingPanelBounds` handles movement, corner resizing, viewport constraints and
aspect preservation. `FloatingPanelLayout` supplies the aspect ratio, minimum
width, edge margin and reserved top inset, so the geometry works for square,
portrait or landscape panels.

Windows GUI executables must set this attribute in their own `main.rs` to avoid
opening a console. Rust applies the subsystem to the executable, so a library
cannot set it on behalf of its consumer:

```rust
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
```


Image caches can install `set_fallback_resolver` for provider-specific recovery after
an original URL fails. The toolkit caches successfully decoded fallback bytes under
the original URL so thumbnail sizes share them. Corrupt disk entries are replaced,
and failed requests have a bounded 30-second cooldown with a delayed redraw rather
than becoming permanent misses. Provider identity and authentication stay with the
consumer.

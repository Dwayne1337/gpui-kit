//! Velorra: a reusable Rust + GPUI desktop UI toolkit.
//!
//! Copyright (C) 2026 Dwayne1337. Project code is licensed under GPL-3.0-only;
//! third-party material retains the terms listed in THIRD_PARTY_NOTICES.md.

// Preserve the framework facade as part of Velorra's public API. The pinned
// gpui-pre macros use their ordinary gpui/gpui_platform paths for this package,
// so applications using those macros must keep the explicit dependency aliases
// shown in the README.
pub use gpui::*;
pub use gpui_platform::application;

#[cfg(feature = "icons")]
pub mod assets;
pub mod components;
#[cfg(feature = "debug-bridge")]
pub mod debug;
pub mod floating_panel;
#[cfg(feature = "image-cache")]
pub mod images;
pub mod menu;
pub mod overlays;
pub mod root;
pub mod scrollbar;
pub mod select;
pub mod sidebar;
pub mod slider;
pub mod surface;
pub mod tabs;
pub mod text_area;
mod text_editing;
pub mod text_input;
pub mod theme;
pub mod tooltip;
pub mod virtual_list;
pub mod window;

#[cfg(feature = "icons")]
pub use assets::{CompositeAssets, IconName, KitAssets, StaticAssets};
pub use components::{
    Badge, BadgeVariant, Button, ButtonVariant, Checkbox, EmptyState, Icon, IconSource, Kbd,
    ProgressBar, RadioGroup, RadioOption, Skeleton, Spinner, Switch, badge_pill, danger_button,
    danger_icon_button, error_toast_banner, horizontal_scroller, icon_only_button, icon_svg,
    primary_button, primary_icon_button, scroll_horizontal_by, secondary_button,
    secondary_icon_button, toast_banner, toggle_switch,
};
#[cfg(feature = "debug-bridge")]
pub use debug::{
    BACKGROUND_ENV, DEBUG_DIR_ENV, DebugHooks, WINDOW_SIZE_ENV, attach_debug_bridge,
    debug_dir_from_env, is_background_launch, window_size_from_env,
};
pub use floating_panel::{FloatingPanelBounds, FloatingPanelLayout, ResizeCorner};
#[cfg(feature = "image-cache")]
pub use images::{ImageCache, decode_to_bgra_render_image, decode_to_bgra_render_image_max_dim};
pub use menu::{ContextMenu, MenuEntry, MenuItem, Popover};
pub use overlays::{
    dropdown_anchor, modal_backdrop, modal_backdrop_styled, modal_shell, popover_above,
    section_card, section_heading, select_menu, setting_row,
};
pub use root::{ConfirmDialog, DialogSpec, Root, Sheet, SheetSide, Toast, ToastKind};
pub use scrollbar::{ScrollbarState, horizontal_scrollbar, scroll_area, vertical_scrollbar};
pub use select::{Select, SelectOption, SelectState};
pub use sidebar::{Sidebar, SidebarItem, SidebarSection};
pub use slider::{Slider, snap_slider_value};
pub use surface::{HoverOverlay, PressIconButton};
pub use tabs::{TabItem, TabVariant, Tabs};
pub use text_area::TextArea;
pub use text_input::TextInput;
pub use theme::{
    ActiveTheme, DEFAULT_ACCENT_HEX, Palette, SIDEBAR_WIDTH, Size, ThemeMode, active_palette,
    observe_system_theme, parse_hex_color, set_palette,
};
pub use tooltip::Tooltip;
pub use virtual_list::{VirtualGridState, virtual_grid, virtual_list};
pub use window::{
    WINDOW_TOP_INSET, WindowControlsPosition, configure_floating_window, floating_window_options,
    hide_window, set_window_controls_visible, show_window, stabilize_window_resize,
    window_drag_area, window_drag_region, window_drag_region_with_double_click, window_options,
    window_options_with_controls_position, window_resize_handles, window_titlebar,
};

pub mod prelude {
    #[cfg(feature = "icons")]
    pub use crate::assets::{CompositeAssets, IconName, KitAssets, StaticAssets};
    pub use crate::components::*;
    #[cfg(feature = "debug-bridge")]
    pub use crate::debug::{
        BACKGROUND_ENV, DEBUG_DIR_ENV, DebugHooks, WINDOW_SIZE_ENV, attach_debug_bridge,
        debug_dir_from_env, is_background_launch, window_size_from_env,
    };
    pub use crate::floating_panel::{FloatingPanelBounds, FloatingPanelLayout, ResizeCorner};
    #[cfg(feature = "image-cache")]
    pub use crate::images::{
        ImageCache, decode_to_bgra_render_image, decode_to_bgra_render_image_max_dim,
    };
    pub use crate::menu::{ContextMenu, MenuEntry, MenuItem, Popover};
    pub use crate::overlays::*;
    pub use crate::root::{ConfirmDialog, DialogSpec, Root, Sheet, SheetSide, Toast, ToastKind};
    pub use crate::scrollbar::{
        ScrollbarState, horizontal_scrollbar, scroll_area, vertical_scrollbar,
    };
    pub use crate::select::{Select, SelectOption, SelectState};
    pub use crate::sidebar::{Sidebar, SidebarItem, SidebarSection};
    pub use crate::slider::{Slider, snap_slider_value};
    pub use crate::surface::{HoverOverlay, PressIconButton};
    pub use crate::tabs::{TabItem, TabVariant, Tabs};
    pub use crate::text_area::TextArea;
    pub use crate::text_input::TextInput;
    pub use crate::theme::{
        ActiveTheme, DEFAULT_ACCENT_HEX, Palette, SIDEBAR_WIDTH, Size, ThemeMode, active_palette,
        observe_system_theme, parse_hex_color, set_palette,
    };
    pub use crate::tooltip::Tooltip;
    pub use crate::virtual_list::{VirtualGridState, virtual_grid, virtual_list};
    pub use crate::window::{
        WINDOW_TOP_INSET, WindowControlsPosition, configure_floating_window,
        floating_window_options, hide_window, set_window_controls_visible, show_window,
        stabilize_window_resize, window_drag_area, window_drag_region,
        window_drag_region_with_double_click, window_options,
        window_options_with_controls_position, window_resize_handles, window_titlebar,
    };
}

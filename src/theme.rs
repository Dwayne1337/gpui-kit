use gpui::{App, Global, Rgba, Subscription, Window, WindowAppearance, rgb, rgba};

pub const SIDEBAR_WIDTH: f32 = 264.0;
pub const DEFAULT_ACCENT_HEX: &str = "#E5A00D";

/// Built-in surface appearance modes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    Oled,
    Light,
}

/// Shared sizing scale for controls (buttons, inputs, badges, switches, spinners).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Size {
    Xs,
    Sm,
    #[default]
    Md,
    Lg,
}

impl Size {
    pub const fn control_height(self) -> f32 {
        match self {
            Self::Xs => 24.0,
            Self::Sm => 28.0,
            Self::Md => 34.0,
            Self::Lg => 40.0,
        }
    }

    pub const fn text_size(self) -> f32 {
        match self {
            Self::Xs => 11.0,
            Self::Sm => 12.0,
            Self::Md => 13.0,
            Self::Lg => 14.5,
        }
    }

    pub const fn icon_size(self) -> f32 {
        match self {
            Self::Xs => 12.0,
            Self::Sm => 13.5,
            Self::Md => 15.0,
            Self::Lg => 17.0,
        }
    }

    pub const fn px_horizontal(self) -> f32 {
        match self {
            Self::Xs => 8.0,
            Self::Sm => 10.0,
            Self::Md => 13.0,
            Self::Lg => 16.0,
        }
    }

    pub const fn radius(self) -> f32 {
        match self {
            Self::Xs => 6.0,
            Self::Sm => 7.0,
            Self::Md => 9.0,
            Self::Lg => 10.0,
        }
    }
}

/// Shared native palette; Dark uses neutral dark surfaces and crisp contrast text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub bg: Rgba,
    pub sidebar: Rgba,
    pub surface: Rgba,
    pub surface_hover: Rgba,
    pub elevated: Rgba,
    pub border: Rgba,
    pub border_strong: Rgba,
    pub text: Rgba,
    pub text_muted: Rgba,
    pub text_subtle: Rgba,
    pub accent: Rgba,
    pub accent_text: Rgba,
    pub danger: Rgba,
    pub success: Rgba,
    pub warning: Rgba,
    pub info: Rgba,
}

impl Global for Palette {}

impl Default for Palette {
    fn default() -> Self {
        Self::dark()
    }
}

impl Palette {
    pub fn new(mode: ThemeMode, accent: Rgba) -> Self {
        match mode {
            ThemeMode::Light => Self {
                bg: rgb(0xF5F6F9),
                sidebar: rgb(0xEBEEF4),
                surface: rgb(0xFFFFFF),
                surface_hover: rgb(0xF0F2F7),
                elevated: rgb(0xFFFFFF),
                border: rgba(0x00000018),
                border_strong: rgba(0x0000002B),
                text: rgb(0x111318),
                text_muted: rgb(0x525866),
                text_subtle: rgb(0x7A8294),
                accent,
                accent_text: rgb(0x111318),
                danger: rgb(0xDC2626),
                success: rgb(0x16A34A),
                warning: rgb(0xD97706),
                info: rgb(0x2563EB),
            },
            ThemeMode::Oled => Self {
                bg: rgb(0x000000),
                sidebar: rgb(0x07080B),
                surface: rgb(0x0E1015),
                surface_hover: rgb(0x161922),
                elevated: rgb(0x141720),
                border: rgba(0xFFFFFF14),
                border_strong: rgba(0xFFFFFF26),
                text: rgb(0xF5F7FA),
                text_muted: rgb(0x9BA3B4),
                text_subtle: rgb(0x697184),
                accent,
                accent_text: rgb(0x0D0F14),
                danger: rgb(0xEF4444),
                success: rgb(0x22C55E),
                warning: rgb(0xF59E0B),
                info: rgb(0x3B82F6),
            },
            ThemeMode::Dark | ThemeMode::System => Self {
                bg: rgb(0x000000),
                sidebar: rgb(0x0A0A0A),
                surface: rgb(0x111111),
                surface_hover: rgb(0x141414),
                elevated: rgb(0x111111),
                border: rgb(0x191919),
                border_strong: rgb(0x1E1E1E),
                text: rgb(0xF5F5F5),
                text_muted: rgb(0xA3A3A3),
                text_subtle: rgb(0x818181),
                accent,
                accent_text: rgb(0x0A0A0A),
                danger: rgb(0xFB414A),
                success: rgb(0x00BC7D),
                warning: rgb(0xFE9A00),
                info: rgb(0x51A2FF),
            },
        }
    }

    /// Resolve a `ThemeMode` against an explicit OS `WindowAppearance` so `ThemeMode::System`
    /// follows light/dark mode instead of always falling back to Dark.
    pub fn resolve(mode: ThemeMode, accent: Rgba, appearance: WindowAppearance) -> Self {
        let resolved = match mode {
            ThemeMode::System => match appearance {
                WindowAppearance::Light | WindowAppearance::VibrantLight => ThemeMode::Light,
                WindowAppearance::Dark | WindowAppearance::VibrantDark => ThemeMode::Dark,
            },
            other => other,
        };
        Self::new(resolved, accent)
    }

    /// Resolve a `ThemeMode` and hex accent color using a live `Window`'s current appearance.
    pub fn for_window(mode: ThemeMode, accent_hex: &str, window: &Window) -> Self {
        let accent = parse_hex_color(accent_hex).unwrap_or_else(|| rgb(0xE5A00D));
        Self::resolve(mode, accent, window.appearance())
    }

    pub fn from_hex(mode: ThemeMode, accent_hex: &str) -> Self {
        let accent = parse_hex_color(accent_hex).unwrap_or_else(|| rgb(0xE5A00D));
        Self::new(mode, accent)
    }

    pub fn dark() -> Self {
        Self::from_hex(ThemeMode::Dark, DEFAULT_ACCENT_HEX)
    }

    pub fn oled() -> Self {
        Self::from_hex(ThemeMode::Oled, DEFAULT_ACCENT_HEX)
    }

    pub fn light() -> Self {
        Self::from_hex(ThemeMode::Light, DEFAULT_ACCENT_HEX)
    }

    pub fn with_accent(mut self, accent: Rgba) -> Self {
        self.accent = accent;
        self
    }

    /// Returns `true` when the palette uses a light background surface.
    pub fn is_light(&self) -> bool {
        (0.2126 * self.bg.r + 0.7152 * self.bg.g + 0.0722 * self.bg.b) > 0.5
    }

    /// Return `color` with its alpha channel replaced by `alpha` (`0.0..=1.0`).
    pub fn with_alpha(color: Rgba, alpha: f32) -> Rgba {
        Rgba {
            r: color.r,
            g: color.g,
            b: color.b,
            a: alpha.clamp(0.0, 1.0),
        }
    }

    pub fn accent_soft(&self) -> Rgba {
        Self::with_alpha(self.accent, 0x29 as f32 / 255.0)
    }

    pub fn danger_soft(&self) -> Rgba {
        Self::with_alpha(self.danger, if self.is_light() { 0.12 } else { 0.14 })
    }

    pub fn danger_hover(&self) -> Rgba {
        Self::with_alpha(self.danger, if self.is_light() { 0.20 } else { 0.24 })
    }

    pub fn success_soft(&self) -> Rgba {
        Self::with_alpha(self.success, if self.is_light() { 0.12 } else { 0.15 })
    }

    pub fn warning_soft(&self) -> Rgba {
        Self::with_alpha(self.warning, if self.is_light() { 0.14 } else { 0.16 })
    }

    pub fn info_soft(&self) -> Rgba {
        Self::with_alpha(self.info, if self.is_light() { 0.12 } else { 0.15 })
    }

    /// Theme-aware background for error toast banners (light blush in Light mode, dark crimson in Dark/OLED).
    pub fn toast_error_bg(&self) -> Rgba {
        if self.is_light() {
            rgb(0xFEF2F2)
        } else {
            rgba(0x2A1215EE)
        }
    }

    /// Theme-aware translucent backdrop behind modals and slide-over sheets.
    pub fn backdrop(&self) -> Rgba {
        if self.is_light() {
            rgba(0x0F172A66)
        } else {
            rgba(0x00000099)
        }
    }

    /// Subtle neutral track fill for sliders and progress bars.
    pub fn track_bg(&self) -> Rgba {
        if self.is_light() {
            rgba(0x00000018)
        } else {
            rgba(0xFFFFFF24)
        }
    }

    /// Translucent selection fill for text inputs and highlighted ranges.
    pub fn selection_bg(&self) -> Rgba {
        Self::with_alpha(self.accent, if self.is_light() { 0.28 } else { 0.34 })
    }
}

/// Convenience extension trait for reading the active `Palette` from any GPUI context.
pub trait ActiveTheme {
    fn palette(&self) -> Palette;
}

impl ActiveTheme for App {
    fn palette(&self) -> Palette {
        active_palette(self)
    }
}

/// Store the active `Palette` in GPUI's global state so standalone widgets (e.g. `TextInput`,
/// `Button`, `Root`) automatically follow theme changes.
pub fn set_palette(cx: &mut App, palette: Palette) {
    cx.set_global(palette);
}

/// Read the active `Palette` from GPUI globals, falling back to `Palette::dark()`.
pub fn active_palette(cx: &App) -> Palette {
    cx.try_global::<Palette>()
        .copied()
        .unwrap_or_else(Palette::dark)
}

/// Observe OS appearance changes on `window` and automatically invoke `on_change` whenever the
/// system toggles between Light and Dark mode.
pub fn observe_system_theme(
    window: &mut Window,
    mut on_change: impl FnMut(&mut Window, &mut App) + 'static,
) -> Subscription {
    window.observe_window_appearance(move |window, cx| {
        on_change(window, cx);
    })
}

/// Parse a 6-digit hex color string (with or without leading `#`) into a GPUI `Rgba`.
pub fn parse_hex_color(hex: &str) -> Option<Rgba> {
    let cleaned = hex.trim().trim_start_matches('#');
    if cleaned.len() != 6 {
        return None;
    }
    let val = u32::from_str_radix(cleaned, 16).ok()?;
    Some(rgb(val))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_with_and_without_hash() {
        assert_eq!(parse_hex_color("#E5A00D"), Some(rgb(0xE5A00D)));
        assert_eq!(parse_hex_color("  6366f1 "), Some(rgb(0x6366F1)));
        assert_eq!(parse_hex_color("#FFF"), None);
        assert_eq!(parse_hex_color("nothex"), None);
    }

    #[test]
    fn palette_modes_and_accent_soft() {
        let light = Palette::from_hex(ThemeMode::Light, "#10B981");
        assert_eq!(light.accent, rgb(0x10B981));
        assert_eq!(light.bg, rgb(0xF5F6F9));
        assert!(light.is_light());
        let soft = light.accent_soft();
        assert!((soft.a - (0x29 as f32 / 255.0)).abs() < 0.01);

        let fallback = Palette::from_hex(ThemeMode::Oled, "invalid");
        assert_eq!(fallback.accent, rgb(0xE5A00D));
        assert_eq!(fallback.sidebar, rgb(0x07080B));
        assert!(!fallback.is_light());
    }

    #[test]
    fn resolves_system_theme_against_window_appearance() {
        let accent = rgb(0x6366F1);
        let light = Palette::resolve(ThemeMode::System, accent, WindowAppearance::Light);
        assert!(light.is_light());
        assert_eq!(light.bg, rgb(0xF5F6F9));
        assert_eq!(light.toast_error_bg(), rgb(0xFEF2F2));

        let dark = Palette::resolve(ThemeMode::System, accent, WindowAppearance::VibrantDark);
        assert!(!dark.is_light());
        assert_eq!(dark.bg, rgb(0x000000));
        assert_eq!(dark.toast_error_bg(), rgba(0x2A1215EE));

        // Explicit OLED overrides light system appearance
        let oled = Palette::resolve(ThemeMode::Oled, accent, WindowAppearance::Light);
        assert!(!oled.is_light());
        assert_eq!(oled.sidebar, rgb(0x07080B));
    }

    #[test]
    fn size_metrics_are_monotonic() {
        assert!(Size::Xs.control_height() < Size::Sm.control_height());
        assert!(Size::Sm.control_height() < Size::Md.control_height());
        assert!(Size::Md.control_height() < Size::Lg.control_height());
    }
}

//! Icon loading and typed catalog for Velorra.
//!
//! The Rust wrapper is part of Velorra and is licensed under GPL-3.0-only.
//! Embedded SVG artwork includes Lucide icons (ISC) and Feather-derived icons
//! (MIT), with local presentation changes. The artwork retains those licenses;
//! see THIRD_PARTY_NOTICES.md and licenses/LUCIDE-LICENSE for the full notices.

use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

/// Typed catalog of every SVG icon bundled in [`KitAssets`].
///
/// Using `IconName` avoids silent typos from raw `"icons/..."` string literals while still
/// converting seamlessly into paths for `svg().path(...)` or [`crate::Icon`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconName {
    Home,
    Sparkles,
    Compass,
    Bookmark,
    ChevronRight,
    ChevronLeft,
    ChevronUp,
    ChevronDown,
    Search,
    Film,
    Tv,
    Music,
    Folder,
    ListMusic,
    Radio,
    Download,
    Users,
    User,
    UserPlus,
    ZoomIn,
    PictureInPicture,
    InAppMiniPlayer,
    ResizeDiagonal,
    Shield,
    Settings,
    Sliders,
    Plus,
    Minus,
    Play,
    Pause,
    RotateCcw,
    RotateCw,
    SkipBack,
    SkipForward,
    FastForward,
    Volume2,
    VolumeX,
    Maximize,
    Subtitles,
    AudioLines,
    Info,
    X,
    RefreshCw,
    Check,
    CheckCircle,
    Heart,
    Shuffle,
    Trash,
    Gauge,
    Lock,
    Copy,
    StopCircle,
    Server,
    Keyboard,
    Database,
    Plug,
    AlertTriangle,
    AlertCircle,
    Layers,
    Eye,
    EyeOff,
    MoreHorizontal,
    PanelLeft,
    ExternalLink,
    Filter,
    Loader,
}

impl IconName {
    /// Asset path loaded by [`KitAssets`].
    pub const fn path(self) -> &'static str {
        match self {
            Self::Home => "icons/home.svg",
            Self::Sparkles => "icons/sparkles.svg",
            Self::Compass => "icons/compass.svg",
            Self::Bookmark => "icons/bookmark.svg",
            Self::ChevronRight => "icons/chevron-right.svg",
            Self::ChevronLeft => "icons/chevron-left.svg",
            Self::ChevronUp => "icons/chevron-up.svg",
            Self::ChevronDown => "icons/chevron-down.svg",
            Self::Search => "icons/search.svg",
            Self::Film => "icons/film.svg",
            Self::Tv => "icons/tv.svg",
            Self::Music => "icons/music.svg",
            Self::Folder => "icons/folder.svg",
            Self::ListMusic => "icons/list-music.svg",
            Self::Radio => "icons/radio.svg",
            Self::Download => "icons/download.svg",
            Self::Users => "icons/users.svg",
            Self::User => "icons/user.svg",
            Self::UserPlus => "icons/user-plus.svg",
            Self::ZoomIn => "icons/zoom-in.svg",
            Self::PictureInPicture => "icons/picture-in-picture.svg",
            Self::InAppMiniPlayer => "icons/in-app-mini-player.svg",
            Self::ResizeDiagonal => "icons/resize-diagonal.svg",
            Self::Shield => "icons/shield.svg",
            Self::Settings => "icons/settings.svg",
            Self::Sliders => "icons/sliders.svg",
            Self::Plus => "icons/plus.svg",
            Self::Minus => "icons/minus.svg",
            Self::Play => "icons/play.svg",
            Self::Pause => "icons/pause.svg",
            Self::RotateCcw => "icons/rotate-ccw.svg",
            Self::RotateCw => "icons/rotate-cw.svg",
            Self::SkipBack => "icons/skip-back.svg",
            Self::SkipForward => "icons/skip-forward.svg",
            Self::FastForward => "icons/fast-forward.svg",
            Self::Volume2 => "icons/volume-2.svg",
            Self::VolumeX => "icons/volume-x.svg",
            Self::Maximize => "icons/maximize.svg",
            Self::Subtitles => "icons/subtitles.svg",
            Self::AudioLines => "icons/audio-lines.svg",
            Self::Info => "icons/info.svg",
            Self::X => "icons/x.svg",
            Self::RefreshCw => "icons/refresh-cw.svg",
            Self::Check => "icons/check.svg",
            Self::CheckCircle => "icons/check-circle.svg",
            Self::Heart => "icons/heart.svg",
            Self::Shuffle => "icons/shuffle.svg",
            Self::Trash => "icons/trash.svg",
            Self::Gauge => "icons/gauge.svg",
            Self::Lock => "icons/lock.svg",
            Self::Copy => "icons/copy.svg",
            Self::StopCircle => "icons/stop-circle.svg",
            Self::Server => "icons/server.svg",
            Self::Keyboard => "icons/keyboard.svg",
            Self::Database => "icons/database.svg",
            Self::Plug => "icons/plug.svg",
            Self::AlertTriangle => "icons/alert-triangle.svg",
            Self::AlertCircle => "icons/alert-circle.svg",
            Self::Layers => "icons/layers.svg",
            Self::Eye => "icons/eye.svg",
            Self::EyeOff => "icons/eye-off.svg",
            Self::MoreHorizontal => "icons/more-horizontal.svg",
            Self::PanelLeft => "icons/panel-left.svg",
            Self::ExternalLink => "icons/external-link.svg",
            Self::Filter => "icons/filter.svg",
            Self::Loader => "icons/loader.svg",
        }
    }

    /// All built-in icon variants (useful for galleries and validation tests).
    pub const ALL: &'static [IconName] = &[
        Self::Home,
        Self::Sparkles,
        Self::Compass,
        Self::Bookmark,
        Self::ChevronRight,
        Self::ChevronLeft,
        Self::ChevronUp,
        Self::ChevronDown,
        Self::Search,
        Self::Film,
        Self::Tv,
        Self::Music,
        Self::Folder,
        Self::ListMusic,
        Self::Radio,
        Self::Download,
        Self::Users,
        Self::User,
        Self::UserPlus,
        Self::ZoomIn,
        Self::PictureInPicture,
        Self::InAppMiniPlayer,
        Self::ResizeDiagonal,
        Self::Shield,
        Self::Settings,
        Self::Sliders,
        Self::Plus,
        Self::Minus,
        Self::Play,
        Self::Pause,
        Self::RotateCcw,
        Self::RotateCw,
        Self::SkipBack,
        Self::SkipForward,
        Self::FastForward,
        Self::Volume2,
        Self::VolumeX,
        Self::Maximize,
        Self::Subtitles,
        Self::AudioLines,
        Self::Info,
        Self::X,
        Self::RefreshCw,
        Self::Check,
        Self::CheckCircle,
        Self::Heart,
        Self::Shuffle,
        Self::Trash,
        Self::Gauge,
        Self::Lock,
        Self::Copy,
        Self::StopCircle,
        Self::Server,
        Self::Keyboard,
        Self::Database,
        Self::Plug,
        Self::AlertTriangle,
        Self::AlertCircle,
        Self::Layers,
        Self::Eye,
        Self::EyeOff,
        Self::MoreHorizontal,
        Self::PanelLeft,
        Self::ExternalLink,
        Self::Filter,
        Self::Loader,
    ];
}

impl From<IconName> for SharedString {
    fn from(icon: IconName) -> Self {
        SharedString::from(icon.path())
    }
}

impl AsRef<str> for IconName {
    fn as_ref(&self) -> &str {
        self.path()
    }
}

/// Embedded 24x24 SVG icons, including Lucide and Feather-derived artwork.
/// See the module documentation for the artwork's retained licenses.
/// Rendered natively via GPUI's `svg()` GPU pipeline (`resvg` -> sprite atlas)
/// with `text_color(...)` tinting on macOS, Windows, and Linux.
#[derive(Clone, Copy, Debug, Default)]
pub struct KitAssets;

impl AssetSource for KitAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let svg_str: Option<&'static str> = match path {
            "icons/home.svg" => Some(ICON_HOME),
            "icons/sparkles.svg" => Some(ICON_SPARKLES),
            "icons/compass.svg" => Some(ICON_COMPASS),
            "icons/bookmark.svg" => Some(ICON_BOOKMARK),
            "icons/chevron-right.svg" => Some(ICON_CHEVRON_RIGHT),
            "icons/search.svg" => Some(ICON_SEARCH),
            "icons/film.svg" => Some(ICON_FILM),
            "icons/tv.svg" => Some(ICON_TV),
            "icons/music.svg" => Some(ICON_MUSIC),
            "icons/folder.svg" => Some(ICON_FOLDER),
            "icons/list-music.svg" => Some(ICON_LIST_MUSIC),
            "icons/radio.svg" => Some(ICON_RADIO),
            "icons/download.svg" => Some(ICON_DOWNLOAD),
            "icons/users.svg" => Some(ICON_USERS),
            "icons/user.svg" => Some(ICON_USER),
            "icons/zoom-in.svg" => Some(ICON_ZOOM_IN),
            "icons/picture-in-picture.svg" => Some(ICON_PIP),
            "icons/in-app-mini-player.svg" => Some(ICON_IN_APP_MINI_PLAYER),
            "icons/resize-diagonal.svg" => Some(ICON_RESIZE_DIAGONAL),
            "icons/shield.svg" => Some(ICON_SHIELD),
            "icons/settings.svg" => Some(ICON_SETTINGS),
            "icons/sliders.svg" => Some(ICON_SLIDERS),
            "icons/plus.svg" => Some(ICON_PLUS),
            "icons/minus.svg" => Some(ICON_MINUS),
            "icons/play.svg" => Some(ICON_PLAY),
            "icons/pause.svg" => Some(ICON_PAUSE),
            "icons/rotate-ccw.svg" => Some(ICON_ROTATE_CCW),
            "icons/rotate-cw.svg" => Some(ICON_ROTATE_CW),
            "icons/skip-back.svg" => Some(ICON_SKIP_BACK),
            "icons/skip-forward.svg" => Some(ICON_SKIP_FORWARD),
            "icons/fast-forward.svg" => Some(ICON_FAST_FORWARD),
            "icons/volume-2.svg" => Some(ICON_VOLUME_2),
            "icons/volume-x.svg" => Some(ICON_VOLUME_X),
            "icons/maximize.svg" => Some(ICON_MAXIMIZE),
            "icons/subtitles.svg" => Some(ICON_SUBTITLES),
            "icons/audio-lines.svg" => Some(ICON_AUDIO_LINES),
            "icons/info.svg" => Some(ICON_INFO),
            "icons/x.svg" => Some(ICON_X),
            "icons/chevron-left.svg" => Some(ICON_CHEVRON_LEFT),
            "icons/chevron-up.svg" => Some(ICON_CHEVRON_UP),
            "icons/chevron-down.svg" => Some(ICON_CHEVRON_DOWN),
            "icons/refresh-cw.svg" => Some(ICON_REFRESH_CW),
            "icons/check.svg" => Some(ICON_CHECK),
            "icons/check-circle.svg" => Some(ICON_CHECK_CIRCLE),
            "icons/heart.svg" => Some(ICON_HEART),
            "icons/shuffle.svg" => Some(ICON_SHUFFLE),
            "icons/trash.svg" => Some(ICON_TRASH),
            "icons/gauge.svg" => Some(ICON_GAUGE),
            "icons/lock.svg" => Some(ICON_LOCK),
            "icons/copy.svg" => Some(ICON_COPY),
            "icons/stop-circle.svg" => Some(ICON_STOP_CIRCLE),
            "icons/server.svg" => Some(ICON_SERVER),
            "icons/keyboard.svg" => Some(ICON_KEYBOARD),
            "icons/database.svg" => Some(ICON_DATABASE),
            "icons/plug.svg" => Some(ICON_PLUG),
            "icons/alert-triangle.svg" => Some(ICON_ALERT_TRIANGLE),
            "icons/alert-circle.svg" => Some(ICON_ALERT_CIRCLE),
            "icons/layers.svg" => Some(ICON_LAYERS),
            "icons/user-plus.svg" => Some(ICON_USER_PLUS),
            "icons/eye.svg" => Some(ICON_EYE),
            "icons/eye-off.svg" => Some(ICON_EYE_OFF),
            "icons/more-horizontal.svg" => Some(ICON_MORE_HORIZONTAL),
            "icons/panel-left.svg" => Some(ICON_PANEL_LEFT),
            "icons/external-link.svg" => Some(ICON_EXTERNAL_LINK),
            "icons/filter.svg" => Some(ICON_FILTER),
            "icons/loader.svg" => Some(ICON_LOADER),
            _ => None,
        };
        Ok(svg_str.map(|s| Cow::Borrowed(s.as_bytes())))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(IconName::ALL
            .iter()
            .map(|icon| icon.path())
            .filter(|p| path.is_empty() || p.starts_with(path))
            .map(SharedString::from)
            .collect())
    }
}

/// Lightweight inline `AssetSource` backed by a static `(path, svg)` slice.
#[derive(Clone, Copy, Debug)]
pub struct StaticAssets(pub &'static [(&'static str, &'static str)]);

impl AssetSource for StaticAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(self
            .0
            .iter()
            .find(|(k, _)| *k == path)
            .map(|(_, v)| Cow::Borrowed(v.as_bytes())))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(self
            .0
            .iter()
            .filter(|(k, _)| path.is_empty() || k.starts_with(path))
            .map(|(k, _)| SharedString::from(*k))
            .collect())
    }
}

/// Combines a primary app-specific `AssetSource` with `KitAssets` as a fallback.
/// Assets in `primary` take precedence over built-in icons.
pub struct CompositeAssets<A> {
    primary: A,
    fallback: KitAssets,
}

impl<A> CompositeAssets<A> {
    pub fn with_kit(primary: A) -> Self {
        Self {
            primary,
            fallback: KitAssets,
        }
    }
}

impl<A: AssetSource> AssetSource for CompositeAssets<A> {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        if let Some(asset) = self.primary.load(path)? {
            return Ok(Some(asset));
        }
        self.fallback.load(path)
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let mut items = self.primary.list(path)?;
        items.extend(self.fallback.list(path)?);
        Ok(items)
    }
}

const ICON_HOME: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8"/><path d="M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/></svg>"##;

const ICON_SPARKLES: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z"/><path d="M20 3v4"/><path d="M22 5h-4"/></svg>"##;

const ICON_COMPASS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><polygon points="16.24 7.76 14.12 14.12 7.76 16.24 9.88 9.88 16.24 7.76"/></svg>"##;

const ICON_BOOKMARK: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M19 21l-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z"/></svg>"#;

const ICON_CHEVRON_RIGHT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6"/></svg>"#;

const ICON_SEARCH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg>"##;

const ICON_FILM: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2"/><path d="M7 3v18"/><path d="M3 7.5h4"/><path d="M3 12h18"/><path d="M3 16.5h4"/><path d="M17 3v18"/><path d="M17 7.5h4"/><path d="M17 16.5h4"/></svg>"##;

const ICON_TV: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect width="20" height="15" x="2" y="7" rx="2" ry="2"/><polyline points="17 2 12 7 7 2"/></svg>"##;

const ICON_MUSIC: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/></svg>"##;

const ICON_FOLDER: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/></svg>"##;

const ICON_LIST_MUSIC: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15V6"/><path d="M18.5 18a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5Z"/><path d="M12 12H3"/><path d="M16 6H3"/><path d="M12 18H3"/></svg>"##;

const ICON_RADIO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M4.9 19.1C1 15.2 1 8.8 4.9 4.9"/><path d="M7.8 16.2c-2.3-2.3-2.3-6.1 0-8.5"/><circle cx="12" cy="12" r="2"/><path d="M16.2 7.8c2.3 2.3 2.3 6.1 0 8.5"/><path d="M19.1 4.9C23 8.8 23 15.1 19.1 19"/></svg>"##;

const ICON_DOWNLOAD: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" x2="12" y1="15" y2="3"/></svg>"##;

const ICON_USERS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/></svg>"##;

const ICON_IN_APP_MINI_PLAYER: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="2"/><rect x="11" y="11" width="7" height="6" rx="1"/><path d="m6 7 3 3M6 10h3V7"/></svg>"#;

const ICON_RESIZE_DIAGONAL: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="m8 16 8-8M8 11v5h5M11 8h5v5"/></svg>"#;

const ICON_SHIELD: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/></svg>"##;

const ICON_SETTINGS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/></svg>"##;

const ICON_SLIDERS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><line x1="21" x2="14" y1="4" y2="4"/><line x1="10" x2="3" y1="4" y2="4"/><line x1="21" x2="12" y1="12" y2="12"/><line x1="8" x2="3" y1="12" y2="12"/><line x1="21" x2="16" y1="20" y2="20"/><line x1="12" x2="3" y1="20" y2="20"/><line x1="14" x2="14" y1="2" y2="6"/><line x1="8" x2="8" y1="10" y2="14"/><line x1="16" x2="16" y1="18" y2="22"/></svg>"##;

const ICON_PLUS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14"/><path d="M12 5v14"/></svg>"##;

const ICON_MINUS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14"/></svg>"##;

const ICON_PLAY: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><polygon points="6 3 20 12 6 21 6 3"/></svg>"##;

const ICON_PAUSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><rect x="6" y="4" width="4" height="16" rx="1"/><rect x="14" y="4" width="4" height="16" rx="1"/></svg>"##;

const ICON_ROTATE_CCW: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/></svg>"##;

const ICON_ROTATE_CW: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/></svg>"##;

const ICON_SKIP_BACK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><polygon points="19 20 9 12 19 4 19 20"/><rect x="5" y="4" width="2.5" height="16" rx="1"/></svg>"##;

const ICON_SKIP_FORWARD: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><polygon points="5 4 15 12 5 20 5 4"/><rect x="16.5" y="4" width="2.5" height="16" rx="1"/></svg>"##;

const ICON_FAST_FORWARD: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><polygon points="13 19 22 12 13 5 13 19"/><polygon points="2 19 11 12 2 5 2 19"/></svg>"##;

const ICON_VOLUME_2: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/></svg>"##;

const ICON_VOLUME_X: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><line x1="22" x2="16" y1="9" y2="15"/><line x1="16" x2="22" y1="9" y2="15"/></svg>"##;

const ICON_MAXIMIZE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M8 3H5a2 2 0 0 0-2 2v3"/><path d="M21 8V5a2 2 0 0 0-2-2h-3"/><path d="M3 16v3a2 2 0 0 0 2 2h3"/><path d="M16 21h3a2 2 0 0 0 2-2v-3"/></svg>"##;

const ICON_SUBTITLES: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="14" x="3" y="5" rx="2" ry="2"/><path d="M7 15h4"/><path d="M15 15h2"/><path d="M7 11h2"/><path d="M13 11h4"/></svg>"##;

const ICON_AUDIO_LINES: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M2 10v3"/><path d="M6 6v11"/><path d="M10 3v18"/><path d="M14 8v7"/><path d="M18 5v13"/><path d="M22 10v3"/></svg>"##;

const ICON_INFO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/></svg>"##;

const ICON_X: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M18 6 6 18"/><path d="m6 6 12 12"/></svg>"##;

const ICON_CHEVRON_LEFT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m15 18-6-6 6-6"/></svg>"##;

const ICON_CHEVRON_UP: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m18 15-6-6-6 6"/></svg>"##;

const ICON_CHEVRON_DOWN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>"##;

const ICON_REFRESH_CW: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/></svg>"##;

const ICON_CHECK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5"/></svg>"##;

const ICON_CHECK_CIRCLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="m9 12 2 2 4-4"/></svg>"##;

const ICON_HEART: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z"/></svg>"##;

const ICON_SHUFFLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M2 18h1.4c1.3 0 2.5-.6 3.3-1.7l6.1-8.6c.7-1.1 2-1.7 3.3-1.7H22"/><path d="m18 2 4 4-4 4"/><path d="M2 6h1.9c1.5 0 2.9.9 3.6 2.2"/><path d="M22 18h-5.9c-1.3 0-2.6-.7-3.3-1.8l-.5-.8"/><path d="m18 14 4 4-4 4"/></svg>"##;

const ICON_TRASH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/></svg>"##;

const ICON_GAUGE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="m12 14 4-4"/><path d="M3.34 19a10 10 0 1 1 17.32 0"/></svg>"##;

const ICON_LOCK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/></svg>"##;

const ICON_COPY: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg>"##;

const ICON_STOP_CIRCLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><rect width="6" height="6" x="9" y="9" rx="1"/></svg>"##;

const ICON_SERVER: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect width="20" height="8" x="2" y="2" rx="2" ry="2"/><rect width="20" height="8" x="2" y="14" rx="2" ry="2"/><line x1="6" x2="6.01" y1="6" y2="6"/><line x1="6" x2="6.01" y1="18" y2="18"/></svg>"##;

const ICON_KEYBOARD: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect width="20" height="16" x="2" y="4" rx="2"/><path d="M6 8h.001"/><path d="M10 8h.001"/><path d="M14 8h.001"/><path d="M18 8h.001"/><path d="M8 12h.001"/><path d="M12 12h.001"/><path d="M16 12h.001"/><path d="M7 16h10"/></svg>"##;

const ICON_DATABASE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><ellipse cx="12" cy="5" rx="9" ry="3"/><path d="M3 5V19A9 3 0 0 0 21 19V5"/><path d="M3 12A9 3 0 0 0 21 12"/></svg>"##;

const ICON_PLUG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22v-5"/><path d="M9 8V2"/><path d="M15 8V2"/><path d="M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z"/></svg>"##;

const ICON_ALERT_TRIANGLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4"/><path d="M12 17h.01"/></svg>"##;

const ICON_ALERT_CIRCLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><line x1="12" x2="12" y1="8" y2="12"/><line x1="12" x2="12.01" y1="16" y2="16"/></svg>"##;

const ICON_LAYERS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="m12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83Z"/><path d="m22 17.65-9.17 4.16a2 2 0 0 1-1.66 0L2 17.65"/><path d="m22 12.65-9.17 4.16a2 2 0 0 1-1.66 0L2 12.65"/></svg>"##;

const ICON_USER_PLUS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><line x1="19" x2="19" y1="8" y2="14"/><line x1="22" x2="16" y1="11" y2="11"/></svg>"##;

const ICON_USER: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="8" r="4"/><path d="M4 21v-2a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v2"/></svg>"##;

const ICON_ZOOM_IN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle cx="10.5" cy="10.5" r="7.5"/><path d="m21 21-5.3-5.3M7 10.5h7M10.5 7v7"/></svg>"##;

const ICON_PIP: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="3" width="20" height="18" rx="2"/><rect x="11" y="11" width="8" height="7" rx="1"/></svg>"##;

const ICON_EYE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"/><circle cx="12" cy="12" r="3"/></svg>"##;

const ICON_EYE_OFF: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49"/><path d="M14.084 14.158a3 3 0 0 1-4.242-4.242"/><path d="M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143"/><path d="m2 2 20 20"/></svg>"##;

const ICON_MORE_HORIZONTAL: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/><circle cx="5" cy="12" r="1"/></svg>"##;

const ICON_PANEL_LEFT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/></svg>"##;

const ICON_EXTERNAL_LINK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/></svg>"##;

const ICON_FILTER: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><polygon points="22 3 2 3 10 12.46 10 19 14 21 14 12.46 22 3"/></svg>"##;

const ICON_LOADER: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-6.219-8.56"/></svg>"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_name_loads_valid_svg() {
        for &icon in IconName::ALL {
            let bytes = KitAssets
                .load(icon.path())
                .unwrap()
                .unwrap_or_else(|| panic!("missing icon asset for {icon:?} ({})", icon.path()));
            let text = std::str::from_utf8(&bytes).unwrap();
            assert!(
                text.starts_with("<svg ") && text.ends_with("</svg>"),
                "invalid svg for {icon:?}"
            );
        }
        assert_eq!(KitAssets.list("icons/").unwrap().len(), IconName::ALL.len());
    }

    #[test]
    fn composite_assets_prefers_primary_and_falls_back_to_kit() {
        const CUSTOM: &[(&str, &str)] = &[
            ("icons/brand.svg", "<svg id=\"brand\"/>"),
            ("icons/home.svg", "<svg id=\"custom-home\"/>"),
        ];
        let assets = CompositeAssets::with_kit(StaticAssets(CUSTOM));

        assert_eq!(
            assets.load("icons/brand.svg").unwrap().as_deref(),
            Some(b"<svg id=\"brand\"/>".as_slice())
        );
        assert_eq!(
            assets.load("icons/home.svg").unwrap().as_deref(),
            Some(b"<svg id=\"custom-home\"/>".as_slice())
        );
        assert!(assets.load("icons/search.svg").unwrap().is_some());
        assert!(assets.load("icons/does-not-exist.svg").unwrap().is_none());
    }
}

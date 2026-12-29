//! The two settings RFC-084 §4 asks for, and the physical window size both share.

use knotra_ui::KnotraTheme;
use knotra_ui::i18n::Locale;

pub(super) struct Setting {
    pub(super) subfolder: &'static str,
    pub(super) locale: Locale,
    pub(super) zoom_percent: f32,
    pub(super) theme: fn() -> KnotraTheme,
}

/// Both settings render a window this size, in real device pixels —
/// [`crate::tests::headless::logical_size_at_zoom`] turns that into a
/// smaller logical canvas at a given zoom, the same arithmetic a real
/// window/zoom combination gives (`main.rs`'s own `.scale_factor` hook).
pub(super) fn physical_size() -> iced_test::core::Size {
    iced_test::core::Size::new(1280.0, 720.0)
}

/// Setting A: English, 100%, Light.
pub(super) fn setting_a() -> Setting {
    Setting {
        subfolder: "a",
        locale: Locale::En,
        zoom_percent: 100.0,
        theme: KnotraTheme::light,
    }
}

/// Setting B: Japanese, 150%, Dark — the harder case for reading
/// (handoff §4: "B is the hardest case for reading").
pub(super) fn setting_b() -> Setting {
    Setting {
        subfolder: "b",
        locale: Locale::Ja,
        zoom_percent: 150.0,
        theme: KnotraTheme::dark,
    }
}

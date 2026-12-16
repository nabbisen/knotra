//! Color palette and theme tokens for knotra.
//!
//! Colors are chosen for sufficient contrast (WCAG AA) in both light and dark
//! variants. Status colors always appear alongside icons and text labels so
//! they are never the sole indicator of state.

use iced::Color;

/// The four themes knotra offers (RFC-070 D1). Saved form is snake_case
/// (`"light"` / `"dark"` / `"high_contrast_light"` / `"high_contrast_dark"`),
/// distinct from [`crate::i18n::Locale`]'s own PascalCase saved form — D1
/// names this exact saved form, and `DashboardGrouping`/`DashboardSort`
/// (`knotra-app`'s `config.rs`) already use the same `rename_all` for the
/// same reason: a value a user never sees, read back from their own saved
/// file.
///
/// Task 104: `Light` is the default, not `Dark` — never a recorded design
/// decision before this, just the shape the very first commit happened to
/// take. For many older eyes, dark text on a light background is easier to
/// read: more light reaching the eye, and less blooming of light text
/// against a dark field for anyone with astigmatism. A user who prefers
/// dark still chooses it in Settings, and `load_config`'s own
/// `dark_theme = true` compatibility mapping (RFC-070 D1) means anyone who
/// already chose it — before or after this change — keeps it; only a
/// genuinely unconfigured, brand-new installation is affected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    #[default]
    Light,
    Dark,
    HighContrastLight,
    HighContrastDark,
}

/// The application's iced `Theme` extension carrying knotra-specific tokens.
///
/// Wraps the built-in `iced::Theme` so that both the light and dark system
/// preferences are respected while adding semantic status colours and the
/// Snora Design token set (RFC-034 D1/R3).
#[derive(Debug, Clone)]
pub struct KnotraTheme {
    pub base: iced::Theme,
    /// Snora Design token bundle: palette, spacing, typography, radius, and
    /// focus tokens (RFC-033 D7). `KnotraTheme::light()`/`dark()`/
    /// `high_contrast_light()`/`high_contrast_dark()` map to
    /// `Tokens::light()`/`dark()`/`high_contrast_light()`/
    /// `high_contrast_dark()` one-to-one.
    pub tokens: snora::design::Tokens,
}

impl KnotraTheme {
    /// RFC-070 D2: the only constructor the app itself calls — every other
    /// constructor below exists for this to dispatch to (and for this
    /// file's own tests, which legitimately need one preset at a time).
    /// `R2` pins this as a standing rule with a guard, not only a style
    /// preference: `git grep` finds no `KnotraTheme::light()`/`dark()`/
    /// `high_contrast_light()`/`high_contrast_dark()` call anywhere under
    /// `crates/knotra-app`.
    #[must_use]
    pub fn from_choice(choice: ThemeChoice) -> Self {
        match choice {
            ThemeChoice::Light => Self::light(),
            ThemeChoice::Dark => Self::dark(),
            ThemeChoice::HighContrastLight => Self::high_contrast_light(),
            ThemeChoice::HighContrastDark => Self::high_contrast_dark(),
        }
    }

    /// Task 107 Commit 3 (the owner's decision, Review 272 §5.1, accepted
    /// 2026-11-09): built from `Tokens::light_aaa()`, not `Tokens::light()`
    /// — every declared text pair reaches 7:1, not 4.5:1, with the same
    /// backgrounds and overall look (snora's own module doc for
    /// `light_aaa`). `ThemeChoice::Light` still names this constructor;
    /// nothing elsewhere needed to change to pick up the stricter preset.
    pub fn light() -> Self {
        let mut tokens = snora::design::Tokens::light_aaa();
        // Task 107 Commit 2: every snora-drawn control's own pointer
        // target is at least `BUTTON_HEIGHT` — the same floor knotra
        // already holds its own widgets to (RFC-073 D8) — from this one
        // value, in every theme.
        tokens.targets.min = crate::widget::BUTTON_HEIGHT;
        // RFC-075 stage 2 §1 (Review 298 F2): knotra draws every one of
        // its own controls and fields in `body` (RFC-056); snora draws a
        // select's value, its menu's rows, and a checkbox's label in
        // `label` (`snora_widgets::form::Skin::designed`). Derived from
        // `body` here, not a separate size, so the two cannot drift apart
        // — one size of control text, not two.
        tokens.typography.label = tokens.typography.body;
        KnotraTheme {
            // RFC-057 D1/R1: `base` is what `main.rs` hands to iced as the
            // application theme — every widget with no explicit `.style()`
            // (five confirmed `scrollable` sites, more unmeasured — R2)
            // renders from it. Built from the same `tokens` stored below
            // rather than a second `Tokens::light_aaa()` call, so the two
            // fields cannot drift from each other.
            base: snora::design::theme(&tokens),
            tokens,
        }
    }

    /// Task 107 Commit 3: `Tokens::dark_aaa()`, the `light_aaa` decision's
    /// Dark counterpart — see [`Self::light`].
    pub fn dark() -> Self {
        let mut tokens = snora::design::Tokens::dark_aaa();
        tokens.targets.min = crate::widget::BUTTON_HEIGHT;
        // RFC-075 stage 2 §1: see `light`'s own comment.
        tokens.typography.label = tokens.typography.body;
        KnotraTheme {
            base: snora::design::theme(&tokens),
            tokens,
        }
    }

    /// RFC-070 D1/D4: snora's own high-contrast light preset, held to the
    /// RFC's own stricter floors (see this file's contrast suite test) —
    /// not a knotra-authored palette.
    pub fn high_contrast_light() -> Self {
        let mut tokens = snora::design::Tokens::high_contrast_light();
        tokens.targets.min = crate::widget::BUTTON_HEIGHT;
        // RFC-075 stage 2 §1: see `light`'s own comment.
        tokens.typography.label = tokens.typography.body;
        KnotraTheme {
            base: snora::design::theme(&tokens),
            tokens,
        }
    }

    /// RFC-070 D1/D4: snora's own high-contrast dark preset, same reasoning
    /// as [`Self::high_contrast_light`].
    pub fn high_contrast_dark() -> Self {
        let mut tokens = snora::design::Tokens::high_contrast_dark();
        tokens.targets.min = crate::widget::BUTTON_HEIGHT;
        // RFC-075 stage 2 §1: see `light`'s own comment.
        tokens.typography.label = tokens.typography.body;
        KnotraTheme {
            base: snora::design::theme(&tokens),
            tokens,
        }
    }

    // -- D7 colour role accessors -------------------------------------------
    // Thin accessors over `self.tokens.palette`, converted to `iced::Color`.
    // Application view code reads roles through these, never through
    // `snora::design` directly (RFC-034 R2).

    pub fn background(&self) -> Color {
        to_iced(self.tokens.palette.background)
    }

    pub fn surface(&self) -> Color {
        to_iced(self.tokens.palette.surface)
    }

    pub fn surface_raised(&self) -> Color {
        to_iced(self.tokens.palette.surface_raised)
    }

    pub fn border(&self) -> Color {
        to_iced(self.tokens.palette.border)
    }

    pub fn text_primary(&self) -> Color {
        to_iced(self.tokens.palette.text_primary)
    }

    pub fn text_secondary(&self) -> Color {
        to_iced(self.tokens.palette.text_secondary)
    }

    pub fn text_muted(&self) -> Color {
        to_iced(self.tokens.palette.text_muted)
    }

    pub fn focus(&self) -> Color {
        to_iced(self.tokens.palette.focus)
    }

    pub fn accent(&self) -> Color {
        to_iced(self.tokens.palette.accent)
    }

    pub fn accent_text(&self) -> Color {
        to_iced(self.tokens.palette.accent_text)
    }

    pub fn danger(&self) -> Color {
        to_iced(self.tokens.palette.danger)
    }

    pub fn danger_text(&self) -> Color {
        to_iced(self.tokens.palette.danger_text)
    }

    pub fn warning(&self) -> Color {
        to_iced(self.tokens.palette.warning)
    }

    pub fn warning_text(&self) -> Color {
        to_iced(self.tokens.palette.warning_text)
    }

    pub fn success(&self) -> Color {
        to_iced(self.tokens.palette.success)
    }

    pub fn success_text(&self) -> Color {
        to_iced(self.tokens.palette.success_text)
    }
}

fn to_iced(color: snora::design::Color) -> Color {
    snora::design::style::color::to_iced_color(color)
}

impl Default for KnotraTheme {
    fn default() -> Self {
        KnotraTheme::dark()
    }
}

#[cfg(test)]
mod tests;

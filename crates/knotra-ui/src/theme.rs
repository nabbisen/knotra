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
/// `System` is the default (RFC-087 stage 2 D2) — not `Light`, no longer.
/// `Light` had been the default from the very first commit, with no
/// recorded design reason beyond its own shape; for many older eyes, dark
/// text on a light background is still easier to read, so a user who
/// prefers dark still chooses it in Settings, exactly as before.
/// `load_config`'s own `dark_theme = true` compatibility mapping
/// (RFC-070 D1) means anyone who already chose a theme — before or after
/// this change, by either the old boolean or the current `theme` key —
/// keeps it unchanged; only a genuinely unconfigured, brand-new
/// installation (or an older file with neither key) now gets
/// [`ThemeChoice::System`] instead of [`ThemeChoice::Light`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    Light,
    Dark,
    HighContrastLight,
    HighContrastDark,
    /// RFC-087 D1: knotra is light or dark as the system is, and uses the
    /// matching high-contrast theme when the system asks for more
    /// contrast — see [`KnotraTheme::from_choice`]'s own `System` arm for
    /// the mapping. RFC-087 stage 2 D2: this is now the default — a new
    /// installation, a settings file with no theme, and an unrecognized
    /// value (which still shows its own fallback banner) all give this
    /// variant (`config.rs`'s `resolve_theme_key` needed no edit: it
    /// already called `ThemeChoice::default()` for exactly these three
    /// cases). Until the system answers, or if it never does,
    /// [`KnotraTheme::from_choice`]'s own `System` arm already resolves
    /// against a light/standard-contrast default by construction, so
    /// Light is what is actually drawn in the meantime — nothing here
    /// needed to additionally encode that.
    #[default]
    System,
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
    ///
    /// RFC-087 D2/D3: `system` is the system's last known answer — `None`
    /// scheme and [`snora::system::SystemContrast::NoPreference`] before
    /// the always-on subscription (`app::subscription`) has ever reported
    /// one, exactly like a system that genuinely has no preference, so a
    /// not-yet-answered system and a system with nothing to say draw the
    /// same (D2's own "nothing, or no answer" row). Read only when
    /// `choice` is [`ThemeChoice::System`] — every other choice ignores it
    /// entirely, by construction (the other four arms below never
    /// mention it).
    #[must_use]
    pub fn from_choice(choice: ThemeChoice, system: snora::system::SystemAppearance) -> Self {
        match choice {
            ThemeChoice::Light => Self::light(),
            ThemeChoice::Dark => Self::dark(),
            ThemeChoice::HighContrastLight => Self::high_contrast_light(),
            ThemeChoice::HighContrastDark => Self::high_contrast_dark(),
            ThemeChoice::System => {
                // RFC-087 D2: a light, standard-contrast default —
                // `resolve` fills in whatever the system actually said,
                // never lowering contrast and never guessing a scheme the
                // system did not report.
                let appearance = system.resolve(snora::design::Appearance::new(
                    snora::design::Scheme::Light,
                    snora::design::ContrastLevel::Standard,
                ));
                // Dispatches to knotra's own four constructors below, never
                // to `snora::design::Appearance::tokens()` — that method
                // maps straight to `snora::design::Tokens`'s own plain
                // presets, skipping both of knotra's own per-theme
                // adjustments (`tokens.targets.min`, `tokens.typography.
                // label`) every constructor here applies. `ContrastLevel`
                // is `#[non_exhaustive]` (snora may add a level later), so
                // this needs a wildcard even though `resolve` only ever
                // produces `Standard` or `High` from a `Standard` default
                // (its own doc comment) — any contrast short of `High`
                // (today only ever `Standard`) falls to the plain scheme
                // theme, the same as RFC-087 D2's own table has it.
                match (appearance.scheme, appearance.contrast) {
                    (snora::design::Scheme::Light, snora::design::ContrastLevel::High) => {
                        Self::high_contrast_light()
                    }
                    (snora::design::Scheme::Dark, snora::design::ContrastLevel::High) => {
                        Self::high_contrast_dark()
                    }
                    (snora::design::Scheme::Light, _) => Self::light(),
                    (snora::design::Scheme::Dark, _) => Self::dark(),
                }
            }
        }
    }

    /// Commit 3 (the owner's decision, accepted
    /// 2026-11-09): built from `Tokens::light_aaa()`, not `Tokens::light()`
    /// — every declared text pair reaches 7:1, not 4.5:1, with the same
    /// backgrounds and overall look (snora's own module doc for
    /// `light_aaa`). `ThemeChoice::Light` still names this constructor;
    /// nothing elsewhere needed to change to pick up the stricter preset.
    pub fn light() -> Self {
        let mut tokens = snora::design::Tokens::light_aaa();
        // Commit 2: every snora-drawn control's own pointer
        // target is at least `BUTTON_HEIGHT` — the same floor knotra
        // already holds its own widgets to (RFC-073 D8) — from this one
        // value, in every theme.
        tokens.targets.min = crate::widget::BUTTON_HEIGHT;
        // RFC-075 stage 2 §1: knotra draws every one of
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

    /// Commit 3: `Tokens::dark_aaa()`, the `light_aaa` decision's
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

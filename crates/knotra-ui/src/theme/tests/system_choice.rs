//! RFC-087 D2: `ThemeChoice::System`'s mapping, through `from_choice`.
//! Split out of `theme/tests.rs` (RFC-082's own file-length guard) rather
//! than left inline — a topic of its own, not a continuation of the
//! contrast-matrix tests above it.

use crate::theme::{KnotraTheme, ThemeChoice};

/// RFC-087 D2's own table, one assertion per cell — `(system's scheme,
/// system's contrast) -> the theme actually drawn`. Compared by
/// `tokens` (derives `PartialEq`), which also proves the two knotra-only
/// adjustments every constructor applies (`targets.min`, `typography.
/// label`) are present too — not only that the right *preset* was
/// chosen underneath.
#[test]
fn system_choice_draws_each_cell_of_d2s_table() {
    use snora::system::{SystemAppearance, SystemContrast};

    let cells: [(SystemAppearance, KnotraTheme); 6] = [
        (
            SystemAppearance::default().with_scheme(snora::design::Scheme::Light),
            KnotraTheme::light(),
        ),
        (
            SystemAppearance::default()
                .with_scheme(snora::design::Scheme::Light)
                .with_contrast(SystemContrast::More),
            KnotraTheme::high_contrast_light(),
        ),
        (
            SystemAppearance::default().with_scheme(snora::design::Scheme::Dark),
            KnotraTheme::dark(),
        ),
        (
            SystemAppearance::default()
                .with_scheme(snora::design::Scheme::Dark)
                .with_contrast(SystemContrast::More),
            KnotraTheme::high_contrast_dark(),
        ),
        // RFC-087 D2's own "nothing, or no answer" row: no scheme at all.
        (SystemAppearance::default(), KnotraTheme::light()),
        (
            SystemAppearance::default().with_contrast(SystemContrast::More),
            KnotraTheme::high_contrast_light(),
        ),
    ];

    for (system, expected) in cells {
        let drawn = KnotraTheme::from_choice(ThemeChoice::System, system);
        assert_eq!(
            drawn.tokens, expected.tokens,
            "system answer {system:?} must draw the same tokens as the matching preset"
        );
    }
}

/// RFC-087 D1/D2: every choice *besides* `System` ignores the system's
/// answer entirely — the same theme for a system that says light, dark,
/// either with more contrast, or nothing at all.
#[test]
fn every_non_system_choice_ignores_every_system_answer() {
    use snora::system::{SystemAppearance, SystemContrast};

    let answers = [
        SystemAppearance::default(),
        SystemAppearance::default().with_scheme(snora::design::Scheme::Light),
        SystemAppearance::default().with_scheme(snora::design::Scheme::Dark),
        SystemAppearance::default()
            .with_scheme(snora::design::Scheme::Light)
            .with_contrast(SystemContrast::More),
        SystemAppearance::default()
            .with_scheme(snora::design::Scheme::Dark)
            .with_contrast(SystemContrast::More),
        SystemAppearance::default().with_contrast(SystemContrast::More),
    ];

    for choice in [
        ThemeChoice::Light,
        ThemeChoice::Dark,
        ThemeChoice::HighContrastLight,
        ThemeChoice::HighContrastDark,
    ] {
        let expected = KnotraTheme::from_choice(choice, SystemAppearance::default()).tokens;
        for system in answers {
            let drawn = KnotraTheme::from_choice(choice, system);
            assert_eq!(
                drawn.tokens, expected,
                "{choice:?} must ignore the system's answer {system:?}"
            );
        }
    }
}

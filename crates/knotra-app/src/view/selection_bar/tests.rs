use super::*;
use crate::config::AppConfig;
use crate::state::AppState;

/// The bar is not rendered while `selection_mode` is false, so none of
/// its five controls can be a Tab stop then either — true by
/// construction now (RFC-075: nothing declares an order any more),
/// checked here the same way every other "not drawn" case is: `view`
/// returns `None`.
#[test]
fn view_is_none_when_not_in_selection_mode() {
    let state = AppState::new(AppConfig::default());
    assert!(!state.selection_mode);
    assert!(view(&state, WidthMode::Standard).is_none());
}

/// Selection mode with nothing selected still draws the bar — Exit
/// selection is reachable either way; the four bulk actions become
/// disabled controls (RFC-075 D4 b: not Tab stops at all, unlike
/// knotra's own retired "still a Tab stop, activation is a no-op"
/// rule) rather than being removed from the tree. The disabled-is-not-
/// a-Tab-stop behaviour itself is `*_control`'s own, covered by
/// `knotra-ui`'s primitive tests, not re-tested per view here.
#[test]
fn view_still_renders_with_nothing_selected() {
    let mut state = AppState::new(AppConfig::default());
    state.selection_mode = true;
    assert!(view(&state, WidthMode::Standard).is_some());
}

/// Task 130 §2: the exact text of `hidden_count_line`, in both
/// languages, at a few counts — the colon and the space after it are
/// ASCII in both, the brackets in Japanese are full-width, copied byte
/// for byte from the owner's own approved text.
///
/// **Seen failing first**, confirmed directly: changing one character
/// of `plain.selection.hidden_label`'s Japanese value (「選択中で非表示」
/// to 「選択中が非表示」) failed this test with a mismatch on every
/// Japanese case, as expected; reverted before this test was committed.
#[test]
fn hidden_count_line_is_exact_in_both_languages() {
    let cases: &[(knotra_ui::i18n::Locale, usize, &str)] = &[
        (
            knotra_ui::i18n::Locale::En,
            1,
            "Selected but not shown: 1 (not included)",
        ),
        (
            knotra_ui::i18n::Locale::En,
            2,
            "Selected but not shown: 2 (not included)",
        ),
        (
            knotra_ui::i18n::Locale::En,
            12,
            "Selected but not shown: 12 (not included)",
        ),
        (
            knotra_ui::i18n::Locale::Ja,
            1,
            "選択中で非表示: 1 件（対象外）",
        ),
        (
            knotra_ui::i18n::Locale::Ja,
            2,
            "選択中で非表示: 2 件（対象外）",
        ),
        (
            knotra_ui::i18n::Locale::Ja,
            12,
            "選択中で非表示: 12 件（対象外）",
        ),
    ];

    for &(locale, n, expected) in cases {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        assert_eq!(
            hidden_count_line(&state, n),
            expected,
            "locale={locale:?} n={n}"
        );
    }
}

/// RFC-073 A8 handoff §1 W9, via Amendment A3 §1 (Review 372 R1): the
/// selected-count label, one space each side of the number, same shape
/// as `hidden_count_line_is_exact_in_both_languages` above checks for
/// the hidden-count line.
///
/// **Seen failing first**, against the old `"✓  {}  {}"` (two spaces
/// each side): every case below read `"✓  2  selected"` /
/// 「✓  2  件選択中」 instead.
#[test]
fn selected_count_line_is_exact_in_both_languages() {
    let cases: &[(knotra_ui::i18n::Locale, usize, &str)] = &[
        (knotra_ui::i18n::Locale::En, 1, "✓ 1 selected"),
        (knotra_ui::i18n::Locale::En, 2, "✓ 2 selected"),
        (knotra_ui::i18n::Locale::En, 12, "✓ 12 selected"),
        (knotra_ui::i18n::Locale::Ja, 1, "✓ 1 件選択中"),
        (knotra_ui::i18n::Locale::Ja, 2, "✓ 2 件選択中"),
        (knotra_ui::i18n::Locale::Ja, 12, "✓ 12 件選択中"),
    ];

    for &(locale, n, expected) in cases {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        assert_eq!(
            selected_count_line(&state, n),
            expected,
            "locale={locale:?} n={n}"
        );
    }
}

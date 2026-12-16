use super::*;
use knotra_ui::i18n::{Catalog, Locale};

/// RFC-049 D4/R6: `every_literal_t_call_names_an_existing_key` only sees
/// literal `t(...)` calls written with the key inline — resolving
/// `b.where_key`/`b.action_key` through a variable is invisible to it,
/// the same gap RFC-038 needed a dedicated guard for (`label_en`,
/// `061`/`062`). Driven from `BINDINGS` itself, not a hand-copied list
/// of keys, so a new row added without adding its keys fails here
/// rather than shipping a key rendered as its own name.
#[test]
fn every_binding_key_resolves_in_both_catalogs() {
    let en = Catalog::for_locale(Locale::En);
    let ja = Catalog::for_locale(Locale::Ja);

    let mut missing = Vec::new();
    for b in BINDINGS {
        for key in [b.where_key, b.action_key] {
            if !en.contains_key(key) {
                missing.push(format!("{key} (missing from English)"));
            }
            if !ja.contains_key(key) {
                missing.push(format!("{key} (missing from Japanese)"));
            }
        }
    }

    assert!(
        missing.is_empty(),
        "these shortcut.* keys, referenced by BINDINGS, do not resolve: {missing:?}"
    );
}

/// RFC-081 D8: "Keyboard Shortcuts" → "Keyboard shortcuts" — the one
/// Title Case title in the app. Japanese is unchanged (no case to
/// fix), so this is English-only.
#[test]
fn overlay_title_is_sentence_case_not_title_case() {
    use iced_test::core::Size;

    let mut state = AppState::new(crate::config::AppConfig::default());
    state.catalog = Catalog::for_locale(Locale::En);
    let size = Size::new(1100.0, 900.0);
    let mut ui = crate::tests::headless::simulator(view(&state), size);

    assert!(
        ui.find("Keyboard shortcuts").is_ok(),
        "the overlay's own title must read as sentence case"
    );
    assert!(
        ui.find("Keyboard Shortcuts").is_err(),
        "the old Title Case wording must not remain"
    );
}

/// Task 144 §3: the one row whose `keys` carries a `{or}` placeholder
/// — the English word "or" was hard-coded even in the Japanese
/// overlay. Every other row's `keys` has no placeholder and must
/// pass through unchanged.
#[test]
fn keys_or_placeholder_is_localised_and_other_rows_are_unaffected() {
    let en = Catalog::for_locale(Locale::En);
    let ja = Catalog::for_locale(Locale::Ja);

    let go_to_search = BINDINGS
        .iter()
        .find(|b| b.keys.contains("{or}"))
        .expect("one row names two alternatives with {or}");
    assert_eq!(
        crate::placeholders::fill(go_to_search.keys, &[("or", en.t("shortcut.or"))]),
        "/ or Ctrl+/"
    );
    assert_eq!(
        crate::placeholders::fill(go_to_search.keys, &[("or", ja.t("shortcut.or"))]),
        "/ または Ctrl+/"
    );

    for b in BINDINGS.iter().filter(|b| !b.keys.contains("{or}")) {
        assert_eq!(
            crate::placeholders::fill(b.keys, &[("or", en.t("shortcut.or"))]),
            b.keys,
            "a row with no {{or}} placeholder must be unaffected by the fill"
        );
    }
}

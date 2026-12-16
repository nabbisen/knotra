use super::*;
use crate::config::AppConfig;

/// Task 144 §3: the tag-push status sentence, whole, in both
/// languages and both the success and partial-failure branch —
/// replaces a join whose English never resolved "project(s)." to
/// either form, and whose Japanese had a doubled space before the
/// failure count.
#[test]
fn tag_push_status_text_is_one_whole_sentence_in_both_languages() {
    let en = AppState::new(AppConfig::default());
    assert_eq!(
        tag_push_status_text(&en, 1, 0),
        "Release point shared — 1 project."
    );
    assert_eq!(
        tag_push_status_text(&en, 3, 0),
        "Release point shared — 3 projects."
    );
    assert_eq!(
        tag_push_status_text(&en, 2, 1),
        "Release point sharing: 2 done, 1 failed."
    );

    let mut ja = AppState::new(AppConfig::default());
    ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
    assert_eq!(
        tag_push_status_text(&ja, 3, 0),
        "リリースポイントを共有しました — 3 件。"
    );
    assert_eq!(
        tag_push_status_text(&ja, 2, 1),
        "リリースポイントの共有：2 件完了、1 件失敗。"
    );
}

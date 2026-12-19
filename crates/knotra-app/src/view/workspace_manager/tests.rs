use super::*;
use crate::config::AppConfig;
use crate::state::AppState;

/// The delete-workspace body sentence, whole, in both
/// languages — replaces a join that put a stray "." right after the
/// closing quote in English ('This removes "X". from knotra.') and
/// ASCII quotes/periods around a Japanese name.
#[test]
fn delete_body_text_is_one_whole_sentence_in_both_languages() {
    let en = AppState::new(AppConfig::default());
    assert_eq!(
        delete_body_text(&en, "Sprint planning session"),
        "This removes \"Sprint planning session\" from knotra. Project folders on this computer stay where they are."
    );

    let mut ja = AppState::new(AppConfig::default());
    ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
    assert_eq!(
        delete_body_text(&ja, "Sprint planning session"),
        "削除対象：「Sprint planning session」。knotra の一覧から削除します。プロジェクトフォルダーはこのまま残ります。"
    );
}

/// English singular/plural ("1 project" vs "N projects"
/// — "1 projects in this workspace" was the bug); Japanese needs no
/// split.
#[test]
fn delete_project_count_text_has_an_english_singular() {
    let en = AppState::new(AppConfig::default());
    assert_eq!(
        delete_project_count_text(&en, 1),
        "1 project in this workspace"
    );
    assert_eq!(
        delete_project_count_text(&en, 3),
        "3 projects in this workspace"
    );

    let mut ja = AppState::new(AppConfig::default());
    ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
    assert_eq!(
        delete_project_count_text(&ja, 1),
        "1 件のプロジェクトがあります"
    );
    assert_eq!(
        delete_project_count_text(&ja, 3),
        "3 件のプロジェクトがあります"
    );
}

use super::no_change_projects_line;
use crate::config::AppConfig;
use crate::state::AppState;

/// Task 145 §4: `no_change_projects_line`'s own separator is the
/// catalog's, not a literal `", "` -- "変更なし: a、b" in Japanese,
/// with one project and with two.
#[test]
fn no_change_projects_line_joins_with_the_catalogs_own_separator_in_both_languages() {
    let en = AppState::new(AppConfig::default());
    let mut ja = AppState::new(AppConfig::default());
    ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);

    let one = ["billing-service"];
    let two = ["billing-service", "payments"];

    assert_eq!(
        no_change_projects_line(&en, &one),
        "No changes: billing-service"
    );
    assert_eq!(
        no_change_projects_line(&en, &two),
        "No changes: billing-service, payments"
    );
    assert_eq!(
        no_change_projects_line(&ja, &one),
        "変更なし: billing-service"
    );
    assert_eq!(
        no_change_projects_line(&ja, &two),
        "変更なし: billing-service、payments"
    );
}

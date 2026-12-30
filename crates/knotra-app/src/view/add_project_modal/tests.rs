use super::*;
use crate::config::AppConfig;
use crate::state::add_project_search::SearchOutcome;

// -----------------------------------------------------------------------
// RFC-089 D1: a stopped search is not the same as an exhaustive one that
// truly found nothing, and unreadable folders are named whether or not
// the search also found something.
// -----------------------------------------------------------------------

/// Drives every [`SearchStopReason`], plus a finished search (`None`), in
/// both languages — "Drive each named case" (the handoff's own words),
/// against the real [`SearchOutcome`] type rather than a diff of the view
/// code.
#[test]
fn nothing_found_text_names_each_stop_reason_in_both_languages() {
    let en = AppState::new(AppConfig::default());
    let mut ja = AppState::new(AppConfig::default());
    ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);

    let finished = SearchOutcome::default();
    assert_eq!(
        nothing_found_text(&en, &finished),
        "No projects found in this folder."
    );
    assert_eq!(
        nothing_found_text(&ja, &finished),
        "このフォルダーにプロジェクトは見つかりませんでした。"
    );

    let stopped_by_user = SearchOutcome {
        stopped: Some(SearchStopReason::User),
        ..Default::default()
    };
    assert_eq!(
        nothing_found_text(&en, &stopped_by_user),
        "Stopped before the search finished. No projects found so far."
    );
    assert_eq!(
        nothing_found_text(&ja, &stopped_by_user),
        "検索の途中で中止しました。それまでにプロジェクトは見つかりませんでした。"
    );

    let stopped_by_limit = SearchOutcome {
        stopped: Some(SearchStopReason::Limit),
        ..Default::default()
    };
    assert_eq!(
        nothing_found_text(&en, &stopped_by_limit),
        "No projects found in the first 100,000 folders. Choose a smaller folder to search all of it."
    );
    assert_eq!(
        nothing_found_text(&ja, &stopped_by_limit),
        "最初の 100,000 フォルダーでは、プロジェクトが見つかりませんでした。すべてを探すには、より小さいフォルダーを選んでください。"
    );
}

/// With nothing unreadable, there are no lines at all — the empty branch
/// must not grow a heading with nothing under it.
#[test]
fn unreadable_lines_text_is_empty_when_nothing_was_unreadable() {
    let en = AppState::new(AppConfig::default());
    assert!(unreadable_lines_text(&en, &SearchOutcome::default()).is_empty());
}

/// One unreadable folder: the singular heading, then its own path —
/// named regardless of whether the search also found something
/// (`stopped` set here too, since a stopped-and-empty search is exactly
/// the case this RFC adds the heading to).
#[test]
fn unreadable_lines_text_names_one_folder_singular() {
    let en = AppState::new(AppConfig::default());
    let outcome = SearchOutcome {
        stopped: Some(SearchStopReason::User),
        unreadable: vec![std::path::PathBuf::from("locked")],
        ..Default::default()
    };
    assert_eq!(
        unreadable_lines_text(&en, &outcome),
        vec!["Couldn't read: 1 folder".to_owned(), "locked".to_owned()]
    );
}

/// More than one: the plural heading, then every path in order.
#[test]
fn unreadable_lines_text_names_every_folder_plural() {
    let en = AppState::new(AppConfig::default());
    let outcome = SearchOutcome {
        unreadable: vec![
            std::path::PathBuf::from("locked-a"),
            std::path::PathBuf::from("locked-b"),
        ],
        ..Default::default()
    };
    assert_eq!(
        unreadable_lines_text(&en, &outcome),
        vec![
            "Couldn't read: 2 folders".to_owned(),
            "locked-a".to_owned(),
            "locked-b".to_owned(),
        ]
    );
}

/// RFC-076 stage 2 §7: numbers are composed, never typed into the
/// catalog — checked for 1, 2 and 12, in both languages, the same way
/// RFC-074's own composed counts are checked.
#[test]
fn composed_counts_are_exact_for_one_two_and_twelve_in_both_languages() {
    let en = AppState::new(AppConfig::default());
    let mut ja = AppState::new(AppConfig::default());
    ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);

    let cases: &[(u64, &str, &str)] = &[
        (1, "Projects found: 1", "見つかったプロジェクト: 1 件"),
        (2, "Projects found: 2", "見つかったプロジェクト: 2 件"),
        (12, "Projects found: 12", "見つかったプロジェクト: 12 件"),
    ];
    for &(n, expected_en, expected_ja) in cases {
        assert_eq!(
            compose_count(en.t("plain.add_project.search.progress"), n),
            expected_en
        );
        assert_eq!(
            compose_count(ja.t("plain.add_project.search.progress"), n),
            expected_ja
        );
    }

    let add_cases: &[(u64, &str, &str)] = &[
        (1, "Add projects (1)", "プロジェクトを追加（1 件）"),
        (2, "Add projects (2)", "プロジェクトを追加（2 件）"),
        (12, "Add projects (12)", "プロジェクトを追加（12 件）"),
    ];
    for &(n, expected_en, expected_ja) in add_cases {
        assert_eq!(
            compose_count(en.t("plain.add_project.search.add"), n),
            expected_en
        );
        assert_eq!(
            compose_count(ja.t("plain.add_project.search.add"), n),
            expected_ja
        );
    }

    // English singular: "1 folder", but "2 folders"/"12 folders".
    // Japanese has one form, both keys read the same either way.
    assert_eq!(
        compose_count(en.t("plain.add_project.search.unreadable_singular"), 1),
        "Couldn't read: 1 folder"
    );
    assert_eq!(
        compose_count(en.t("plain.add_project.search.unreadable_plural"), 2),
        "Couldn't read: 2 folders"
    );
    assert_eq!(
        compose_count(en.t("plain.add_project.search.unreadable_plural"), 12),
        "Couldn't read: 12 folders"
    );
    assert_eq!(
        compose_count(ja.t("plain.add_project.search.unreadable_singular"), 1),
        "読み取れなかったフォルダー: 1 件"
    );
    assert_eq!(
        compose_count(ja.t("plain.add_project.search.unreadable_plural"), 2),
        "読み取れなかったフォルダー: 2 件"
    );

    // The folder-limit line's own number: `ScanLimits::default()`'s
    // real value, grouped with a thousands separator — never typed
    // into the catalog.
    assert_eq!(
        compose_count(en.t("plain.add_project.search.stopped_limit"), 100_000),
        "Stopped after 100,000 folders. Choose a smaller folder to search all of it."
    );
    assert_eq!(
        compose_count(ja.t("plain.add_project.search.stopped_limit"), 100_000),
        "100,000 フォルダーで検索を止めました。すべてを探すには、より小さいフォルダーを選んでください。"
    );
}

// -----------------------------------------------------------------------
// RFC-076 Amendment A1: the folder column only tells the user something
// when it differs from the row's own name.
// -----------------------------------------------------------------------

#[test]
fn secondary_folder_is_none_when_the_folder_is_just_the_name_again() {
    assert_eq!(
        secondary_folder("alpha", std::path::Path::new("alpha")),
        None
    );
}

#[test]
fn secondary_folder_shows_a_nested_path() {
    assert_eq!(
        secondary_folder("api", std::path::Path::new("team-a/api")),
        Some("team-a/api".to_owned())
    );
}

#[test]
fn secondary_folder_shows_a_name_d5_widened_on_collision() {
    assert_eq!(
        secondary_folder("api (team-a)", std::path::Path::new("team-a/api")),
        Some("team-a/api".to_owned())
    );
}

#[test]
fn secondary_folder_shows_an_already_added_rows_own_custom_workspace_name() {
    assert_eq!(
        secondary_folder("My API", std::path::Path::new("api")),
        Some("api".to_owned())
    );
}

/// Through the real view: a row nested under a folder different from
/// its own name shows that folder as secondary text.
///
/// The companion case — a flat row (folder identical to its name)
/// shows none — is not checked here too: `Simulator::find`'s own
/// `&str` selector matches by content alone, and a flat row's own
/// name is already drawn elsewhere on the same row (its own tick's
/// label, or, for an already-added row, its own name cell), so a
/// search for that exact text would succeed regardless of whether the
/// folder cell itself is blank — nothing distinguishes "found once,
/// correctly, as the name" from "found twice, the second time as a
/// wrongly-shown folder" through content search alone. `folder_cell_
/// text`'s own direct tests above are what actually prove the blank
/// rule; this proves only that the function's own non-blank case is
/// correctly wired into the real view.
#[test]
fn a_nested_rows_folder_is_shown_through_the_real_view() {
    use crate::state::add_project_search::{FoundRow, SearchOutcome, SearchPhase, SearchState};
    use knotra_vcs::model::status::VcsKind;

    let mut state = AppState::new(AppConfig::default());
    let mut search = SearchState::new(std::path::PathBuf::from("/tmp/knotra-demo"), 0);
    search.phase = SearchPhase::Done(SearchOutcome {
        found: vec![FoundRow {
            relative_path: std::path::PathBuf::from("team-a/api"),
            kind: VcsKind::Git,
            name: "api".to_owned(),
            ticked: true,
        }],
        ..Default::default()
    });
    state.add_project_dialog = Some(crate::state::AddProjectDialog {
        step: AddProjectStep::Search(search),
        ..Default::default()
    });

    let element = view(&state).expect("the dialog is open, so its view must be Some");
    let mut ui = crate::tests::headless::simulator(element, iced::Size::new(900.0, 700.0));
    assert!(
        ui.find("team-a/api").is_ok(),
        "the nested row's own folder must be shown as secondary text"
    );
}

/// RFC-081 D7: when every project the search found is already in the
/// workspace, the disabled Add's own reason names that, rather than
/// the generic "Choose at least one project." (still shown when
/// something could be ticked but none is — not checked here, already
/// covered by this module's other tests through `add_reason`'s
/// existing `ticked == 0` branch).
#[test]
fn all_already_added_names_itself_through_the_real_view() {
    use crate::state::add_project_search::{
        AlreadyAddedRow, SearchOutcome, SearchPhase, SearchState,
    };
    use knotra_vcs::model::status::VcsKind;

    let mut state = AppState::new(AppConfig::default());
    let mut search = SearchState::new(std::path::PathBuf::from("/tmp/knotra-demo"), 0);
    search.phase = SearchPhase::Done(SearchOutcome {
        already_added: vec![AlreadyAddedRow {
            relative_path: std::path::PathBuf::from("api"),
            kind: VcsKind::Git,
            name: "api".to_owned(),
        }],
        ..Default::default()
    });
    state.add_project_dialog = Some(crate::state::AddProjectDialog {
        step: AddProjectStep::Search(search),
        ..Default::default()
    });

    let element = view(&state).expect("the dialog is open, so its view must be Some");
    let mut ui = crate::tests::headless::simulator(element, iced::Size::new(900.0, 700.0));
    assert!(
        ui.find(state.t("plain.add_project.search.all_added"))
            .is_ok(),
        "the all-added reason, through the catalog, must be shown"
    );
    assert!(
        ui.find(state.t("plain.disabled.choose_one")).is_err(),
        "the generic choose-one reason must not also show"
    );
}

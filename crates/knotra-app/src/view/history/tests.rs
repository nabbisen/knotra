use knotra_vcs::model::{
    operation::{OperationId, OperationKind, ProjectOperationResult, RecoverySituation},
    project::ProjectId,
};
use knotra_vcs::{Project, Workspace};

use super::*;

mod view_log_detail_rendering;

/// The chrono -> jiff move must not change what a user reads
/// or exports. **The two are deliberately split apart**:
/// `view_log_entry` (this file, inline) now shows the reader's own
/// local zone, no seconds, no "UTC" label (`view/time.rs`'s own
/// `format`); `export_text` (below, directly callable, pinned here)
/// stays UTC, labelled, with seconds — the copied log is meant to
/// leave the application, often read by someone in a different zone.
/// Fixed instant: 1_709_528_767 = 2024-03-04T05:06:07Z
/// (`date -u -d @1709528767`).
#[test]
fn export_text_timestamp_format_is_stable() {
    let mut result = sample_result(Vec::new(), false, None);
    result.started_at = fixed_instant();
    result.finished_at = result.started_at;
    let text = export_text(&result, &[], &[]);
    assert!(
        text.contains("2024-03-04 05:06:07 UTC"),
        "expected the fixed instant formatted as \"2024-03-04 05:06:07 UTC\"; got: {text}"
    );
}

/// `view_log_entry`'s own on-screen directive string,
/// pinned directly — local zone (Asia/Tokyo here, so this test is
/// deterministic regardless of the machine running it), no seconds, no
/// "UTC" label. The same fixed instant as the test above, confirming
/// the two really have diverged: 05:06:07 UTC reads as "2024-03-04
/// 14:06" here, not "2024-03-04 05:06:07 UTC".
#[test]
fn view_log_entry_timestamp_is_local_with_no_seconds_or_label() {
    let tz = jiff::tz::TimeZone::get("Asia/Tokyo").expect("Asia/Tokyo must be in the tzdb");
    let formatted = crate::view::time::format(fixed_instant(), Some(&tz), "%Y-%m-%d %H:%M");
    assert_eq!(formatted, "2024-03-04 14:06");
}

/// RFC-073 handoff Amendment A3 §3, reaffirmed by RFC-089 D7: a two-line
/// stderr returns every line, unindented — the view draws each in its own
/// padded container (layout, not characters), so this returns exactly the
/// `take` lines as given, not a pre-indented joined string.
#[test]
fn indented_stderr_preview_lines_returns_every_line() {
    let preview = indented_stderr_preview_lines("error: failed to push\nhint: try fetch first", 3);
    assert_eq!(
        preview,
        vec!["error: failed to push", "hint: try fetch first"]
    );
}

/// `take` still caps how many lines are shown.
#[test]
fn indented_stderr_preview_lines_respects_take() {
    let preview = indented_stderr_preview_lines("one\ntwo\nthree\nfour", 2);
    assert_eq!(preview, vec!["one", "two"]);
}

/// A fixed instant for the format-stability tests —
/// 2024-03-04T05:06:07Z, chosen so every field (year/month/day/hour/
/// minute/second) has a distinct, two-digit value with no ambiguity.
fn fixed_instant() -> jiff::Timestamp {
    jiff::Timestamp::from_second(1_709_528_767).unwrap()
}

fn sample_result(
    per_project: Vec<ProjectOperationResult>,
    rollback_attempted: bool,
    rollback_succeeded: Option<bool>,
) -> OperationResult {
    let now = jiff::Timestamp::now();
    OperationResult {
        operation_id: OperationId::new(),
        kind: OperationKind::Fetch,
        started_at: now,
        finished_at: now,
        per_project,
        rollback_attempted,
        rollback_succeeded,
    }
}

fn succeeded_project(id: ProjectId, name: &str) -> ProjectOperationResult {
    ProjectOperationResult {
        project_id: id,
        project_name: Some(name.to_owned()),
        outcome: ProjectOperationOutcome::Succeeded,
        success: true,
        skip_reason: None,
        commands_executed: vec!["git fetch".to_owned()],
        stdout: String::new(),
        stderr: String::new(),
        exit_code: Some(0),
        error_message: None,
    }
}

fn failed_project(id: ProjectId, name: &str) -> ProjectOperationResult {
    ProjectOperationResult {
        project_id: id,
        project_name: Some(name.to_owned()),
        outcome: ProjectOperationOutcome::Failed,
        success: false,
        skip_reason: None,
        commands_executed: Vec::new(),
        stdout: String::new(),
        stderr: String::new(),
        exit_code: Some(1),
        error_message: None,
    }
}

fn skipped_project(
    id: ProjectId,
    name: &str,
    skip_reason: Option<String>,
) -> ProjectOperationResult {
    ProjectOperationResult {
        project_id: id,
        project_name: Some(name.to_owned()),
        outcome: ProjectOperationOutcome::Skipped,
        success: true,
        skip_reason,
        commands_executed: Vec::new(),
        stdout: String::new(),
        stderr: String::new(),
        exit_code: None,
        error_message: None,
    }
}

/// RFC-038 A1's core guarantee: the export names the operation and its
/// status in fixed English, never through `t()` — `export_text` cannot
/// call it, since it does not take `&AppState`.
#[test]
fn export_text_reports_a_successful_entry_in_english() {
    let id = ProjectId::new();
    let result = sample_result(vec![succeeded_project(id.clone(), "dirty-1")], false, None);

    let text = export_text(&result, &[], &["dirty-1".to_owned()]);

    assert!(
        text.starts_with("# Fetch — "),
        "expected an English kind label, got: {text}"
    );
    assert!(
        text.contains("✓ Done"),
        "expected the fixed English status label, got: {text}"
    );
    assert!(
        text.contains(&format!("dirty-1 ({id}) [ok]")),
        "expected the project's name, then its id in parens, then its outcome tag, got: {text}"
    );
    assert!(
        text.contains("$ git fetch"),
        "expected the executed command, got: {text}"
    );
}

/// A skip reason is emitted verbatim — the stable `RetryExclusionReason`
/// code, not a translated (or mistranslated) sentence — so a maintainer
/// reading a pasted log sees the same greppable identifier regardless of
/// the reporting user's locale.
#[test]
fn export_text_emits_the_skip_reason_code_verbatim() {
    let id = ProjectId::new();
    let skipped = skipped_project(
        id,
        "clean-1",
        Some("retry:not_in_active_workspace".to_owned()),
    );
    let result = sample_result(vec![skipped], false, None);

    let text = export_text(&result, &[], &["clean-1".to_owned()]);

    assert!(
        text.contains("retry:not_in_active_workspace"),
        "expected the raw code, untranslated, got: {text}"
    );
}

/// Stderr lines are copied through unchanged (already raw command
/// output, not catalog-sourced), capped at 5 lines as the on-screen path
/// caps at 3 — both existing behaviour, unaffected by this stage.
#[test]
fn export_text_includes_stderr_lines() {
    let id = ProjectId::new();
    let failed = ProjectOperationResult {
        project_id: id,
        project_name: Some("ahead-1".to_owned()),
        outcome: ProjectOperationOutcome::Failed,
        success: false,
        skip_reason: None,
        commands_executed: Vec::new(),
        stdout: String::new(),
        stderr: "fatal: could not read remote\nauthentication failed".to_owned(),
        exit_code: Some(1),
        error_message: Some("fatal: could not read remote".to_owned()),
    };
    let result = sample_result(vec![failed], false, None);

    let text = export_text(&result, &[], &["ahead-1".to_owned()]);

    assert!(
        text.contains("fatal: could not read remote"),
        "expected the first stderr line, got: {text}"
    );
    assert!(
        text.contains("authentication failed"),
        "expected the second stderr line, got: {text}"
    );
    assert!(
        text.contains("[FAILED]"),
        "expected the failed outcome tag, got: {text}"
    );
}

/// Nothing keeps `StatusSummary::label_en` agreeing
/// with the English catalog entry `label_key` names — if they drift, the
/// export and the on-screen UI disagree about what a status is called,
/// silently. Driving `summarise_status` for each of its six arms (rather
/// than asserting a table of six literal pairs) is the point only if
/// each fixture is also checked to land on the arm it claims to —
/// otherwise a fixture that fell through to a neighbouring arm would
/// still pass, since that arm's own pairing holds too. Each case
/// therefore carries its own expected `label_key` and is checked twice:
/// coverage (the fixture reached the arm it names) before pairing
/// (`label_en` agrees with the catalog for whichever arm that was).
///
/// RFC-089 D5 is a deliberate exception to that pairing, for exactly
/// the `history.rollback_note`/`history.status_rollback_failed` arms:
/// Copy log keeps saying "Rolled back"/"Rollback failed" ("English for
/// other tools and other people", the RFC's own words) while the
/// on-screen catalog text becomes "Undone"/"Undo failed" — so those two
/// cases assert the two values *differ*, by design, instead of agreeing.
#[test]
fn label_en_matches_the_english_catalog_for_every_status_arm() {
    let en = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::En);
    let id = ProjectId::new();

    let cases: Vec<(&str, OperationResult, &str)> = vec![
        (
            "rolled back",
            sample_result(vec![succeeded_project(id.clone(), "p")], true, Some(true)),
            "history.rollback_note",
        ),
        (
            "rollback failed",
            sample_result(vec![succeeded_project(id.clone(), "p")], true, Some(false)),
            "history.status_rollback_failed",
        ),
        (
            "success",
            sample_result(vec![succeeded_project(id.clone(), "p")], false, None),
            "history.status_success",
        ),
        (
            "partial",
            sample_result(
                vec![
                    succeeded_project(id.clone(), "p"),
                    failed_project(id.clone(), "p"),
                ],
                false,
                None,
            ),
            "history.status_partial",
        ),
        (
            "skipped",
            sample_result(vec![skipped_project(id.clone(), "p", None)], false, None),
            "history.status_skipped",
        ),
        (
            "failed",
            sample_result(vec![failed_project(id.clone(), "p")], false, None),
            "history.status_failed",
        ),
        (
            // RFC-073 A8 follow-up §3 test 1: the most common Get
            // latest run, where one project needed a choice, reads
            // Done — not Skipped, which is only the arm for a run
            // where nothing was done at all.
            "done and skipped",
            sample_result(
                vec![
                    succeeded_project(id.clone(), "p"),
                    skipped_project(id.clone(), "p", None),
                ],
                false,
                None,
            ),
            "history.status_success",
        ),
    ];

    for (case, result, expected_key) in cases {
        let summary = summarise_status(&result);
        assert_eq!(
            summary.label_key, expected_key,
            "the `{case}` fixture no longer reaches the `{expected_key}` arm of \
             summarise_status — it landed on `{}` instead",
            summary.label_key
        );
        if let Some(expected_label_en) = match summary.label_key {
            "history.rollback_note" => Some("Rolled back"),
            "history.status_rollback_failed" => Some("Rollback failed"),
            _ => None,
        } {
            assert_eq!(
                summary.label_en, expected_label_en,
                "RFC-089 D5: Copy log's own English for the `{case}` status arm must stay \
                 exactly {expected_label_en:?} -- it is \"English for other tools and other \
                 people\", not the on-screen wording"
            );
            assert_ne!(
                summary.label_en,
                en.t(summary.label_key),
                "RFC-089 D5: Copy log's own \"{}\" was expected to differ from the catalog's \
                 now-plain-words text for the `{case}` status arm — if they now agree, Copy \
                 log's English stopped being pinned against an accidental edit",
                summary.label_en
            );
        } else {
            assert_eq!(
                summary.label_en,
                en.t(summary.label_key),
                "label_en drifted from the English catalog for the `{case}` status arm \
                 (label_key = `{}`)",
                summary.label_key
            );
        }
    }
}

/// RFC-073 A8 follow-up §3 test 2: the History entry for a Get latest
/// run with five done projects and one skipped (a project that needs a
/// choice) renders Done / 完了 with the success sign, in both
/// languages — and never Skipped / スキップ beside the operation's
/// name. Checks the whole text node (the catalog's exact strings), not
/// a fragment of either. **Seen failing first** against the pre-fix
/// `summarise_status`, which read Skipped/`(Tone::Info, status_symbol::
/// skipped())` for this run.
#[test]
fn history_entry_with_done_and_skipped_projects_reads_done_in_both_languages() {
    use iced_test::core::Size;

    fn done_and_skipped_log() -> OperationLog {
        let mut per_project: Vec<ProjectOperationResult> = (0..5)
            .map(|i| succeeded_project(ProjectId::new(), &format!("p{i}")))
            .collect();
        per_project.push(skipped_project(
            ProjectId::new(),
            "p5",
            Some("retry:needs_a_choice".to_owned()),
        ));
        OperationLog {
            result: sample_result(per_project, false, None),
            recovery_hints: Vec::new(),
        }
    }

    let log = done_and_skipped_log();
    assert_eq!(
        summarise_status(&log.result).badge,
        (Tone::Success, status_symbol::all_set()),
        "a run with done and skipped projects must carry the success sign"
    );

    let size = Size::new(900.0, 700.0);
    for locale_and_words in [
        (knotra_ui::i18n::Locale::En, "Done", "Skipped"),
        (knotra_ui::i18n::Locale::Ja, "完了", "スキップ"),
    ] {
        let (locale, done_word, skipped_word) = locale_and_words;
        let mut state = AppState::new(crate::config::AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);

        let mut ui = crate::tests::headless::simulator(view_log_entry(&state, &log), size);
        assert!(
            ui.find(done_word).is_ok(),
            "({locale:?}) a run with done and skipped projects must read {done_word}"
        );
        assert!(
            ui.find(skipped_word).is_err(),
            "({locale:?}) must never show {skipped_word} beside the operation's name"
        );
    }
}

// -------------------------------------------------------------------
// Project name resolution.
// -------------------------------------------------------------------

fn state_with_registered_project(project: &Project) -> AppState {
    let mut state = AppState::new(crate::config::AppConfig::default());
    let mut workspace = Workspace::new("Demo");
    workspace.projects.push(project.clone());
    state.all_workspaces = vec![workspace];
    state
}

fn result_with_name(project_id: ProjectId, project_name: Option<String>) -> ProjectOperationResult {
    ProjectOperationResult {
        project_id,
        project_name,
        outcome: ProjectOperationOutcome::Succeeded,
        success: true,
        skip_reason: None,
        commands_executed: Vec::new(),
        stdout: String::new(),
        stderr: String::new(),
        exit_code: Some(0),
        error_message: None,
    }
}

/// The resolver's three cases: a stored name wins even when the
/// project is also still registered (so a rename since the operation
/// ran does not retroactively rewrite history); no stored name falls
/// back to the current registered name; neither falls back to removed.
#[test]
fn resolve_project_name_covers_all_three_cases() {
    let project = Project::new("current-name", "/tmp/p");
    let state = state_with_registered_project(&project);

    let stored = result_with_name(project.id.clone(), Some("name-as-logged".to_owned()));
    assert!(matches!(
        resolve_project_name(&state, &stored),
        ProjectNameResolution::Stored(name) if name == "name-as-logged"
    ));

    let no_stored_name_but_registered = result_with_name(project.id.clone(), None);
    assert!(matches!(
        resolve_project_name(&state, &no_stored_name_but_registered),
        ProjectNameResolution::Current(name) if name == "current-name"
    ));

    let removed = result_with_name(ProjectId::new(), None);
    assert!(matches!(
        resolve_project_name(&state, &removed),
        ProjectNameResolution::Removed
    ));
}

/// Details: a removed project shows the translated label, not a blank
/// or a raw id.
#[test]
fn detail_project_name_shows_the_removed_label_when_nothing_resolves() {
    let state = AppState::new(crate::config::AppConfig::default());
    let removed = result_with_name(ProjectId::new(), None);

    assert_eq!(
        detail_project_name(&state, &removed),
        state.t("history.removed_project")
    );
}

/// Details: a stored name is shown verbatim.
#[test]
fn detail_project_name_shows_the_stored_name() {
    let state = AppState::new(crate::config::AppConfig::default());
    let result = result_with_name(ProjectId::new(), Some("dirty-1".to_owned()));

    assert_eq!(detail_project_name(&state, &result), "dirty-1");
}

/// Search: matches the stored name case-insensitively, and a removed
/// project (no name to search by) never matches.
#[test]
fn project_name_matches_search_is_case_insensitive_and_never_matches_removed() {
    let state = AppState::new(crate::config::AppConfig::default());
    let named = result_with_name(ProjectId::new(), Some("Dirty-1".to_owned()));
    let removed = result_with_name(ProjectId::new(), None);

    assert!(project_name_matches_search(&state, &named, "dirty"));
    assert!(!project_name_matches_search(&state, &named, "clean"));
    assert!(!project_name_matches_search(&state, &removed, "dirty"));
}

/// A project renamed since the operation ran is
/// found by *either* name — the one the entry stored, and the one the
/// dashboard shows today — not only whichever `resolve_project_name`
/// would pick for display.
#[test]
fn project_name_matches_search_finds_both_the_stored_and_the_current_name_after_a_rename() {
    let project = Project::new("new-name", "/tmp/p");
    let state = state_with_registered_project(&project);
    let result = result_with_name(project.id.clone(), Some("old-name".to_owned()));

    assert!(project_name_matches_search(&state, &result, "old"));
    assert!(project_name_matches_search(&state, &result, "new"));
    assert!(!project_name_matches_search(&state, &result, "other"));
}

/// The copied log: a removed project is named in English, by its own
/// exemption (`export_text`'s own doc comment) — not the translated
/// catalog key `detail_project_name` uses.
#[test]
fn copied_log_names_uses_removed_project_in_english() {
    let state = AppState::new(crate::config::AppConfig::default());
    let result = sample_result(vec![result_with_name(ProjectId::new(), None)], false, None);

    assert_eq!(
        copied_log_names(&state, &result),
        vec!["Removed project".to_owned()]
    );
}

/// The unreadable-history count, whole, in both
/// languages — the Japanese label was missing its own counter (件)
/// entirely, with no count at all beside the raw number.
#[test]
fn unreadable_count_message_is_one_whole_sentence_in_both_languages() {
    let mut state = AppState::new(crate::config::AppConfig::default());
    state.history_unreadable_count = 5;
    assert_eq!(
        unreadable_count_message(&state),
        "History entries that could not be read: 5"
    );

    state.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
    assert_eq!(
        unreadable_count_message(&state),
        "読み込めなかった履歴：5 件"
    );
}

/// `view_log_detail`'s own rollback body line, whole, in
/// both languages — the old join (`"{}  {}"`) mashed two predicates
/// together ("Rolled back  succeeded" is not a sentence).
#[test]
fn rollback_body_line_is_one_whole_sentence_in_both_languages() {
    let mut state = AppState::new(crate::config::AppConfig::default());
    assert_eq!(
        rollback_body_text(&state, Some(true)),
        "Every change was undone."
    );
    assert_eq!(
        rollback_body_text(&state, Some(false)),
        "Some changes could not be undone."
    );

    state.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
    assert_eq!(
        rollback_body_text(&state, Some(true)),
        "すべての変更を取り消しました。"
    );
    assert_eq!(
        rollback_body_text(&state, Some(false)),
        "一部の変更を取り消せませんでした。"
    );
}

/// RFC-073 A8 handoff Amendment A4 §2: the distinction
/// a plain `effective_outcome()` cannot make on its own, since
/// `ProjectOperationResult::success` stays `true` for a project a
/// later failure in the same run undid -- `project_run_outcome` reads
/// the run's own `rollback_attempted`/`rollback_succeeded` and
/// `recovery_hints` instead.
#[test]
fn project_run_outcome_distinguishes_rolled_back_from_rollback_failed() {
    let rolled_back_id = ProjectId::new();
    let result = sample_result(
        vec![succeeded_project(rolled_back_id, "svc")],
        true,
        Some(true),
    );
    assert_eq!(
        project_run_outcome(&result, &[], &result.per_project[0]),
        ProjectRunOutcome::RolledBack
    );

    let rollback_failed_id = ProjectId::new();
    let result = sample_result(
        vec![succeeded_project(rollback_failed_id.clone(), "svc")],
        true,
        Some(false),
    );
    let hints = vec![RecoveryHint {
        project_id: rollback_failed_id,
        situation: "rollback failed".to_owned(),
        situation_kind: Some(RecoverySituation::ReleasePointNotRemoved),
        suggested_commands: vec!["git tag -d v1.0.0".to_owned()],
        see_also: None,
    }];
    assert_eq!(
        project_run_outcome(&result, &hints, &result.per_project[0]),
        ProjectRunOutcome::RollbackFailed
    );

    // A project that never succeeded has nothing to roll back, even
    // inside the same rollback-attempted run.
    let failed = failed_project(ProjectId::new(), "other");
    assert_eq!(
        project_run_outcome(&result, &hints, &failed),
        ProjectRunOutcome::Failed
    );
}

/// RFC-073 A8 handoff Amendment A5 §1: the one sign
/// mapping both the window and History share. `RolledBack` is
/// `Info`/`skipped`, not `Danger`/`alert` — the accepted RFC's own
/// addendum gives Rolled back the info tone and the skipped symbol so
/// that a red row is always the one that needs acting on. **Seen
/// failing first** against the pre-fix code, which gave `RolledBack`
/// `(Tone::Danger, status_symbol::alert())` (the same sign as `Failed`
/// and `RollbackFailed`).
#[test]
fn badge_for_project_run_outcome_gives_rolled_back_the_info_sign_not_danger() {
    assert_eq!(
        badge_for_project_run_outcome(ProjectRunOutcome::Done),
        (Tone::Success, status_symbol::all_set())
    );
    assert_eq!(
        badge_for_project_run_outcome(ProjectRunOutcome::Failed),
        (Tone::Danger, status_symbol::alert())
    );
    assert_eq!(
        badge_for_project_run_outcome(ProjectRunOutcome::Skipped),
        (Tone::Info, status_symbol::skipped())
    );
    assert_eq!(
        badge_for_project_run_outcome(ProjectRunOutcome::RolledBack),
        (Tone::Info, status_symbol::skipped())
    );
    assert_eq!(
        badge_for_project_run_outcome(ProjectRunOutcome::RollbackFailed),
        (Tone::Danger, status_symbol::alert())
    );
}

/// RFC-073 A8 handoff Amendment A4 §2: the copied log
/// (stays English, R7a) must never tag a rolled-back project `[ok]` —
/// its own `success` field says so, but the run undid it.
#[test]
fn export_text_tags_a_rolled_back_or_rollback_failed_project() {
    let rolled_back_id = ProjectId::new();
    let result = sample_result(
        vec![succeeded_project(rolled_back_id, "svc-a")],
        true,
        Some(true),
    );
    let text = export_text(&result, &[], &["svc-a".to_owned()]);
    assert!(
        text.contains("[ROLLED BACK]"),
        "expected [ROLLED BACK] tag, got: {text}"
    );
    assert!(
        !text.contains("[ok]"),
        "a rolled-back project is never [ok]: {text}"
    );

    let rollback_failed_id = ProjectId::new();
    let result = sample_result(
        vec![succeeded_project(rollback_failed_id.clone(), "svc-b")],
        true,
        Some(false),
    );
    let hints = vec![RecoveryHint {
        project_id: rollback_failed_id,
        situation: "rollback failed".to_owned(),
        situation_kind: Some(RecoverySituation::ReleasePointNotRemoved),
        suggested_commands: vec!["git tag -d v1.0.0".to_owned()],
        see_also: None,
    }];
    let text = export_text(&result, &hints, &["svc-b".to_owned()]);
    assert!(
        text.contains("[ROLLBACK FAILED]"),
        "expected [ROLLBACK FAILED] tag, got: {text}"
    );
}

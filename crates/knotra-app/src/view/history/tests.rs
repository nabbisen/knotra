use knotra_vcs::model::{
    operation::{OperationId, OperationKind, ProjectOperationResult, RecoverySituation},
    project::ProjectId,
};
use knotra_vcs::{Project, Workspace};

use super::*;

/// Task 113: the chrono -> jiff move must not change what a user reads
/// or exports. **Task 120 §1 split the two apart on purpose**:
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

/// Task 120 §1: `view_log_entry`'s own on-screen directive string,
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

/// RFC-073 handoff Amendment A3 §3: a two-line stderr — every line
/// gets the same four-space indent, not only the first.
#[test]
fn indented_stderr_preview_indents_every_line() {
    let preview = indented_stderr_preview("error: failed to push\nhint: try fetch first", 3);
    assert_eq!(
        preview,
        "    error: failed to push\n    hint: try fetch first"
    );
}

/// `take` still caps how many lines are shown, each one indented.
#[test]
fn indented_stderr_preview_respects_take() {
    let preview = indented_stderr_preview("one\ntwo\nthree\nfour", 2);
    assert_eq!(preview, "    one\n    two");
}

/// Task 113: a fixed instant for the format-stability tests —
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

/// Handoff 061/062: nothing keeps `StatusSummary::label_en` agreeing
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
        assert_eq!(
            summary.label_en,
            en.t(summary.label_key),
            "label_en drifted from the English catalog for the `{case}` status arm \
             (label_key = `{}`)",
            summary.label_key
        );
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
// Task 103: project name resolution.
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

/// Task 103 Amendment A1: a project renamed since the operation ran is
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

/// Task 144 §3: the unreadable-history count, whole, in both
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

/// Task 144 §3: `view_log_detail`'s own rollback body line, whole, in
/// both languages — the old join (`"{}  {}"`) mashed two predicates
/// together ("Rolled back  succeeded" is not a sentence).
#[test]
fn rollback_body_line_is_one_whole_sentence_in_both_languages() {
    let mut state = AppState::new(crate::config::AppConfig::default());
    assert_eq!(
        rollback_body_text(&state, Some(true)),
        "Rollback succeeded."
    );
    assert_eq!(rollback_body_text(&state, Some(false)), "Rollback failed.");

    state.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
    assert_eq!(
        rollback_body_text(&state, Some(true)),
        "ロールバックは成功しました。"
    );
    assert_eq!(
        rollback_body_text(&state, Some(false)),
        "ロールバックは失敗しました。"
    );
}

/// RFC-073 A8 handoff Amendment A4 §2 (Review 373 S2): the distinction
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

/// RFC-073 A8 handoff Amendment A5 §1 (Review 374 T1): the one sign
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

/// RFC-073 A8 handoff Amendment A4 §2 (Review 373 S2): the copied log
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

/// RFC-073 A8 handoff Amendment A4 §2 (test 3), written for real by
/// Amendment A5 §2 (Review 374 T2: this test was never actually
/// written — reverting `view_log_detail` to the old badge/no-word
/// rendering still passed all 626 tests). Renders `view_log_detail`
/// directly, in both languages, for a rolled-back run and for a
/// rollback-failed run: the outcome word shows on its own line below
/// the project's name, and for the rollback-failed run the recovery
/// command also shows. **Seen failing first** against the exact
/// mutation Review 374 used: the `match run_outcome { ... }` block that
/// pushes the word-below-name row reverted to doing nothing, and
/// `badge_for_project_run_outcome` reverted to
/// `badge_for_operation_outcome(pr.effective_outcome())`.
#[test]
fn view_log_detail_shows_the_rollback_word_and_command_in_both_languages() {
    use iced_test::core::Size;

    fn rolled_back_log() -> OperationLog {
        let id = ProjectId::new();
        let result = sample_result(
            vec![succeeded_project(id, "billing-service")],
            true,
            Some(true),
        );
        OperationLog {
            result,
            recovery_hints: vec![],
        }
    }

    fn rollback_failed_log() -> OperationLog {
        let id = ProjectId::new();
        let result = sample_result(
            vec![succeeded_project(id.clone(), "billing-service")],
            true,
            Some(false),
        );
        let hints = vec![RecoveryHint {
            project_id: id,
            situation: "rollback failed".to_owned(),
            situation_kind: Some(RecoverySituation::ReleasePointNotRemoved),
            suggested_commands: vec!["git tag -d v1.0.0".to_owned()],
            see_also: None,
        }];
        OperationLog {
            result,
            recovery_hints: hints,
        }
    }

    let size = Size::new(900.0, 700.0);

    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let mut state = AppState::new(crate::config::AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);

        let (rolled_back_word, rollback_failed_word) = match locale {
            knotra_ui::i18n::Locale::En => ("Rolled back", "Rollback failed"),
            knotra_ui::i18n::Locale::Ja => ("ロールバック済み", "ロールバック失敗"),
        };

        let rb_log = rolled_back_log();
        let mut ui = crate::tests::headless::simulator(view_log_detail(&state, &rb_log), size);
        assert!(
            ui.find("billing-service").is_ok(),
            "({locale:?}) the project's own name must be shown"
        );
        assert!(
            ui.find(rolled_back_word).is_ok(),
            "({locale:?}) the rollback word must show below the project's name"
        );

        let rbf_log = rollback_failed_log();
        let mut ui = crate::tests::headless::simulator(view_log_detail(&state, &rbf_log), size);
        assert!(
            ui.find(rollback_failed_word).is_ok(),
            "({locale:?}) the rollback-failed word must show"
        );
        assert!(
            ui.find("git tag -d v1.0.0").is_ok(),
            "({locale:?}) the recovery command must show for a rollback-failed run"
        );
    }
}

/// RFC-081 D3: no more un-attributed "Recovery steps" section below
/// every row — a project's own step sits under its own row, and
/// only under that project's row, never a different one's.
#[test]
fn a_project_s_step_sits_under_its_own_row_only_in_both_languages() {
    use iced_test::core::Size;

    let with_hint_id = ProjectId::new();
    let without_hint_id = ProjectId::new();
    let result = sample_result(
        vec![
            failed_project(with_hint_id.clone(), "billing-service"),
            succeeded_project(without_hint_id, "payments-service"),
        ],
        false,
        None,
    );
    let log = OperationLog {
        result,
        recovery_hints: vec![RecoveryHint {
            project_id: with_hint_id,
            // RFC-081 D5: a sentinel, deliberately different from
            // the catalog's own sentence for this situation — this
            // string must never appear on screen (`situation` is
            // Copy log only).
            situation: "SENTINEL-situation-never-drawn".to_owned(),
            situation_kind: Some(RecoverySituation::HistorySplit),
            suggested_commands: vec!["git merge origin/main".to_owned()],
            see_also: None,
        }],
    };

    let size = Size::new(900.0, 700.0);

    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let mut state = AppState::new(crate::config::AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        let old_header = match locale {
            knotra_ui::i18n::Locale::En => "Recovery steps",
            knotra_ui::i18n::Locale::Ja => "回復手順",
        };
        let step_sentence = format!("  {}", state.t("plain.recovery.history_split"));

        let mut ui = crate::tests::headless::simulator(view_log_detail(&state, &log), size);
        assert!(
            ui.find(old_header).is_err(),
            "({locale:?}) the old un-attributed \"Recovery steps\" heading must be gone"
        );
        assert!(
            ui.find("SENTINEL-situation-never-drawn").is_err(),
            "({locale:?}) the raw `situation` string must never be drawn on screen"
        );
        assert!(
            ui.find(step_sentence.as_str()).is_ok(),
            "({locale:?}) the step's own sentence, through the catalog, must still show, \
             under its project"
        );
        assert!(
            ui.find("git merge origin/main").is_ok(),
            "({locale:?}) the step's own command must still show, under its project"
        );
    }
}

/// RFC-081 Amendment A3 §1 (Review 386 F1): the step sits right under
/// its project — before the commands run and the tool's own message,
/// not after them. For an entry with two failed projects, each
/// project's step sentence comes after its own name and before the
/// next project's name, and before its own commands run.
#[test]
fn a_project_s_step_comes_right_after_its_name_and_before_its_own_commands_run_in_both_languages() {
    use iced_test::core::Size;

    fn failed_project_with_commands(id: ProjectId, name: &str) -> ProjectOperationResult {
        ProjectOperationResult {
            commands_executed: vec!["git fetch".to_owned()],
            stderr: "fatal: a tool message".to_owned(),
            ..failed_project(id, name)
        }
    }

    let first_id = ProjectId::new();
    let second_id = ProjectId::new();
    let result = sample_result(
        vec![
            failed_project_with_commands(first_id.clone(), "billing-service"),
            failed_project_with_commands(second_id.clone(), "payments-service"),
        ],
        false,
        None,
    );
    let log = OperationLog {
        result,
        recovery_hints: vec![
            RecoveryHint {
                project_id: first_id,
                situation: "unused".to_owned(),
                situation_kind: Some(RecoverySituation::HistorySplit),
                suggested_commands: vec!["git merge origin/main".to_owned()],
                see_also: None,
            },
            RecoveryHint {
                project_id: second_id,
                situation: "unused".to_owned(),
                situation_kind: Some(RecoverySituation::SwitchFailed),
                suggested_commands: vec![],
                see_also: None,
            },
        ],
    };

    let size = Size::new(900.0, 900.0);

    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let mut state = AppState::new(crate::config::AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);

        let mut ui = crate::tests::headless::simulator(view_log_detail(&state, &log), size);

        let first_name_y = ui
            .find("billing-service")
            .unwrap_or_else(|e| panic!("({locale:?}) first project name must be found: {e}"))
            .bounds()
            .y;
        let first_step_sentence = format!("  {}", state.t("plain.recovery.history_split"));
        let first_step_y = ui
            .find(first_step_sentence.as_str())
            .unwrap_or_else(|e| panic!("({locale:?}) first project's step must be found: {e}"))
            .bounds()
            .y;
        let first_commands_header_y = ui
            .find(state.t("history.commands_header"))
            .unwrap_or_else(|e| panic!("({locale:?}) a commands-run header must be found: {e}"))
            .bounds()
            .y;
        let second_name_y = ui
            .find("payments-service")
            .unwrap_or_else(|e| panic!("({locale:?}) second project name must be found: {e}"))
            .bounds()
            .y;

        assert!(
            first_name_y < first_step_y,
            "({locale:?}) the step must come after the project's own name: \
             name_y={first_name_y}, step_y={first_step_y}"
        );
        assert!(
            first_step_y < first_commands_header_y,
            "({locale:?}) the step must come before the commands run: \
             step_y={first_step_y}, commands_y={first_commands_header_y}"
        );
        assert!(
            first_commands_header_y < second_name_y,
            "({locale:?}) the first project's own commands run must come before the next \
             project's name: commands_y={first_commands_header_y}, \
             second_name_y={second_name_y}"
        );
    }
}

/// RFC-080 D3: History's own Copy copies exactly the command it
/// shows, in both languages.
#[test]
fn detail_copy_copies_exactly_the_shown_command_in_both_languages() {
    use iced_test::core::Size;

    fn rollback_failed_log() -> OperationLog {
        let id = ProjectId::new();
        let result = sample_result(
            vec![succeeded_project(id.clone(), "billing-service")],
            true,
            Some(false),
        );
        let hints = vec![RecoveryHint {
            project_id: id,
            situation: "rollback failed".to_owned(),
            situation_kind: Some(RecoverySituation::ReleasePointNotRemoved),
            suggested_commands: vec!["git tag -d v1.0.0".to_owned()],
            see_also: None,
        }];
        OperationLog {
            result,
            recovery_hints: hints,
        }
    }

    let size = Size::new(900.0, 700.0);
    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let mut state = AppState::new(crate::config::AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        let copy_label = state.t("plain.resolve.copy_command").to_owned();

        let log = rollback_failed_log();
        let mut ui = crate::tests::headless::simulator(view_log_detail(&state, &log), size);
        assert!(
            ui.find("git tag -d v1.0.0").is_ok(),
            "({locale:?}) the command must be shown before it can be copied"
        );
        ui.click(copy_label.as_str())
            .unwrap_or_else(|e| panic!("({locale:?}) Copy must be clickable: {e}"));
        let messages: Vec<Message> = ui.into_messages().collect();
        assert_eq!(
            messages.len(),
            1,
            "({locale:?}) Copy must publish exactly one message"
        );
        match &messages[0] {
            Message::CopyCommand(copied) => assert_eq!(
                copied, "git tag -d v1.0.0",
                "({locale:?}) Copy must publish exactly the shown command text"
            ),
            other => panic!("({locale:?}) expected Message::CopyCommand, got {other:?}"),
        }
    }
}

/// RFC-080's own "what stays as it is" clause: a History entry saved
/// before this RFC carries the old `cd "<path>" && <command>` text
/// verbatim — that text is never rewritten. This entry must still
/// display its original text correctly, with its own working Copy
/// beside it (copying that same old text, unchanged — Copy does not
/// know or care whether a command predates RFC-080).
#[test]
fn an_old_pre_rfc_080_entry_still_displays_and_copies_its_saved_text() {
    use iced_test::core::Size;

    let old_command = "cd \"/home/user/My Project\" && git tag -d v1.0.0".to_owned();
    let id = ProjectId::new();
    let result = sample_result(
        vec![succeeded_project(id.clone(), "billing-service")],
        true,
        Some(false),
    );
    let hints = vec![RecoveryHint {
        project_id: id,
        situation: "rollback failed".to_owned(),
        situation_kind: Some(RecoverySituation::ReleasePointNotRemoved),
        suggested_commands: vec![old_command.clone()],
        see_also: None,
    }];
    let log = OperationLog {
        result,
        recovery_hints: hints,
    };

    let state = AppState::new(crate::config::AppConfig::default());
    let copy_label = state.t("plain.resolve.copy_command").to_owned();
    let mut ui =
        crate::tests::headless::simulator(view_log_detail(&state, &log), Size::new(900.0, 700.0));
    assert!(
        ui.find(old_command.as_str()).is_ok(),
        "an old entry's saved command text must still display correctly, unrewritten"
    );
    ui.click(copy_label.as_str())
        .unwrap_or_else(|e| panic!("its own Copy must still be clickable: {e}"));
    let messages: Vec<Message> = ui.into_messages().collect();
    assert_eq!(messages.len(), 1, "Copy must publish exactly one message");
    match &messages[0] {
        Message::CopyCommand(copied) => assert_eq!(
            copied, &old_command,
            "Copy must publish exactly the old saved text, unchanged"
        ),
        other => panic!("expected Message::CopyCommand, got {other:?}"),
    }
}

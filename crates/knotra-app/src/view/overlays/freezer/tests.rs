use super::{blocker_message, impact_depended_on_by_line, tag_modal};
use crate::config::AppConfig;
use crate::state::AppState;
use knotra_vcs::model::operation::{FreezeBlocker, FreezeOutcome};
use knotra_vcs::{
    ConflictStatus, Project, ProjectId, ProjectStatus, RemoteStatus, RepositoryIdentity, VcsKind,
    WorkingTreeStatus, Workspace, WorkspaceStatus,
};

/// A state holding one project of the given VCS kind, with no other
/// status fields relevant to `blocker_message`'s own lookup.
fn state_with_one_project(vcs_kind: VcsKind) -> (AppState, ProjectId) {
    let mut state = AppState::new(AppConfig::default());
    let project = Project::new("svc", "/tmp");
    let id = project.id.clone();
    state.workspace = Some(Workspace {
        projects: vec![project],
        ..Workspace::new("Main")
    });
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![ProjectStatus {
            project_id: id.clone(),
            identity: RepositoryIdentity {
                path: "/tmp".into(),
                vcs_kind,
            },
            context: None,
            remote: RemoteStatus {
                ahead: 0,
                behind: 0,
                upstream: None,
            },
            working_tree: WorkingTreeStatus {
                uncommitted_count: 0,
                untracked_count: 0,
            },
            conflict: ConflictStatus {
                has_conflict: false,
                conflict_count: None,
                detection_unavailable: false,
            },
            refreshed_at: jiff::Timestamp::now(),
            read_error: None,
        }],
        last_refresh: None,
    });
    (state, id)
}

/// RFC-081 D4: the name field shows exactly one sentence per rule
/// broken — the first one, through `NameProblem::message_key` — in
/// both languages. `name_invalid` covers both the empty-name and the
/// bad-character cases (D4's own order), so only one of the two is
/// checked here; the field shows nothing at all for an empty name
/// (no error until the user has typed), so a space is used instead.
#[test]
fn name_field_shows_one_sentence_per_rule_in_both_languages() {
    use iced_test::core::Size;

    let cases: &[(&str, &str)] = &[
        ("v1 2", "plain.release.name_invalid"),
        (".v1", "plain.release.name_edges"),
        ("a..b", "plain.release.name_double_dot"),
        ("a.lock", "plain.release.name_lock"),
    ];

    let size = Size::new(1100.0, 900.0);
    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        for &(name, key) in cases {
            let mut state = AppState::new(AppConfig::default());
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            state.freezer.freeze_name = name.to_owned();

            let ui_text = state.t(key).to_owned();
            let mut ui = crate::tests::headless::simulator(tag_modal(&state), size);
            assert!(
                ui.find(ui_text.as_str()).is_ok(),
                "({locale:?}) name {name:?} must show {key:?}'s own sentence"
            );
        }
    }
}

/// RFC-081 Amendment A3 §3/A4 (Review 386 F3): the disabled "Run the
/// ready check" button's own reason distinguishes an empty name from
/// one that was typed but breaks a rule — `name_required` only while
/// the field holds nothing, `name_fix` once it holds a broken name.
#[test]
fn ready_check_reason_is_name_fix_for_a_broken_name_and_name_required_only_while_empty_in_both_languages()
 {
    use iced_test::core::Size;

    let size = Size::new(1100.0, 900.0);
    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        let name_required = state.t("plain.release.name_required").to_owned();
        let name_fix = state.t("plain.release.name_fix").to_owned();
        let name_double_dot = state.t("plain.release.name_double_dot").to_owned();

        // Empty name: name_required, never name_fix.
        state.freezer.freeze_name = String::new();
        {
            let mut ui = crate::tests::headless::simulator(tag_modal(&state), size);
            assert!(
                ui.find(name_required.as_str()).is_ok(),
                "({locale:?}) an empty name must show name_required as the button's reason"
            );
            assert!(
                ui.find(name_fix.as_str()).is_err(),
                "({locale:?}) an empty name must never show name_fix"
            );
        }

        // A name typed but broken (two dots in a row): the field
        // shows name_double_dot, the button's reason is name_fix —
        // never name_required, since the field now holds text.
        state.freezer.freeze_name = "v1..2".to_owned();
        {
            let mut ui = crate::tests::headless::simulator(tag_modal(&state), size);
            assert!(
                ui.find(name_double_dot.as_str()).is_ok(),
                "({locale:?}) \"v1..2\" must show the field's own name_double_dot sentence"
            );
            assert!(
                ui.find(name_fix.as_str()).is_ok(),
                "({locale:?}) \"v1..2\" must show name_fix as the button's reason"
            );
            assert!(
                ui.find(name_required.as_str()).is_err(),
                "({locale:?}) name_required must never show once the field holds text"
            );
        }
    }
}

/// RFC-073 A8 handoff Amendment A1 §1: one test per row of the release
/// blocker table, in both languages — the Git and jj rows for
/// `UncommittedChanges` must differ (Jujutsu's own release point is a
/// bookmark on the working-copy commit, which *does* include
/// uncommitted changes, so its text never says "would not include
/// them").
#[test]
fn blocker_message_matches_the_table_in_both_languages_git_and_jj_differ() {
    let (en_git, git_id) = state_with_one_project(VcsKind::Git);
    let (en_jj, jj_id) = state_with_one_project(VcsKind::Jujutsu);
    let mut ja_git = AppState::new(AppConfig::default());
    ja_git.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
    ja_git.workspace_status = en_git.workspace_status.clone();
    ja_git.workspace = en_git.workspace.clone();
    let mut ja_jj = AppState::new(AppConfig::default());
    ja_jj.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
    ja_jj.workspace_status = en_jj.workspace_status.clone();
    ja_jj.workspace = en_jj.workspace.clone();

    assert_eq!(
        blocker_message(&en_git, &FreezeBlocker::UnresolvedConflict, &git_id),
        "Needs a choice: some files are not settled. Use Resolve on the dashboard."
    );
    assert_eq!(
        blocker_message(&ja_git, &FreezeBlocker::UnresolvedConflict, &git_id),
        "選択が必要：未解決のファイルがあります。ダッシュボードの「解決」で選んでください。"
    );

    assert_eq!(
        blocker_message(&en_git, &FreezeBlocker::ReadyToFinish, &git_id),
        "Ready to finish: one step is left. Resolve on the dashboard shows how."
    );
    assert_eq!(
        blocker_message(&ja_git, &FreezeBlocker::ReadyToFinish, &git_id),
        "完了待ち：最後の手順が残っています。ダッシュボードの「解決」で確認できます。"
    );

    let en_git_uncommitted = blocker_message(&en_git, &FreezeBlocker::UncommittedChanges, &git_id);
    let en_jj_uncommitted = blocker_message(&en_jj, &FreezeBlocker::UncommittedChanges, &jj_id);
    assert_eq!(
        en_git_uncommitted,
        "Uncommitted changes: the release point would not include them. Commit them first."
    );
    assert_eq!(en_jj_uncommitted, "Uncommitted changes: commit them first.");
    assert_ne!(en_git_uncommitted, en_jj_uncommitted);

    let ja_git_uncommitted = blocker_message(&ja_git, &FreezeBlocker::UncommittedChanges, &git_id);
    let ja_jj_uncommitted = blocker_message(&ja_jj, &FreezeBlocker::UncommittedChanges, &jj_id);
    assert_eq!(
        ja_git_uncommitted,
        "未コミットの変更があります。このままではリリースポイントに含まれません。先にコミットしてください。"
    );
    assert_eq!(
        ja_jj_uncommitted,
        "未コミットの変更があります。先にコミットしてください。"
    );
    assert_ne!(ja_git_uncommitted, ja_jj_uncommitted);
}

/// RFC-081 D6: `fix_some` now names the exact count, matching
/// `fix_one`'s own "Fix 1 item before saving." — two blocked entries,
/// in both languages.
#[test]
fn fix_some_names_the_blocked_count_in_both_languages() {
    use iced_test::core::Size;
    use knotra_vcs::model::operation::{FreezeValidation, FreezeValidationEntry};

    fn validation_ready_with_two_blocked(locale: knotra_ui::i18n::Locale) -> AppState {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        state.freezer.phase =
            crate::state::freezer::FreezerPhase::ValidationReady(FreezeValidation {
                freeze_name: "v1.0.0".to_owned(),
                entries: vec![
                    FreezeValidationEntry {
                        project_id: ProjectId::new(),
                        project_name: "first-project".to_owned(),
                        notes: vec![],
                        blockers: vec![FreezeBlocker::UncommittedChanges],
                    },
                    FreezeValidationEntry {
                        project_id: ProjectId::new(),
                        project_name: "second-project".to_owned(),
                        notes: vec![],
                        blockers: vec![FreezeBlocker::UncommittedChanges],
                    },
                ],
            });
        state
    }

    let size = Size::new(1100.0, 900.0);
    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let state = validation_ready_with_two_blocked(locale);
        let expected = crate::placeholders::fill(state.t("plain.release.fix_some"), &[("n", "2")]);
        let mut ui = crate::tests::headless::simulator(tag_modal(&state), size);
        assert!(
            ui.find(expected.as_str()).is_ok(),
            "({locale:?}) the disabled Save reason must name the blocked count"
        );
    }
}

/// Task 145 §4: `impact_depended_on_by_line`'s own separator is the
/// catalog's, not a literal `", "` -- "依存元: a、b" in Japanese, with
/// one dependent project and with two.
#[test]
fn impact_depended_on_by_line_joins_with_the_catalogs_own_separator_in_both_languages() {
    let en = AppState::new(AppConfig::default());
    let mut ja = AppState::new(AppConfig::default());
    ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);

    let one = vec!["billing-service".to_owned()];
    let two = vec!["billing-service".to_owned(), "payments".to_owned()];

    assert_eq!(
        impact_depended_on_by_line(&en, &one),
        "Depended on by: billing-service"
    );
    assert_eq!(
        impact_depended_on_by_line(&en, &two),
        "Depended on by: billing-service, payments"
    );
    assert_eq!(
        impact_depended_on_by_line(&ja, &one),
        "依存元: billing-service"
    );
    assert_eq!(
        impact_depended_on_by_line(&ja, &two),
        "依存元: billing-service、payments"
    );
}

/// RFC-073 A8 handoff Amendment A4 §2 (Review 373 S2): renders
/// `tag_modal`'s own result rows, in both languages, for a rolled-back
/// run and a rollback-failed run, and asserts "Done"/"完了" never
/// appears for the undone project, the right word does, the step's
/// own catalog sentence is always visible, the tool's own reason
/// (Amendment A2 §3) only is once "Show details" is open, and the
/// rolled-back-failed project's recovery command is always visible.
#[test]
fn release_rows_never_call_a_rolled_back_project_done_in_both_languages() {
    use iced_test::core::Size;
    use knotra_vcs::model::operation::{
        FreezeProjectResult, FreezeResult, RecoveryHint, RecoverySituation,
    };

    fn rolled_back_state(locale: knotra_ui::i18n::Locale) -> AppState {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        // RFC-081 Amendment A2 §3: the step is always shown
        // regardless; left false here to prove the tool's own
        // reason is not — it is evidence, behind this toggle.
        state.show_op_details = false;
        let second_id = ProjectId::new();
        state.freezer.phase = crate::state::freezer::FreezerPhase::Done(FreezeResult {
            freeze_name: "v1.0.0".to_owned(),
            project_results: vec![
                FreezeProjectResult {
                    project_id: ProjectId::new(),
                    project_name: "first-project".to_owned(),
                    success: true,
                    commands_executed: vec!["git tag v1.0.0".to_owned()],
                    stdout: String::new(),
                    stderr: String::new(),
                    rollback_attempted: true,
                    rollback_succeeded: Some(true),
                    recovery_hint: None,
                    error_message: None,
                },
                FreezeProjectResult {
                    project_id: second_id.clone(),
                    project_name: "second-project".to_owned(),
                    success: false,
                    commands_executed: vec![],
                    stdout: String::new(),
                    stderr: "fatal: could not create tag\n".to_owned(),
                    rollback_attempted: false,
                    rollback_succeeded: None,
                    // Amendment A2 §2's own fallback: a real run
                    // never reaches this row without one.
                    recovery_hint: Some(RecoveryHint {
                        project_id: second_id,
                        situation: "could not save a release point for this project".to_owned(),
                        situation_kind: Some(RecoverySituation::ReleasePointNotSaved),
                        suggested_commands: vec![],
                        see_also: None,
                    }),
                    error_message: None,
                },
            ],
            outcome: FreezeOutcome::RolledBack,
        });
        state
    }

    fn rollback_failed_state(locale: knotra_ui::i18n::Locale) -> AppState {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        // RFC-081 D3: a failed project's reason and step are
        // always shown now, never gated behind Show details —
        // left false here on purpose to prove that.
        state.show_op_details = false;
        let first_id = ProjectId::new();
        state.freezer.phase = crate::state::freezer::FreezerPhase::Done(FreezeResult {
            freeze_name: "v1.0.0".to_owned(),
            project_results: vec![
                FreezeProjectResult {
                    project_id: first_id.clone(),
                    project_name: "first-project".to_owned(),
                    success: true,
                    commands_executed: vec!["git tag v1.0.0".to_owned()],
                    stdout: String::new(),
                    stderr: String::new(),
                    rollback_attempted: true,
                    rollback_succeeded: Some(false),
                    recovery_hint: Some(RecoveryHint {
                        project_id: first_id,
                        situation: "rollback failed".to_owned(),
                        situation_kind: Some(RecoverySituation::ReleasePointNotRemoved),
                        suggested_commands: vec!["git tag -d v1.0.0".to_owned()],
                        see_also: None,
                    }),
                    error_message: None,
                },
                FreezeProjectResult {
                    project_id: ProjectId::new(),
                    project_name: "second-project".to_owned(),
                    success: false,
                    commands_executed: vec![],
                    stdout: String::new(),
                    stderr: "fatal: no repository\n".to_owned(),
                    rollback_attempted: false,
                    rollback_succeeded: None,
                    recovery_hint: None,
                    error_message: None,
                },
            ],
            outcome: FreezeOutcome::RollbackFailed,
        });
        state
    }

    let size = Size::new(1100.0, 900.0);

    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let (done_word, failed_word, rolled_back_word, rollback_failed_word) = match locale {
            knotra_ui::i18n::Locale::En => ("Done", "Failed", "Rolled back", "Rollback failed"),
            knotra_ui::i18n::Locale::Ja => ("完了", "失敗", "ロールバック済み", "ロールバック失敗"),
        };

        let rb = rolled_back_state(locale);
        let mut ui = crate::tests::headless::simulator(tag_modal(&rb), size);
        assert!(
            ui.find(done_word).is_err(),
            "({locale:?}) a rolled-back project must never be drawn {done_word:?}"
        );
        assert!(
            ui.find(rolled_back_word).is_ok(),
            "({locale:?}) the rolled-back project's row must show {rolled_back_word:?}"
        );
        assert!(
            ui.find(failed_word).is_ok(),
            "({locale:?}) the failed project's row must show {failed_word:?}"
        );
        // RFC-081 Amendment A2 §3 (Review 385 F2): the tool's own
        // reason is evidence, drawn only while "Show details" is
        // open — with details closed, as here, it must not be on
        // screen; the step's own catalog sentence is, instead.
        assert!(
            ui.find("fatal: could not create tag").is_err(),
            "({locale:?}) the failed project's own reason must not be visible with \
             details closed"
        );
        assert!(
            ui.find(rb.t("plain.recovery.release_point_not_saved"))
                .is_ok(),
            "({locale:?}) the failed project's own step, through the catalog, must always \
             be visible"
        );
        // RFC-081 D6: `outcome_undone_hint` names "Failed" rather than
        // pointing at "highlighted" rows.
        assert!(
            ui.find(rb.t("plain.release.outcome_undone_hint")).is_ok(),
            "({locale:?}) the rolled-back outcome's own hint, through the catalog, must be \
             visible"
        );

        // With details open, the reason appears too — after the step.
        let mut open_rb = rolled_back_state(locale);
        open_rb.show_op_details = true;
        let mut ui = crate::tests::headless::simulator(tag_modal(&open_rb), size);
        assert!(
            ui.find("fatal: could not create tag").is_ok(),
            "({locale:?}) the reason must appear once details are open"
        );

        let rbf = rollback_failed_state(locale);
        let mut ui = crate::tests::headless::simulator(tag_modal(&rbf), size);
        assert!(
            ui.find(done_word).is_err(),
            "({locale:?}) a rollback-failed project must never be drawn {done_word:?}"
        );
        assert!(
            ui.find(rollback_failed_word).is_ok(),
            "({locale:?}) the rollback-failed project's row must show {rollback_failed_word:?}"
        );
        assert!(
            ui.find("git tag -d v1.0.0").is_ok(),
            "({locale:?}) the recovery command must always be visible"
        );
        // RFC-081 D6: `outcome_partial`/`outcome_partial_hint` say
        // what to do with the command under each project, not point
        // at "highlighted items" or a vanished "Show details".
        assert!(
            ui.find(rbf.t("plain.release.outcome_partial")).is_ok(),
            "({locale:?}) the rollback-failed outcome's own title, through the catalog, \
             must be visible"
        );
        assert!(
            ui.find(rbf.t("plain.release.outcome_partial_hint")).is_ok(),
            "({locale:?}) the rollback-failed outcome's own hint, through the catalog, must \
             be visible"
        );
    }
}

/// RFC-080 D3: the command shown and the command copied are the exact
/// same text — pressing Copy publishes `Message::CopyCommand` with
/// exactly what `ui.find` found on screen, in both languages.
#[test]
fn result_row_copy_copies_exactly_the_shown_command_in_both_languages() {
    use crate::message::Message;
    use iced_test::core::Size;
    use knotra_vcs::model::operation::{
        FreezeProjectResult, FreezeResult, RecoveryHint, RecoverySituation,
    };

    fn rollback_failed_state(locale: knotra_ui::i18n::Locale) -> AppState {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        // RFC-081 D3: a failed project's reason and step are
        // always shown now, never gated behind Show details —
        // left false here on purpose to prove that.
        state.show_op_details = false;
        let project_id = ProjectId::new();
        state.freezer.phase = crate::state::freezer::FreezerPhase::Done(FreezeResult {
            freeze_name: "v1.0.0".to_owned(),
            project_results: vec![FreezeProjectResult {
                project_id: project_id.clone(),
                project_name: "first-project".to_owned(),
                success: true,
                commands_executed: vec!["git tag v1.0.0".to_owned()],
                stdout: String::new(),
                stderr: String::new(),
                rollback_attempted: true,
                rollback_succeeded: Some(false),
                recovery_hint: Some(RecoveryHint {
                    project_id,
                    // RFC-081 D5: a sentinel, deliberately different
                    // from the catalog's own sentence for this
                    // situation — this string must never appear on
                    // screen (`situation` is Copy log only).
                    situation: "SENTINEL-situation-never-drawn".to_owned(),
                    situation_kind: Some(RecoverySituation::ReleasePointNotRemoved),
                    suggested_commands: vec!["git tag -d v1.0.0".to_owned()],
                    see_also: None,
                }),
                error_message: None,
            }],
            outcome: FreezeOutcome::RollbackFailed,
        });
        state
    }

    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let rbf = rollback_failed_state(locale);
        let copy_label = rbf.t("plain.resolve.copy_command").to_owned();
        let size = Size::new(1100.0, 900.0);
        let mut ui = crate::tests::headless::simulator(tag_modal(&rbf), size);

        assert!(
            ui.find(rbf.t("plain.recovery.release_point_not_removed"))
                .is_ok(),
            "({locale:?}) the step's own sentence, through the catalog, must always be \
             visible"
        );
        assert!(
            ui.find("SENTINEL-situation-never-drawn").is_err(),
            "({locale:?}) the raw `situation` string must never be drawn on screen"
        );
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

        // RFC-081 D3: unlike Get latest's and Change work area's
        // own result rows, this window never showed a project's raw
        // `commands_executed` list in `FreezerPhase::Done` at all
        // (confirmed by grep before removing "Show details" from
        // this branch's footer) — there is no deeper "tool's
        // message" here left to reveal with details open, so there
        // is nothing more to check with it open that isn't already
        // covered above with it closed.
    }
}

/// RFC-081 Amendment A2 §3: a sentinel `error_message` (`stderr`
/// deliberately empty, forcing `reason_line`'s own fallback path)
/// must not be on screen with details closed, and must appear once
/// they are open — the step itself (through the catalog) is visible
/// either way.
#[test]
fn a_sentinel_error_message_is_hidden_until_details_are_open_in_both_languages() {
    use iced_test::core::Size;
    use knotra_vcs::model::operation::{
        FreezeProjectResult, FreezeResult, RecoveryHint, RecoverySituation,
    };

    const SENTINEL: &str = "SENTINEL-error-message-never-shown-with-details-closed";

    fn state_with_details(locale: knotra_ui::i18n::Locale, show_op_details: bool) -> AppState {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        state.show_op_details = show_op_details;
        let project_id = ProjectId::new();
        state.freezer.phase = crate::state::freezer::FreezerPhase::Done(FreezeResult {
            freeze_name: "v1.0.0".to_owned(),
            project_results: vec![FreezeProjectResult {
                project_id: project_id.clone(),
                project_name: "billing-service".to_owned(),
                success: false,
                commands_executed: vec![],
                stdout: String::new(),
                stderr: String::new(),
                rollback_attempted: false,
                rollback_succeeded: None,
                recovery_hint: Some(RecoveryHint {
                    project_id,
                    situation: "unused".to_owned(),
                    situation_kind: Some(RecoverySituation::ReleasePointNotSaved),
                    suggested_commands: vec![],
                    see_also: None,
                }),
                error_message: Some(SENTINEL.to_owned()),
            }],
            outcome: FreezeOutcome::RolledBack,
        });
        state
    }

    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let closed = state_with_details(locale, false);
        let size = Size::new(1100.0, 900.0);
        let mut ui = crate::tests::headless::simulator(tag_modal(&closed), size);
        assert!(
            ui.find(closed.t("plain.recovery.release_point_not_saved"))
                .is_ok(),
            "({locale:?}) the step must be visible with details closed"
        );
        assert!(
            ui.find(SENTINEL).is_err(),
            "({locale:?}) the sentinel error_message must not be on screen with details \
             closed"
        );

        let open = state_with_details(locale, true);
        let mut ui = crate::tests::headless::simulator(tag_modal(&open), size);
        assert!(
            ui.find(SENTINEL).is_ok(),
            "({locale:?}) the sentinel error_message must appear once details are open"
        );
    }
}

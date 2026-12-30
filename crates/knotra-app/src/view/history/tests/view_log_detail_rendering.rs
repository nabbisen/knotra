use super::super::*;
use super::{failed_project, sample_result, succeeded_project};
use knotra_vcs::model::{operation::RecoverySituation, project::ProjectId};

/// RFC-073 A8 handoff Amendment A4 §2 (test 3), written for real by
/// Amendment A5 §2 (this test was never actually
/// written — reverting `view_log_detail` to the old badge/no-word
/// rendering still passed all 626 tests). Renders `view_log_detail`
/// directly, in both languages, for a rolled-back run and for a
/// rollback-failed run: the outcome word shows on its own line below
/// the project's name, and for the rollback-failed run the recovery
/// command also shows. **Seen failing first** against the exact
/// mutation used: the `match run_outcome { ... }` block that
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

        // RFC-089 D5: "Undone" / "Undo failed" — plain words, not
        // "Rollback".
        let (rolled_back_word, rollback_failed_word) = match locale {
            knotra_ui::i18n::Locale::En => ("Undone", "Undo failed"),
            knotra_ui::i18n::Locale::Ja => ("取り消し済み", "取り消し失敗"),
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

/// RFC-081 Amendment A3 §1: the step sits right under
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

use super::*;
use crate::config::AppConfig;

fn sample_project() -> Project {
    Project::new("sample", "/does/not/matter")
}

/// RFC-081 D5: uncommitted changes that appeared after the plan get
/// their own specific guidance — no command, matching Decision 4's
/// "never suggest a stash" rule for Change work area.
#[test]
fn a_dirty_block_gets_the_specific_situation_with_no_command() {
    let hint = blocked_context_switch_hint(&sample_project(), "plain.switch.reason_dirty");
    assert_eq!(
        hint.situation_kind,
        Some(RecoverySituation::SwitchBlockedByChanges)
    );
    assert!(hint.suggested_commands.is_empty());
}

/// Any other blocking cause (a conflict, or the status itself being
/// unreadable) has no case of its own in RFC-081 D5's table, so it falls to
/// the same generic default the real switch attempt also uses.
#[test]
fn a_conflict_or_unavailable_block_gets_the_generic_default() {
    for key in [
        "plain.switch.reason_conflict",
        "plain.switch.reason_unavailable",
    ] {
        let hint = blocked_context_switch_hint(&sample_project(), key);
        assert_eq!(
            hint.situation_kind,
            Some(RecoverySituation::SwitchFailed),
            "key {key} should get the generic default"
        );
    }
}

/// RFC-081 Amendment A2 §2, Change work area's half: both shapes
/// `switch_context`'s own early returns build with no hint at all —
/// the unreadable-working-tree one proved reachable, in a real
/// temporary repository, by `knotra-vcs/tests/git_integration.rs`'s
/// `switch_context_reports_failed_with_no_hint_when_the_working_
/// tree_cannot_be_read`; the task-join one cannot be driven live at
/// all (same reason as Get latest's own `app::sync` test) and is
/// constructed directly instead — still end up with a step shown
/// under the row here, once `apply_recovery_result_rule`'s fallback
/// runs.
#[test]
fn every_switch_shape_with_no_hint_still_shows_a_step_under_the_row_in_both_languages() {
    use crate::state::context::ContextPhase;
    use iced_test::core::Size;
    use knotra_vcs::model::operation::ContextSwitchResult;

    fn shaped_result(
        project_id: knotra_vcs::ProjectId,
        error_message: &str,
    ) -> ProjectOperationResult {
        ProjectOperationResult {
            project_id,
            project_name: Some("svc".to_owned()),
            outcome: ProjectOperationOutcome::Failed,
            success: false,
            skip_reason: None,
            commands_executed: vec![],
            stdout: String::new(),
            stderr: String::new(),
            exit_code: None,
            error_message: Some(error_message.to_owned()),
        }
    }

    let scenarios = [
        (
            "unreadable working tree",
            "could not read working tree: backend error: open git index",
        ),
        (
            "task join error (cannot be driven live)",
            "task join error: task panicked",
        ),
    ];

    for (description, error_message) in scenarios {
        for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            let project_id = knotra_vcs::ProjectId::new();
            let (result, hint) = shared::apply_recovery_result_rule(
                shaped_result(project_id.clone(), error_message),
                None,
                RecoverySituation::SwitchFailed,
            );
            let hint = hint.unwrap_or_else(|| {
                panic!(
                    "({description}) the fallback must give this Failed, hint-less result a step"
                )
            });

            let mut state = AppState::new(AppConfig::default());
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            state.show_op_details = false;
            state.context_ops.phase = ContextPhase::Done(ContextSwitchResult {
                project_id,
                project_name: "svc".to_owned(),
                target: "feature/foo".to_owned(),
                operation_result: result,
                recovery_hint: Some(hint),
            });

            let size = Size::new(1100.0, 900.0);
            let mut ui = crate::tests::headless::simulator(
                crate::view::overlays::switch_modal(&state),
                size,
            );
            let expected = crate::view::situation_sentence(
                &state,
                RecoverySituation::SwitchFailed,
                Some("feature/foo"),
            );
            assert!(
                ui.find(expected.as_str()).is_ok(),
                "({description}, {locale:?}) must still show the generic switch_failed \
                 step under its own row"
            );
        }
    }
}

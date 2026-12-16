use super::switch_modal;
use crate::config::AppConfig;
use crate::message::Message;
use crate::state::AppState;
use crate::state::context::ContextPhase;
use iced_test::core::Size;
use knotra_vcs::ProjectId;
use knotra_vcs::model::operation::{
    ContextSwitchResult, ProjectOperationOutcome, ProjectOperationResult, RecoveryHint,
    RecoverySituation,
};

fn switch_failed_state(locale: knotra_ui::i18n::Locale) -> AppState {
    let mut state = AppState::new(AppConfig::default());
    state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
    // RFC-081 D3: the step's own command is always shown now, never
    // gated behind Show details — left false here on purpose to
    // prove that.
    state.show_op_details = false;
    let project_id = ProjectId::new();
    state.context_ops.phase = ContextPhase::Done(ContextSwitchResult {
        project_id: project_id.clone(),
        project_name: "svc".to_owned(),
        target: "feature/foo".to_owned(),
        operation_result: ProjectOperationResult {
            project_id: project_id.clone(),
            project_name: Some("svc".to_owned()),
            outcome: ProjectOperationOutcome::Failed,
            success: false,
            skip_reason: None,
            commands_executed: vec!["git switch --force feature/foo".to_owned()],
            stdout: String::new(),
            stderr: "fatal: could not switch\n".to_owned(),
            exit_code: Some(1),
            error_message: None,
        },
        recovery_hint: Some(RecoveryHint {
            project_id,
            // RFC-081 D5: a sentinel, deliberately different from
            // the catalog's own sentence for this situation — this
            // string must never appear on screen (`situation` is
            // Copy log only).
            situation: "SENTINEL-situation-never-drawn".to_owned(),
            situation_kind: Some(RecoverySituation::SwitchFailed),
            suggested_commands: vec!["git switch feature/foo".to_owned()],
            see_also: None,
        }),
    });
    state
}

/// RFC-080 D3: Change work area's own result shows the recovery
/// command and Copy copies exactly that text, in both languages.
#[test]
fn switch_failed_copy_copies_exactly_the_shown_command_in_both_languages() {
    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let state = switch_failed_state(locale);
        let copy_label = state.t("plain.resolve.copy_command").to_owned();
        let size = Size::new(900.0, 700.0);
        let mut ui = crate::tests::headless::simulator(switch_modal(&state), size);

        assert!(
            ui.find("git switch feature/foo").is_ok(),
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
                copied, "git switch feature/foo",
                "({locale:?}) Copy must publish exactly the shown command text"
            ),
            other => panic!("({locale:?}) expected Message::CopyCommand, got {other:?}"),
        }
    }
}

/// RFC-081 Amendment A2 §3 (Review 385 F2): Change work area's body
/// shows no tool text, with details closed or open — only the
/// step's own sentence, drawn once, as the body itself. The real
/// reason (here, `stderr`'s own first line) is evidence, shown only
/// once "Show details" is open, after the step.
#[test]
fn switch_failed_shows_the_step_always_the_real_reason_only_with_details_open_in_both_languages() {
    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let state = switch_failed_state(locale);
        let size = Size::new(900.0, 700.0);
        let mut ui = crate::tests::headless::simulator(switch_modal(&state), size);

        assert!(
            ui.find("fatal: could not switch").is_err(),
            "({locale:?}) the real reason must not be shown with Show details closed"
        );
        let step_sentence = crate::placeholders::fill(
            state.t("plain.recovery.switch_failed"),
            &[("target", "feature/foo")],
        );
        assert!(
            ui.find(step_sentence.as_str()).is_ok(),
            "({locale:?}) the step's own sentence, through the catalog, must always be \
             visible"
        );
        assert!(
            ui.find("SENTINEL-situation-never-drawn").is_err(),
            "({locale:?}) the raw `situation` string must never be drawn on screen"
        );
        assert!(
            ui.find(state.t("plain.switch.failed_hint")).is_err(),
            "({locale:?}) the old generic filler must not appear when a real step exists"
        );
        assert!(
            ui.find("git switch --force feature/foo").is_err(),
            "({locale:?}) the raw executed command stays behind Show details"
        );

        // With details open, the step stays, the real reason
        // appears (after the step), and the raw executed command
        // also appears.
        let mut open_state = switch_failed_state(locale);
        open_state.show_op_details = true;
        let mut ui = crate::tests::headless::simulator(switch_modal(&open_state), size);
        assert!(
            ui.find(step_sentence.as_str()).is_ok(),
            "({locale:?}) the step's own sentence must still be visible with details open"
        );
        assert!(
            ui.find("fatal: could not switch").is_ok(),
            "({locale:?}) the real reason must appear once details are open"
        );
        assert!(
            ui.find("  git switch --force feature/foo").is_ok(),
            "({locale:?}) the raw executed command must show with details open"
        );
    }
}

/// RFC-081 Amendment A2 §3: a sentinel `error_message` (`stderr`
/// deliberately empty, forcing `reason_line`'s own fallback path)
/// must not be on screen with details closed, and must appear once
/// they are open — the step itself (through the catalog) is visible
/// either way.
#[test]
fn a_sentinel_error_message_is_hidden_until_details_are_open_in_both_languages() {
    use crate::state::context::ContextPhase;
    use iced_test::core::Size;
    use knotra_vcs::ProjectId;
    use knotra_vcs::model::operation::{
        ContextSwitchResult, ProjectOperationOutcome, ProjectOperationResult, RecoveryHint,
        RecoverySituation,
    };

    const SENTINEL: &str = "SENTINEL-error-message-never-shown-with-details-closed";

    fn state_with_details(locale: knotra_ui::i18n::Locale, show_op_details: bool) -> AppState {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        state.show_op_details = show_op_details;
        let project_id = ProjectId::new();
        state.context_ops.phase = ContextPhase::Done(ContextSwitchResult {
            project_id: project_id.clone(),
            project_name: "svc".to_owned(),
            target: "feature/foo".to_owned(),
            operation_result: ProjectOperationResult {
                project_id: project_id.clone(),
                project_name: Some("svc".to_owned()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec![],
                stdout: String::new(),
                stderr: String::new(),
                exit_code: None,
                error_message: Some(SENTINEL.to_owned()),
            },
            recovery_hint: Some(RecoveryHint {
                project_id,
                situation: "unused".to_owned(),
                situation_kind: Some(RecoverySituation::SwitchFailed),
                suggested_commands: vec![],
                see_also: None,
            }),
        });
        state
    }

    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let closed = state_with_details(locale, false);
        let size = Size::new(900.0, 700.0);
        let mut ui = crate::tests::headless::simulator(switch_modal(&closed), size);
        let step_sentence = crate::view::situation_sentence(
            &closed,
            RecoverySituation::SwitchFailed,
            Some("feature/foo"),
        );
        assert!(
            ui.find(step_sentence.as_str()).is_ok(),
            "({locale:?}) the step must be visible with details closed"
        );
        assert!(
            ui.find(SENTINEL).is_err(),
            "({locale:?}) the sentinel error_message must not be on screen with details \
             closed"
        );

        let open = state_with_details(locale, true);
        let mut ui = crate::tests::headless::simulator(switch_modal(&open), size);
        assert!(
            ui.find(SENTINEL).is_ok(),
            "({locale:?}) the sentinel error_message must appear once details are open"
        );
    }
}

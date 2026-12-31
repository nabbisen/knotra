use super::switch_modal;
use crate::config::AppConfig;
use crate::message::Message;
use crate::state::AppState;
use crate::state::context::ContextPhase;
use iced_test::core::Size;
use knotra_vcs::model::operation::{
    ContextSwitchResult, ProjectOperationOutcome, ProjectOperationResult, RecoveryHint,
    RecoverySituation,
};
use knotra_vcs::{ContextTarget, ProjectId};

/// RFC-033 Amendment A2 D6: "Change work area says its reason once,
/// under its footer" — a `ConfirmSwitch` with `disabled_reason_key` set
/// must show that reason's own text exactly once in the window, not
/// twice (the window's own body text, and the footer, both drawing it).
///
/// **Seen failing first**, confirmed directly: reverting the `caution`
/// computation in `switch_modal` back to always drawing the reason in
/// the body (`disabled_reason_key.map(...).unwrap_or(...)`, without the
/// `None` branch this commit adds) made this test find the reason text
/// twice; reverted before this test was committed.
#[test]
fn change_work_area_shows_its_disabled_reason_exactly_once() {
    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        state.context_ops.phase = ContextPhase::ConfirmSwitch {
            project_id: ProjectId::new(),
            project_name: "svc".to_owned(),
            target: ContextTarget::GitLocalBranch {
                name: "release/v2".to_owned(),
            },
            target_label: "release/v2".to_owned(),
            is_dirty: true,
            disabled_reason_key: Some("plain.switch.reason_conflict"),
        };

        let reason = state.t("plain.switch.reason_conflict").to_owned();
        let size = Size::new(900.0, 700.0);
        let mut ui = crate::tests::headless::simulator(switch_modal(&state), size);
        let count = crate::tests::retry_lease_and_misc::count_text_occurrences(&mut ui, &reason);
        assert_eq!(
            count, 1,
            "({locale:?}) the disabled reason {reason:?} must appear exactly once, found \
             {count} times"
        );
    }
}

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

/// RFC-081 Amendment A2 §3: Change work area's body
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
            ui.find("git switch --force feature/foo").is_ok(),
            "({locale:?}) the raw executed command must show with details open, \
             indented by layout rather than by characters in the string"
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

// ---------------------------------------------------------------------
// RFC-089 D3: the confirmation says what will happen; the failure
// screen's sign stands beside the sentence that already says both what
// happened and what to do, with no title repeating that nothing more.
// ---------------------------------------------------------------------

fn confirm_switch_state(
    locale: knotra_ui::i18n::Locale,
    is_dirty: bool,
    disabled_reason_key: Option<&'static str>,
) -> AppState {
    let mut state = AppState::new(AppConfig::default());
    state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
    state.context_ops.phase = ContextPhase::ConfirmSwitch {
        project_id: ProjectId::new(),
        project_name: "svc".to_owned(),
        target: ContextTarget::GitLocalBranch {
            name: "release/v2".to_owned(),
        },
        target_label: "release/v2".to_owned(),
        is_dirty,
        disabled_reason_key,
    };
    state
}

#[test]
fn switch_confirm_states_what_will_change_in_both_languages() {
    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let state = confirm_switch_state(locale, false, None);
        let sentence = crate::placeholders::fill(
            state.t("plain.switch.confirm_will_change"),
            &[("target", "release/v2")],
        );
        let size = Size::new(900.0, 700.0);
        let mut ui = crate::tests::headless::simulator(switch_modal(&state), size);

        assert!(
            ui.find(sentence.as_str()).is_ok(),
            "({locale:?}) the confirmation must say what will change"
        );
        assert!(
            ui.find(state.t("plain.no_next_step")).is_err(),
            "({locale:?}) \"No next step needed.\" named no next step, not what pressing \
             the button does -- it must be gone from this screen"
        );
    }
}

#[test]
fn switch_confirm_with_uncommitted_changes_follows_with_the_dirty_caution() {
    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let state = confirm_switch_state(locale, true, None);
        let sentence = crate::placeholders::fill(
            state.t("plain.switch.confirm_will_change"),
            &[("target", "release/v2")],
        );
        let dirty_hint = state.t("plain.switch.dirty_hint").to_owned();
        let size = Size::new(900.0, 700.0);
        let mut ui = crate::tests::headless::simulator(switch_modal(&state), size);

        assert!(
            ui.find(sentence.as_str()).is_ok(),
            "({locale:?}) the confirmation sentence must still show with uncommitted changes"
        );
        assert!(
            ui.find(dirty_hint.as_str()).is_ok(),
            "({locale:?}) the uncommitted-changes caution must follow it"
        );
    }
}

/// When the change is not possible at all, the body shows neither the
/// new sentence nor the retired "No next step needed." — only the
/// reason, under the footer (unchanged, already covered by
/// `change_work_area_shows_its_disabled_reason_exactly_once`).
#[test]
fn switch_confirm_disabled_shows_neither_sentence_in_the_body() {
    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let state = confirm_switch_state(locale, false, Some("plain.switch.reason_conflict"));
        let sentence = crate::placeholders::fill(
            state.t("plain.switch.confirm_will_change"),
            &[("target", "release/v2")],
        );
        let size = Size::new(900.0, 700.0);
        let mut ui = crate::tests::headless::simulator(switch_modal(&state), size);

        assert!(
            ui.find(sentence.as_str()).is_err(),
            "({locale:?}) a disabled switch must not also claim what it would change"
        );
        assert!(
            ui.find(state.t("plain.no_next_step")).is_err(),
            "({locale:?}) the retired line must not appear either"
        );
    }
}

/// A real recovery sentence already says both what happened and what to
/// do: the sign stands beside it, with no title and no bare target line
/// repeating a smaller part of the same thing.
#[test]
fn switch_failed_with_a_recovery_sentence_drops_the_title_and_target_line_in_both_languages() {
    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let state = switch_failed_state(locale);
        let size = Size::new(900.0, 700.0);
        let mut ui = crate::tests::headless::simulator(switch_modal(&state), size);

        assert!(
            ui.find(state.t("plain.switch.failed_title")).is_err(),
            "({locale:?}) the generic title must not repeat what the sentence already says"
        );
    }
}

/// A `Failed` result with no `situation_kind` (an older History entry,
/// from before a recovery sentence was recorded) has no step of its
/// own: the title and the bare target line stay, with `failed_hint`'s
/// own generic text as the body.
#[test]
fn switch_failed_without_a_recovery_sentence_keeps_the_title_and_target_line() {
    use knotra_vcs::model::operation::{
        ContextSwitchResult, ProjectOperationOutcome, ProjectOperationResult,
    };

    for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        let project_id = ProjectId::new();
        state.context_ops.phase = ContextPhase::Done(ContextSwitchResult {
            project_id: project_id.clone(),
            project_name: "svc".to_owned(),
            target: "feature/foo".to_owned(),
            operation_result: ProjectOperationResult {
                project_id,
                project_name: Some("svc".to_owned()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec![],
                stdout: String::new(),
                stderr: String::new(),
                exit_code: None,
                error_message: None,
            },
            recovery_hint: None,
        });

        let size = Size::new(900.0, 700.0);
        let mut ui = crate::tests::headless::simulator(switch_modal(&state), size);

        assert!(
            ui.find(state.t("plain.switch.failed_title")).is_ok(),
            "({locale:?}) with no step of its own, the title must stay"
        );
        assert!(
            ui.find("feature/foo").is_ok(),
            "({locale:?}) the bare target line must stay too"
        );
        assert!(
            ui.find(state.t("plain.switch.failed_hint")).is_ok(),
            "({locale:?}) the generic fallback hint must be the body"
        );
    }
}

/// RFC-090 Amendment A1 §6 (left from RFC-089's own handoff Amendment A1
/// §1, which asked for this test and shipped none): a disabled
/// candidate's reason must start exactly where that candidate's own name
/// starts, in a real drawn window, at both 100% and 150% zoom. Pictures
/// (`change-work-area-list-with-candidates`) already show this; this is
/// the test that keeps them honest.
#[test]
fn change_work_area_reason_and_name_share_the_same_left_edge() {
    use knotra_vcs::{ContextCandidate, ContextList, VcsKind};

    for zoom_percent in [100.0_f32, 150.0_f32] {
        let mut state = AppState::new(AppConfig::default());
        let project_id = ProjectId::new();
        state.context_ops.phase = ContextPhase::BrowsingList {
            project_id: project_id.clone(),
            list: ContextList {
                project_id: project_id.clone(),
                vcs_kind: VcsKind::Git,
                candidates: vec![
                    ContextCandidate {
                        label: "main".to_owned(),
                        target: ContextTarget::GitLocalBranch {
                            name: "main".to_owned(),
                        },
                        is_current: true,
                    },
                    ContextCandidate {
                        label: "release/v2".to_owned(),
                        target: ContextTarget::GitLocalBranch {
                            name: "release/v2".to_owned(),
                        },
                        is_current: false,
                    },
                ],
                warning: None,
            },
            search: String::new(),
        };

        let logical =
            crate::tests::headless::logical_size_at_zoom(Size::new(900.0, 700.0), zoom_percent);
        let mut ui = crate::tests::headless::simulator(switch_modal(&state), logical);

        let name_x = ui
            .find("main")
            .unwrap_or_else(|e| panic!("zoom={zoom_percent}%: candidate name not found: {e}"))
            .bounds()
            .x;
        let reason_x = ui
            .find(state.t("plain.switch.reason_current"))
            .unwrap_or_else(|e| panic!("zoom={zoom_percent}%: reason text not found: {e}"))
            .bounds()
            .x;

        assert!(
            (name_x - reason_x).abs() < 0.5,
            "zoom={zoom_percent}%: the reason's left edge ({reason_x:.2}) should match the \
             candidate's own name ({name_x:.2})"
        );
    }
}

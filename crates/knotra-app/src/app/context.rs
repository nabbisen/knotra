//! The context (VCS bookmark/branch/context) switching domain: `handle_context`
//! and the helpers used only by it (RFC-040 Stage 3 commit 5).

use iced::Task;
use knotra_vcs::{
    VcsAdapter,
    model::{
        operation::{
            ContextSwitchResult, ProjectOperationOutcome, ProjectOperationResult, RecoveryHint,
            RecoverySituation,
        },
        project::Project,
    },
};

use super::shared;
use crate::{
    message::{BackgroundMessage, ContextMessage, Message},
    state::{AppState, OperationOwner, context::ContextPhase},
};

fn context_switch_disabled_reason(
    status: Option<&knotra_vcs::ProjectStatus>,
) -> Option<&'static str> {
    let status = status?;
    if status.read_error.is_some() {
        Some("plain.switch.reason_unavailable")
    } else if status.conflict.has_conflict {
        Some("plain.switch.reason_conflict")
    } else if status.working_tree.is_dirty() {
        Some("plain.switch.reason_dirty")
    } else {
        None
    }
}

fn blocked_context_switch_result(project: &Project, reason: String) -> ProjectOperationResult {
    ProjectOperationResult {
        project_id: project.id.clone(),
        project_name: Some(project.name.clone()),
        outcome: ProjectOperationOutcome::Failed,
        success: false,
        skip_reason: None,
        commands_executed: vec![],
        stdout: String::new(),
        stderr: reason.clone(),
        exit_code: Some(1),
        error_message: Some(reason),
    }
}

/// RFC-081 D5: a Change work area blocked at confirm time (the project's
/// live status, re-read right before switching, now disagrees with what
/// the confirm dialog showed) always carries a step — D2's guard requires
/// it, same as every other failure path of the three operations. Dirty
/// changes that "appeared after the plan" get their own specific
/// guidance (`switch_blocked_by_changes`, with no command — D5/Decision
/// 4: a `git stash push` suggestion here would hide the work without
/// saying how to get it back); any other blocking cause (a conflict, or
/// the status itself being unreadable) falls to the generic default the
/// real switch attempt below also uses.
fn blocked_context_switch_hint(project: &Project, blocked_key: &str) -> RecoveryHint {
    let situation_kind = if blocked_key == "plain.switch.reason_dirty" {
        RecoverySituation::SwitchBlockedByChanges
    } else {
        RecoverySituation::SwitchFailed
    };
    RecoveryHint {
        project_id: project.id.clone(),
        situation: "change work area blocked by the project's current state".to_owned(),
        situation_kind: Some(situation_kind),
        suggested_commands: vec![],
        see_also: None,
    }
}

pub(super) fn handle_context(state: &mut AppState, msg: ContextMessage) -> Task<Message> {
    match msg {
        ContextMessage::OpenRequested(preselect_id) => {
            state.active_modal = crate::state::ActiveModal::Switch;
            state.context_ops.phase = ContextPhase::Idle;
            state.context_ops.highlighted = None;

            // If a project was pre-selected (e.g. from a dashboard card shortcut), load it.
            if let Some(id) = preselect_id
                && let Some(project) = shared::find_project(state, &id)
            {
                state.context_ops.phase = ContextPhase::LoadingList(id.clone());
                return Task::perform(
                    async move { VcsAdapter::list_contexts(&project).await },
                    |list| Message::Background(BackgroundMessage::ContextListLoaded(list)),
                );
            }
            Task::none()
        }

        ContextMessage::SearchChanged(s) => {
            if let ContextPhase::BrowsingList { search, .. } = &mut state.context_ops.phase {
                *search = s;
            }
            state.context_ops.highlighted = None;
            Task::none()
        }

        ContextMessage::SwitchTargetChosen(project_id, target, target_label) => {
            let project = match shared::find_project(state, &project_id) {
                Some(p) => p,
                None => return Task::none(),
            };
            let status = state
                .workspace_status
                .as_ref()
                .and_then(|ws| ws.projects.iter().find(|s| s.project_id == project_id));

            let is_dirty = status.map(|s| s.working_tree.is_dirty()).unwrap_or(false);
            let disabled_reason_key = context_switch_disabled_reason(status);

            state.context_ops.phase = ContextPhase::ConfirmSwitch {
                project_id,
                project_name: project.name.clone(),
                target,
                target_label,
                is_dirty,
                disabled_reason_key,
            };
            Task::none()
        }

        ContextMessage::SwitchConfirmed => {
            let (project_id, target, target_label, project_name, disabled_reason_key) =
                match &state.context_ops.phase {
                    ContextPhase::ConfirmSwitch {
                        project_id,
                        target,
                        target_label,
                        project_name,
                        disabled_reason_key,
                        ..
                    } => (
                        project_id.clone(),
                        target.clone(),
                        target_label.clone(),
                        project_name.clone(),
                        *disabled_reason_key,
                    ),
                    _ => return Task::none(),
                };
            if disabled_reason_key.is_some() {
                return Task::none();
            }

            let project = match shared::find_project(state, &project_id) {
                Some(p) => p,
                None => return Task::none(),
            };
            let Some(lease_id) = shared::acquire_operation(state, OperationOwner::ContextSwitch)
            else {
                return Task::none();
            };

            state.context_ops.phase = ContextPhase::Switching {
                target_label: target_label.clone(),
            };
            // Invalidate cached list for this project.
            state.context_ops.cached_lists.remove(&project_id);

            let unavailable_reason = state.t("plain.switch.reason_unavailable").to_owned();
            let conflict_reason = state.t("plain.switch.reason_conflict").to_owned();
            let dirty_reason = state.t("plain.switch.reason_dirty").to_owned();

            Task::perform(
                async move {
                    let latest_status = VcsAdapter::read_project_status(&project).await;
                    let blocked_key = context_switch_disabled_reason(Some(&latest_status));
                    let blocked_reason = blocked_key.map(|key| match key {
                        "plain.switch.reason_unavailable" => unavailable_reason.clone(),
                        "plain.switch.reason_conflict" => conflict_reason.clone(),
                        "plain.switch.reason_dirty" => dirty_reason.clone(),
                        _ => key.to_owned(),
                    });
                    let (result, hint) = if let Some(reason) = blocked_reason {
                        let hint = blocked_context_switch_hint(&project, blocked_key.unwrap());
                        (blocked_context_switch_result(&project, reason), Some(hint))
                    } else {
                        VcsAdapter::switch_context(&project, &target).await
                    };
                    // RFC-081 D1: the one place the result and the step
                    // meet for Change work area, same rule as the other
                    // two operations (`shared::apply_recovery_result_rule`).
                    // Amendment A2 §2: a failure neither `switch_context`
                    // nor the blocked-before-confirm path above knew how
                    // to classify (an unreadable working tree, a task-
                    // join error) gets `switch_failed`, the same generic
                    // default `switch_context`'s own failed attempt
                    // already falls back to for the shapes it recognises.
                    let (result, hint) = shared::apply_recovery_result_rule(
                        result,
                        hint,
                        RecoverySituation::SwitchFailed,
                    );
                    ContextSwitchResult {
                        project_id: project.id,
                        project_name,
                        target: target_label,
                        operation_result: result,
                        recovery_hint: hint,
                    }
                },
                move |result| {
                    Message::Background(BackgroundMessage::ContextSwitchDone {
                        lease_id,
                        result: Box::new(result),
                    })
                },
            )
        }

        ContextMessage::SwitchCancelled => {
            // Return to browsing.
            let prev_id = match &state.context_ops.phase {
                ContextPhase::ConfirmSwitch { project_id, .. } => Some(project_id.clone()),
                _ => None,
            };
            state.context_ops.highlighted = None;
            if let Some(id) = prev_id
                && let Some(cached) = state.context_ops.cached_lists.get(&id).cloned()
            {
                state.context_ops.phase = ContextPhase::BrowsingList {
                    project_id: id,
                    list: cached,
                    search: String::new(),
                };
                return Task::none();
            }
            state.context_ops.phase = ContextPhase::Idle;
            Task::none()
        }

        ContextMessage::BulkOpenRequested => {
            let selected = state.selection_summary().selected_ids;
            let Some(project_id) = selected.first().cloned().filter(|_| selected.len() == 1) else {
                return Task::none();
            };
            let Some(project) = shared::find_project(state, &project_id) else {
                return Task::none();
            };
            state.active_modal = crate::state::ActiveModal::Switch;
            state.context_ops.phase = ContextPhase::LoadingList(project_id);
            state.context_ops.highlighted = None;
            Task::perform(
                async move { VcsAdapter::list_contexts(&project).await },
                |list| Message::Background(BackgroundMessage::ContextListLoaded(list)),
            )
        }
        ContextMessage::BulkModalClosed => {
            if matches!(state.context_ops.phase, ContextPhase::Switching { .. }) {
                return Task::none();
            }
            state.active_modal = crate::state::ActiveModal::None;
            Task::none()
        }
        ContextMessage::HighlightMoved(forward) => {
            state.context_ops.move_highlight(forward);
            Task::none()
        }
    }
}

#[cfg(test)]
mod tests {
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
    /// unreadable) has no case of its own in D5's table, so it falls to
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
                    panic!("({description}) the fallback must give this Failed, hint-less result a step")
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
                let mut ui =
                    crate::headless::simulator(crate::view::overlays::switch_modal(&state), size);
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
}

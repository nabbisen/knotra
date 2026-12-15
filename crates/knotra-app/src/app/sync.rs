//! The sync (smart pull / bulk fetch) domain: `handle_sync`, its
//! `start_bulk_fetch` continuation, and the helper used only by them
//! (RFC-040 Stage 3 commit 6).

use iced::Task;
use iced::futures::StreamExt;
use knotra_vcs::{
    VcsAdapter,
    model::{
        operation::{
            OperationId, ProjectOperationOutcome, ProjectOperationResult, RecoveryHint,
            RecoverySituation, RetryExclusionReason, SmartPullDisposition, SmartPullProgress,
            SmartPullSkipReason,
        },
        project::Project,
    },
};

use super::focus_ops;
use super::shared;
use crate::{
    message::{BackgroundMessage, Message, SyncMessage},
    state::{
        AppState, OperationOwner,
        sync::{ProjectOutcome, SyncPhase, SyncResult},
    },
};

/// RFC-081 D2: the fetch-only path's own failure case — Get latest
/// safely never reaches a merge here, so a failed fetch has no more
/// specific situation of its own; it takes the generic `fetch_failed`
/// default. Pulled out of `handle_sync`'s own match arm so it can be
/// exercised directly, without driving a whole `Task::perform`.
fn fetch_only_result(r: ProjectOperationResult) -> (ProjectOperationResult, Option<RecoveryHint>) {
    let hint = (!r.success).then(|| RecoveryHint {
        project_id: r.project_id.clone(),
        situation: "fetch failed".to_owned(),
        situation_kind: Some(RecoverySituation::FetchFailed),
        suggested_commands: vec![],
        see_also: None,
    });
    shared::apply_recovery_result_rule(r, hint, RecoverySituation::GetLatestFailed)
}

pub(super) fn handle_sync(state: &mut AppState, msg: SyncMessage) -> Task<Message> {
    match msg {
        SyncMessage::DispositionChanged(id, disposition) => {
            state
                .sync
                .disposition_overrides
                .insert(id.clone(), disposition.clone());
            if let SyncPhase::AwaitingConfirm(plan) = &mut state.sync.phase
                && let Some(entry) = plan.entries.iter_mut().find(|entry| entry.project_id == id)
            {
                entry.disposition = disposition;
                entry.skip_reason = None;
            }
            Task::none()
        }

        SyncMessage::ExecuteRequested => {
            if let SyncPhase::AwaitingConfirm(plan) = &state.sync.phase {
                Task::done(Message::Sync(SyncMessage::SmartPullConfirmed(plan.clone())))
            } else {
                Task::none()
            }
        }
        SyncMessage::BulkFetchRequested => {
            let (ids, fetchable_ids): (Vec<_>, Vec<_>) = if state.selection_mode {
                let summary = state.selection_summary();
                let shown_ticked: std::collections::HashSet<_> =
                    summary.selected_ids.iter().cloned().collect();
                state.sync.selected_project_ids = shown_ticked.clone();
                if let Some(ws) = &state.workspace {
                    state
                        .sync
                        .set_selection(ws.projects.as_slice(), &shown_ticked);
                }
                (summary.selected_ids, summary.fetchable_ids)
            } else {
                let ids = state.sync.selected_ids();
                let fetchable_ids = ids
                    .iter()
                    .filter(|id| !state.missing_projects.contains(*id))
                    .cloned()
                    .collect();
                (ids, fetchable_ids)
            };
            start_bulk_fetch(state, ids, fetchable_ids)
        }

        SyncMessage::BulkFetchAllRequested => {
            let Some(ws) = &state.workspace else {
                return Task::none();
            };
            let ids: Vec<_> = ws
                .projects
                .iter()
                .map(|project| project.id.clone())
                .collect();
            let fetchable_ids: Vec<_> = ids
                .iter()
                .filter(|id| !state.missing_projects.contains(*id))
                .cloned()
                .collect();
            state.sync.selected_project_ids = fetchable_ids.iter().cloned().collect();
            state.sync.project_selection.clear();
            for project in &ws.projects {
                state
                    .sync
                    .project_selection
                    .insert(project.id.clone(), fetchable_ids.contains(&project.id));
            }
            start_bulk_fetch(state, ids, fetchable_ids)
        }

        SyncMessage::SmartPullPlanRequested => {
            let Some(lease_id) =
                shared::acquire_operation(state, OperationOwner::SmartPullPreparation)
            else {
                state.sync.phase = SyncPhase::Idle;
                return Task::none();
            };
            state.sync.phase = SyncPhase::Planning;
            // Build the plan synchronously from existing status.
            let selected_projects: Vec<Project> = state
                .workspace
                .as_ref()
                .map(|w| {
                    if state.sync.selected_project_ids.is_empty() {
                        w.projects.clone()
                    } else {
                        w.projects
                            .iter()
                            .filter(|p| state.sync.selected_project_ids.contains(&p.id))
                            .cloned()
                            .collect()
                    }
                })
                .unwrap_or_default();
            let plan = state
                .sync
                .build_plan(&selected_projects, state.workspace_status.as_ref());
            state.sync.phase = SyncPhase::AwaitingConfirm(plan.clone());
            state.operation_interlock.release_if_matches(lease_id);
            Task::done(Message::Background(BackgroundMessage::SmartPullPlanReady(
                plan,
            )))
        }

        SyncMessage::SmartPullConfirmed(plan) => {
            let Some(lease_id) =
                shared::acquire_operation(state, OperationOwner::SmartPullExecution)
            else {
                return Task::none();
            };
            let projects_map: std::collections::HashMap<_, _> = state
                .workspace
                .as_ref()
                .map(|ws| {
                    ws.projects
                        .iter()
                        .map(|p| (p.id.clone(), p.clone()))
                        .collect()
                })
                .unwrap_or_default();

            let entries = plan.entries.clone();
            state.sync.phase = SyncPhase::PullRunning {
                plan,
                lease_id,
                started_at: jiff::Timestamp::now(),
                completed: Vec::new(),
            };

            use iced::futures::stream;

            let pull_stream = stream::iter(entries).then(move |entry| {
                let project = projects_map.get(&entry.project_id).cloned();
                async move {
                    let Some(project) = project else {
                        // Amendment A2 §2 (Review 385 F1): this path built
                        // no `RecoveryHint` of its own and never went
                        // through `apply_recovery_result_rule` at all —
                        // the one named gap the construction-site guard
                        // could not see. It does now, so it gets the same
                        // generic `get_latest_failed` default every other
                        // unclassified Get latest failure falls back to.
                        let (result, recovery_hint) = shared::apply_recovery_result_rule(
                            knotra_vcs::model::operation::ProjectOperationResult {
                                project_id: entry.project_id,
                                project_name: Some(entry.project_name.clone()),
                                outcome: ProjectOperationOutcome::Failed,
                                success: false,
                                skip_reason: None,
                                commands_executed: vec![],
                                stdout: String::new(),
                                stderr: String::new(),
                                exit_code: None,
                                error_message: Some("project not found".to_owned()),
                            },
                            None,
                            RecoverySituation::GetLatestFailed,
                        );
                        return SmartPullProgress {
                            project_id: result.project_id.clone(),
                            project_name: entry.project_name.clone(),
                            result,
                            recovery_hint,
                        };
                    };

                    match entry.disposition {
                        SmartPullDisposition::Excluded => SmartPullProgress {
                            project_id: project.id.clone(),
                            project_name: entry.project_name.clone(),
                            result: knotra_vcs::model::operation::ProjectOperationResult {
                                project_id: project.id.clone(),
                                project_name: Some(entry.project_name.clone()),
                                outcome: ProjectOperationOutcome::Skipped,
                                success: true,
                                skip_reason: entry
                                    .skip_reason
                                    .as_ref()
                                    .map(SmartPullSkipReason::code)
                                    .map(str::to_owned),
                                commands_executed: vec![],
                                stdout: "[excluded]".to_owned(),
                                stderr: String::new(),
                                exit_code: Some(0),
                                error_message: None,
                            },
                            recovery_hint: None,
                        },
                        SmartPullDisposition::FetchOnly => {
                            let r = VcsAdapter::fetch(&project).await;
                            let (r, hint) = fetch_only_result(r);
                            SmartPullProgress {
                                project_id: project.id.clone(),
                                project_name: entry.project_name.clone(),
                                result: r,
                                recovery_hint: hint,
                            }
                        }
                        SmartPullDisposition::Pull | SmartPullDisposition::StashAndPull => {
                            let stash =
                                matches!(entry.disposition, SmartPullDisposition::StashAndPull);
                            let (r, hint) = VcsAdapter::smart_pull(&project, stash).await;
                            let (r, hint) = shared::apply_recovery_result_rule(
                                r,
                                hint,
                                RecoverySituation::GetLatestFailed,
                            );
                            SmartPullProgress {
                                project_id: project.id.clone(),
                                project_name: entry.project_name.clone(),
                                result: r,
                                recovery_hint: hint,
                            }
                        }
                    }
                }
            });

            Task::run(pull_stream, move |progress| {
                Message::Background(BackgroundMessage::SmartPullProjectCompleted {
                    lease_id,
                    progress: Box::new(progress),
                })
            })
        }

        SyncMessage::ModalClosed => {
            if !focus_ops::smart_pull_is_running(state) {
                shared::clear_sync_retry_context(state);
                state.active_modal = crate::state::ActiveModal::None;
            }
            Task::none()
        }
        SyncMessage::Cancelled => {
            if !focus_ops::smart_pull_is_running(state) {
                shared::clear_sync_retry_context(state);
                state.active_modal = crate::state::ActiveModal::None;
            }
            Task::none()
        }
        SyncMessage::BulkPullRequested => {
            shared::clear_sync_retry_context(state);
            state.active_modal = crate::state::ActiveModal::Pull;
            state.sync.phase = SyncPhase::Planning;
            // RFC-074 Amendment A1 (D6): in selection mode, only the ticks
            // that are also shown count — never a hidden one, and never a
            // fallback to every project just because the shown set is
            // empty (the availability checks keep this handler from being
            // reached in that state at all). Outside selection mode,
            // nothing is ticked at all, and D1's own rule still applies:
            // every project.
            let shown_ticked: std::collections::HashSet<_> =
                state.selection_summary().selected_ids.into_iter().collect();
            state.sync.selected_project_ids = shown_ticked.clone();
            if let Some(ws) = &state.workspace {
                // RFC-074 Stage 2 D1: with nothing selected, this covers
                // every project — `build_plan`'s own `is_selected` must
                // see every one of them as selected, not as if each were
                // individually deselected. `set_selection`'s own default
                // (nothing marked `true`) is exactly backwards for this
                // case, so it is given every project's id here instead of
                // the (empty) real selection.
                let selection_for_plan = if state.selection_mode {
                    shown_ticked
                } else {
                    ws.projects.iter().map(|p| p.id.clone()).collect()
                };
                state.sync.set_selection(&ws.projects, &selection_for_plan);
            }
            Task::done(Message::Sync(SyncMessage::SmartPullPlanRequested))
        }
        SyncMessage::RowPullRequested(project_id) => {
            shared::clear_sync_retry_context(state);
            state.active_modal = crate::state::ActiveModal::Pull;
            state.sync.phase = SyncPhase::Planning;
            state.sync.selected_project_ids = std::iter::once(project_id.clone()).collect();
            if let Some(ws) = &state.workspace {
                // RFC-074 Stage 3 D3 (Review 317's own lesson, stage 2):
                // the plan's project list *and* its selection map are both
                // set to exactly this one project — never the dashboard's
                // own `state.selection`, which this row's own button does
                // not read or touch at all.
                let only: std::collections::HashSet<_> =
                    std::iter::once(project_id.clone()).collect();
                state.sync.set_selection(&ws.projects, &only);
            }
            Task::done(Message::Sync(SyncMessage::SmartPullPlanRequested))
        }
    }
}

fn start_bulk_fetch(
    state: &mut AppState,
    ids: Vec<knotra_vcs::ProjectId>,
    fetchable_ids: Vec<knotra_vcs::ProjectId>,
) -> Task<Message> {
    if ids.is_empty() {
        return Task::none();
    }

    let project_map: std::collections::HashMap<_, _> = state
        .workspace
        .as_ref()
        .map(|ws| {
            ws.projects
                .iter()
                .map(|p| (p.id.clone(), p.clone()))
                .collect()
        })
        .unwrap_or_default();

    let mut skipped = Vec::new();
    let mut skipped_results = Vec::new();
    let projects: Vec<_> = fetchable_ids
        .iter()
        .filter_map(|id| project_map.get(id).cloned())
        .collect();
    for id in ids {
        // RFC-046 D2: two distinct situations, not one vague message.
        // Workspace membership is tested first because a project absent
        // from the active workspace is not in `project_map` at all, so the
        // folder-existence check below cannot be meaningful for it.
        let code = if !project_map.contains_key(&id) {
            Some(RetryExclusionReason::NotInActiveWorkspace.code())
        } else if state.missing_projects.contains(&id) {
            Some(RetryExclusionReason::ProjectPathMissing.code())
        } else {
            None
        };
        if let Some(code) = code {
            let project_name = project_map
                .get(&id)
                .map(|project| project.name.clone())
                .unwrap_or_else(|| state.t("plain.project").to_owned());
            // Task 103: looked up across every workspace (`find_project_name`),
            // not only `project_map` (the active workspace) — a project this
            // skip names can still be registered elsewhere. Independent of
            // the `project_name` local above, which exists only to give
            // `ProjectOutcome` (immediate on-screen feedback, a required
            // `String`) a human-readable placeholder when the lookup fails;
            // `None` here is itself a meaningful, representable answer.
            let result = ProjectOperationResult {
                project_id: id.clone(),
                project_name: state.find_project_name(&id),
                outcome: ProjectOperationOutcome::Skipped,
                success: true,
                skip_reason: Some(code.to_owned()),
                commands_executed: Vec::new(),
                stdout: String::new(),
                stderr: String::new(),
                exit_code: None,
                error_message: None,
            };
            skipped_results.push(result.clone());
            skipped.push(ProjectOutcome {
                project_name,
                outcome: result.effective_outcome(),
                skip_reason: result.skip_reason,
                commands_executed: result.commands_executed,
                stderr: result.stderr,
                error_message: result.error_message,
                recovery_hint: None,
            });
        }
    }
    let total = projects.len() + skipped.len();
    if total == 0 {
        return Task::none();
    }
    let done = skipped.len();
    if projects.is_empty() {
        state.sync.phase = SyncPhase::Done(SyncResult {
            per_project: skipped,
        });
        return Task::none();
    }
    let Some(lease_id) = shared::acquire_operation(state, OperationOwner::BulkFetch) else {
        return Task::none();
    };
    let operation_id = OperationId::new();
    state.sync.phase = SyncPhase::FetchRunning {
        operation_id,
        lease_id,
        started_at: jiff::Timestamp::now(),
        total,
        done,
        completed: skipped,
        operation_results: skipped_results,
    };

    use iced::futures::stream;

    let project_stream = stream::iter(projects)
        .then(move |project| async move { VcsAdapter::fetch(&project).await });

    Task::run(project_stream, move |per_project_result| {
        Message::Background(BackgroundMessage::SmartPullProjectCompleted {
            lease_id,
            progress: Box::new(SmartPullProgress {
                project_id: per_project_result.project_id.clone(),
                project_name: String::new(),
                result: per_project_result,
                recovery_hint: None,
            }),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use knotra_vcs::{Project, Workspace};

    fn state_with_workspace(names: &[&str]) -> (AppState, Vec<knotra_vcs::ProjectId>) {
        let mut state = AppState::new(AppConfig::default());
        let projects: Vec<Project> = names.iter().map(|n| Project::new(*n, "/tmp")).collect();
        let ids: Vec<_> = projects.iter().map(|p| p.id.clone()).collect();
        state.workspace = Some(Workspace {
            projects,
            ..Workspace::new("Test")
        });
        (state, ids)
    }

    /// RFC-046 D2: a project absent from the active workspace produces
    /// `NotInActiveWorkspace`'s code — and does so even when it is
    /// (artificially, here) also present in `missing_projects`, proving
    /// workspace membership is genuinely tested first rather than merely
    /// happening to run first because the two conditions never coincide in
    /// practice.
    #[test]
    fn a_project_absent_from_the_workspace_produces_not_in_active_workspace() {
        let (mut state, _ids) = state_with_workspace(&["alpha"]);
        let ghost_id = knotra_vcs::ProjectId::new();
        state.missing_projects.insert(ghost_id.clone());

        let _ = start_bulk_fetch(&mut state, vec![ghost_id], Vec::new());

        let SyncPhase::Done(result) = &state.sync.phase else {
            panic!("expected a synchronous Done phase with no fetchable projects");
        };
        assert_eq!(result.per_project.len(), 1);
        assert_eq!(
            result.per_project[0].skip_reason.as_deref(),
            Some(RetryExclusionReason::NotInActiveWorkspace.code())
        );
    }

    /// RFC-046 D2: a project present in the workspace but with a missing
    /// folder produces `ProjectPathMissing`'s code.
    #[test]
    fn a_project_with_a_missing_folder_produces_project_path_missing() {
        let (mut state, ids) = state_with_workspace(&["alpha"]);
        state.missing_projects.insert(ids[0].clone());

        let _ = start_bulk_fetch(&mut state, ids.clone(), Vec::new());

        let SyncPhase::Done(result) = &state.sync.phase else {
            panic!("expected a synchronous Done phase with no fetchable projects");
        };
        assert_eq!(result.per_project.len(), 1);
        assert_eq!(
            result.per_project[0].skip_reason.as_deref(),
            Some(RetryExclusionReason::ProjectPathMissing.code())
        );
    }

    fn fetch_result(success: bool) -> ProjectOperationResult {
        ProjectOperationResult {
            project_id: knotra_vcs::ProjectId::new(),
            project_name: Some("sample".to_owned()),
            outcome: ProjectOperationOutcome::from_success(success),
            success,
            skip_reason: None,
            commands_executed: vec!["git fetch --prune".to_owned()],
            stdout: String::new(),
            stderr: if success {
                String::new()
            } else {
                "fatal: could not read from remote repository".to_owned()
            },
            exit_code: Some(if success { 0 } else { 1 }),
            error_message: None,
        }
    }

    /// RFC-081 D2: the fetch-only path's own failure carries a step —
    /// Get latest safely never reaches a merge here, so it is the
    /// generic `fetch_failed` default.
    #[test]
    fn a_failed_fetch_carries_a_fetch_failed_step() {
        let (result, hint) = fetch_only_result(fetch_result(false));
        assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
        let hint = hint.expect("a failed fetch must carry a step");
        assert_eq!(hint.situation_kind, Some(RecoverySituation::FetchFailed));
    }

    /// A successful fetch carries no step at all.
    #[test]
    fn a_successful_fetch_carries_no_step() {
        let (result, hint) = fetch_only_result(fetch_result(true));
        assert_eq!(result.outcome, ProjectOperationOutcome::Succeeded);
        assert!(hint.is_none());
    }

    /// RFC-081 Amendment A2 §2: every shape `smart_pull`'s own early
    /// returns and `knotra-vcs`'s live-reproduced gaps build with no hint
    /// at all — proved reachable, in a real temporary repository, by
    /// `knotra-vcs/tests/git_integration.rs`'s own
    /// `smart_pull_reports_failed_with_no_hint_when_*` tests — still
    /// ends up with a step shown under the row here, once
    /// `apply_recovery_result_rule`'s fallback runs. The task-join shape
    /// is the one exception that cannot be driven live at all (there is
    /// no way to make a real `tokio::task::JoinHandle` fail from a test
    /// without reaching into the runtime itself), so it is constructed
    /// directly instead, exactly as `smart_pull`'s own "task join error"
    /// early return would.
    #[test]
    fn every_get_latest_shape_with_no_hint_still_shows_a_step_under_the_row_in_both_languages() {
        let scenarios: [(&str, ProjectOperationResult); 3] = [
            (
                "unreadable working tree",
                ProjectOperationResult {
                    project_id: knotra_vcs::ProjectId::new(),
                    project_name: Some("billing-service".to_owned()),
                    outcome: ProjectOperationOutcome::Failed,
                    success: false,
                    skip_reason: None,
                    commands_executed: vec![],
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: None,
                    error_message: Some(
                        "could not read working tree: backend error: open git index".to_owned(),
                    ),
                },
            ),
            (
                "git stash push itself failed",
                ProjectOperationResult {
                    project_id: knotra_vcs::ProjectId::new(),
                    project_name: Some("billing-service".to_owned()),
                    outcome: ProjectOperationOutcome::Failed,
                    success: false,
                    skip_reason: None,
                    commands_executed: vec!["git stash push -m knotra-smart-pull".to_owned()],
                    stdout: String::new(),
                    stderr: "error: insufficient permission for adding an object to \
                              repository database .git/objects\n"
                        .to_owned(),
                    exit_code: Some(128),
                    error_message: Some("exit code 128".to_owned()),
                },
            ),
            (
                "task join error (cannot be driven live)",
                ProjectOperationResult {
                    project_id: knotra_vcs::ProjectId::new(),
                    project_name: Some("billing-service".to_owned()),
                    outcome: ProjectOperationOutcome::Failed,
                    success: false,
                    skip_reason: None,
                    commands_executed: vec![],
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: None,
                    error_message: Some("task join error: task panicked".to_owned()),
                },
            ),
        ];

        for (description, result) in scenarios {
            for locale in [knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
                let (result, hint) = shared::apply_recovery_result_rule(
                    result.clone(),
                    None,
                    RecoverySituation::GetLatestFailed,
                );
                let hint = hint
                    .unwrap_or_else(|| panic!("({description}) the fallback must give this Failed, hint-less result a step"));

                let mut state = AppState::new(AppConfig::default());
                state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
                state.show_op_details = false;
                state.sync.phase = SyncPhase::Done(SyncResult {
                    per_project: vec![ProjectOutcome {
                        project_name: result.project_name.clone().unwrap_or_default(),
                        outcome: result.outcome,
                        skip_reason: result.skip_reason,
                        commands_executed: result.commands_executed,
                        stderr: result.stderr,
                        error_message: result.error_message,
                        recovery_hint: Some(hint),
                    }],
                });

                let size = iced_test::core::Size::new(1100.0, 900.0);
                let mut ui =
                    crate::headless::simulator(crate::view::overlays::pull_modal(&state), size);
                assert!(
                    ui.find(state.t("plain.recovery.get_latest_failed")).is_ok(),
                    "({description}, {locale:?}) must still show the generic get_latest_failed \
                     step under its own row"
                );
            }
        }
    }
}

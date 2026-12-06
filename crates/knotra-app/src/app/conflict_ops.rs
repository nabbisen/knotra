//! The conflict-resolution domain: `handle_conflict_ops` and the helpers
//! used only by it (RFC-040 Stage 3 commit 4).
//!
//! `resolve_project_file_path` is re-exported by `app.rs` as
//! `pub(crate) use conflict_ops::resolve_project_file_path;` — `tests.rs`
//! addresses it as `crate::app::resolve_project_file_path` at three sites
//! (R3), so its path must not change even though its only in-crate caller
//! (`ConflictOpsMessage::OpenInEditorRequested`) lives here.

use std::path::{Component, Path, PathBuf};

use knotra_vcs::{VcsKind, model::project::Project};

use super::shared;
use crate::{
    message::{BackgroundMessage, ConflictOpsMessage, LaunchMessage, Message},
    state::{AppState, OperationOwner, conflict_ops::ConflictOutcome, conflict_ops::ConflictPhase},
};
use iced::Task;
use knotra_vcs::VcsAdapter;

pub(crate) fn resolve_project_file_path(
    project: &Project,
    file_path: &str,
) -> Result<PathBuf, &'static str> {
    let root = std::fs::canonicalize(&project.path).map_err(|_| "plain.error.path_missing")?;
    let raw = Path::new(file_path);
    let candidate = if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        if raw.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::Prefix(_) | Component::RootDir
            )
        }) {
            return Err("plain.resolve.file_outside_project");
        }
        root.join(raw)
    };
    let resolved = std::fs::canonicalize(&candidate).map_err(|_| "plain.resolve.file_missing")?;
    if !resolved.starts_with(&root) {
        return Err("plain.resolve.file_outside_project");
    }
    Ok(resolved)
}

fn active_conflict_project_id(state: &AppState) -> Option<knotra_vcs::ProjectId> {
    match &state.conflict_ops.phase {
        ConflictPhase::Loading(id)
        | ConflictPhase::Browsing { project_id: id, .. }
        | ConflictPhase::ConfirmStop { project_id: id, .. }
        | ConflictPhase::Operating { project_id: id, .. }
        | ConflictPhase::Done { project_id: id, .. } => Some(id.clone()),
        ConflictPhase::Idle => match &state.active_modal {
            crate::state::ActiveModal::Resolve(id) => Some(id.clone()),
            _ => None,
        },
    }
}

fn project_supports_git_conflict_actions(
    state: &AppState,
    project_id: &knotra_vcs::ProjectId,
) -> bool {
    state
        .workspace_status
        .as_ref()
        .and_then(|ws| {
            ws.projects
                .iter()
                .find(|status| &status.project_id == project_id)
        })
        .map(|status| status.identity.vcs_kind == VcsKind::Git)
        .unwrap_or_else(|| {
            shared::find_project(state, project_id)
                .map(|project| {
                    let path = Path::new(&project.path);
                    !path.join(".jj").is_dir() && path.join(".git").exists()
                })
                .unwrap_or(false)
        })
}

/// RFC-077 D4: the one operation a Stop press is stopping, read from the
/// same cached fetch "Stop this fix attempt"'s own enabled state was
/// decided from (`stop_control_reason`, `view/overlays/conflict.rs`) —
/// `None` whenever that control would not have been enabled (not exactly
/// one operation, or the one present is not yet `AtStep`), since neither
/// case can reach a successful Stop in the first place.
fn operation_being_stopped(
    state: &AppState,
    project_id: &knotra_vcs::ProjectId,
) -> Option<knotra_vcs::GitOperation> {
    state
        .conflict_ops
        .operations
        .get(project_id)
        .and_then(|ops| match ops.as_slice() {
            [one] if one.stage == knotra_vcs::OperationStage::AtStep => Some(one.operation),
            _ => None,
        })
}

pub(super) fn handle_conflict_ops(state: &mut AppState, msg: ConflictOpsMessage) -> Task<Message> {
    match msg {
        ConflictOpsMessage::OpenRequested(preselect) => {
            state.conflict_ops.phase = ConflictPhase::Idle;
            if let Some(id) = preselect {
                state.active_modal = crate::state::ActiveModal::Resolve(id.clone());
                return Task::done(Message::ConflictOps(ConflictOpsMessage::ProjectSelected(
                    id,
                )));
            }
            Task::none()
        }

        ConflictOpsMessage::ProjectSelected(id) => {
            if let Some(cached) = state.conflict_ops.cached.get(&id).cloned() {
                state.conflict_ops.phase = ConflictPhase::Browsing {
                    project_id: id,
                    detail: cached,
                };
                return Task::none();
            }
            let project = match shared::find_project(state, &id) {
                Some(p) => p,
                None => return Task::none(),
            };
            state.conflict_ops.phase = ConflictPhase::Loading(id);
            Task::perform(
                async move {
                    let detail = VcsAdapter::list_conflicted_files(&project).await;
                    let operations = VcsAdapter::operations_in_progress_detailed(&project).await;
                    (detail, operations)
                },
                |(detail, operations)| {
                    Message::Background(BackgroundMessage::ConflictFilesLoaded {
                        detail,
                        operations,
                    })
                },
            )
        }

        ConflictOpsMessage::MarkResolvedRequested {
            project_id,
            file_path,
        } => {
            let project = match shared::find_project(state, &project_id) {
                Some(p) => p,
                None => return Task::none(),
            };
            if !project_supports_git_conflict_actions(state, &project_id) {
                state.conflict_ops.phase = ConflictPhase::Done {
                    project_id,
                    outcome: ConflictOutcome::Failed {
                        message_key: "plain.resolve.unsupported",
                        result: None,
                    },
                };
                return Task::none();
            }
            let Some(lease_id) = shared::acquire_operation(state, OperationOwner::ConflictMutation)
            else {
                return Task::none();
            };
            state.conflict_ops.phase = ConflictPhase::Operating {
                project_id: project_id.clone(),
                action: state.t("plain.resolve.marking").to_owned(),
            };
            state.conflict_ops.cached.remove(&project_id);
            state.conflict_ops.operations.remove(&project_id);
            Task::perform(
                async move {
                    let result = VcsAdapter::mark_resolved(&project, &file_path).await;
                    let detail = VcsAdapter::list_conflicted_files(&project).await;
                    let operations = VcsAdapter::operations_in_progress_detailed(&project).await;
                    (result, detail, operations)
                },
                move |(result, detail, operations)| {
                    Message::Background(BackgroundMessage::ConflictOperationCompleted {
                        lease_id,
                        result: Box::new(result),
                        detail,
                        operations,
                        stopped_operation: None,
                    })
                },
            )
        }

        ConflictOpsMessage::StopRequested(id) => {
            if let ConflictPhase::Browsing { project_id, detail } = &state.conflict_ops.phase
                && *project_id == id
            {
                state.conflict_ops.phase = ConflictPhase::ConfirmStop {
                    project_id: project_id.clone(),
                    detail: detail.clone(),
                };
            }
            Task::none()
        }

        ConflictOpsMessage::StopCancelled => {
            if let ConflictPhase::ConfirmStop { project_id, detail } = &state.conflict_ops.phase {
                state.conflict_ops.phase = ConflictPhase::Browsing {
                    project_id: project_id.clone(),
                    detail: detail.clone(),
                };
            }
            Task::none()
        }

        ConflictOpsMessage::AbortMergeRequested(id) => {
            if !project_supports_git_conflict_actions(state, &id) {
                state.conflict_ops.phase = ConflictPhase::Done {
                    project_id: id,
                    outcome: ConflictOutcome::Failed {
                        message_key: "plain.resolve.stop_unavailable",
                        result: None,
                    },
                };
                return Task::none();
            }
            let project = match shared::find_project(state, &id) {
                Some(p) => p,
                None => return Task::none(),
            };
            let Some(lease_id) = shared::acquire_operation(state, OperationOwner::ConflictMutation)
            else {
                return Task::none();
            };
            // RFC-077 D4: the operation this press is stopping, read from
            // the same cached fetch the Stop control's own enabled state
            // was decided from — carried through to
            // `ConflictOperationCompleted` so a successful Stop can name
            // the right one of the five Stopped sentences, with no second
            // read after the mutation (by then nothing may be left to
            // read).
            let stopped_operation = operation_being_stopped(state, &id);
            state.conflict_ops.phase = ConflictPhase::Operating {
                project_id: id.clone(),
                action: state.t("plain.resolve.stopping").to_owned(),
            };
            state.conflict_ops.cached.remove(&id);
            state.conflict_ops.operations.remove(&id);
            // Task 146: `stop_in_progress` is the source of truth for
            // "exactly one operation" — it re-checks the filesystem itself
            // at the moment it runs (fresher than any cached count the
            // sheet read when it loaded) and refuses, naming what it
            // found, rather than guessing, if the answer is not exactly
            // one by then.
            Task::perform(
                async move {
                    let result = VcsAdapter::stop_in_progress(&project).await;
                    let detail = VcsAdapter::list_conflicted_files(&project).await;
                    let operations = VcsAdapter::operations_in_progress_detailed(&project).await;
                    (result, detail, operations)
                },
                move |(result, detail, operations)| {
                    Message::Background(BackgroundMessage::ConflictOperationCompleted {
                        lease_id,
                        result: Box::new(result),
                        detail,
                        operations,
                        stopped_operation,
                    })
                },
            )
        }

        ConflictOpsMessage::OpenInEditorRequested(path) => {
            let Some(project_id) = active_conflict_project_id(state) else {
                return Task::none();
            };
            let Some(project) = shared::find_project(state, &project_id) else {
                state.status_bar = Some(state.t("plain.error.path_missing").to_owned());
                return Task::none();
            };
            let resolved = match resolve_project_file_path(&project, &path) {
                Ok(path) => path,
                Err(key) => {
                    state.status_bar = Some(state.t(key).to_owned());
                    return Task::none();
                }
            };
            Task::done(Message::Launch(LaunchMessage::OpenInEditor(
                resolved.to_string_lossy().into_owned(),
            )))
        }
        ConflictOpsMessage::OpenInMergeToolRequested(path) => {
            let Some(project_id) = active_conflict_project_id(state) else {
                return Task::none();
            };
            let Some(project) = shared::find_project(state, &project_id) else {
                state.status_bar = Some(state.t("plain.error.path_missing").to_owned());
                return Task::none();
            };
            let resolved = match resolve_project_file_path(&project, &path) {
                Ok(path) => path,
                Err(key) => {
                    state.status_bar = Some(state.t(key).to_owned());
                    return Task::none();
                }
            };
            Task::done(Message::Launch(LaunchMessage::OpenInMergeTool(
                resolved.to_string_lossy().into_owned(),
            )))
        }
        ConflictOpsMessage::PanelClosed => {
            if matches!(state.conflict_ops.phase, ConflictPhase::Operating { .. }) {
                return Task::none();
            }
            state.active_modal = crate::state::ActiveModal::None;
            Task::none()
        }
        ConflictOpsMessage::CopyFinishCommandRequested(command) => {
            state.status_bar = Some(state.t("plain.resolve.copied").to_owned());
            iced::clipboard::write(command)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use knotra_vcs::{GitOperation, OperationInProgress, OperationStage, ProjectId};

    fn state_with_operations(
        project_id: ProjectId,
        operations: Vec<OperationInProgress>,
    ) -> AppState {
        let mut state = AppState::new(crate::config::AppConfig::default());
        state.conflict_ops.operations.insert(project_id, operations);
        state
    }

    /// RFC-077 D4: the only case Stop's own enabled state ever allows
    /// through — exactly one operation, at its step.
    #[test]
    fn operation_being_stopped_is_some_with_exactly_one_at_step() {
        let id = ProjectId::new();
        let state = state_with_operations(
            id.clone(),
            vec![OperationInProgress::new(
                GitOperation::Rebase,
                OperationStage::AtStep,
            )],
        );
        assert_eq!(
            operation_being_stopped(&state, &id),
            Some(GitOperation::Rebase)
        );
    }

    /// RFC-077 A1: between its steps, Stop's own control is disabled
    /// (`stop_control_reason`), so this must not report one to stop either.
    #[test]
    fn operation_being_stopped_is_none_between_steps() {
        let id = ProjectId::new();
        let state = state_with_operations(
            id.clone(),
            vec![OperationInProgress::new(
                GitOperation::CherryPick,
                OperationStage::BetweenSteps,
            )],
        );
        assert_eq!(operation_being_stopped(&state, &id), None);
    }

    /// More than one in progress is also a disabled Stop — nothing here to
    /// name as "the" operation being stopped.
    #[test]
    fn operation_being_stopped_is_none_with_more_than_one() {
        let id = ProjectId::new();
        let state = state_with_operations(
            id.clone(),
            vec![
                OperationInProgress::new(GitOperation::Merge, OperationStage::AtStep),
                OperationInProgress::new(GitOperation::Rebase, OperationStage::AtStep),
            ],
        );
        assert_eq!(operation_being_stopped(&state, &id), None);
    }

    #[test]
    fn operation_being_stopped_is_none_with_nothing_cached() {
        let state = AppState::new(crate::config::AppConfig::default());
        assert_eq!(operation_being_stopped(&state, &ProjectId::new()), None);
    }
}

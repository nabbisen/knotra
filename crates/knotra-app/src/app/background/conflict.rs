//! Conflict background completions (RFC-041 D1, Stage 1): conflict file
//! loading and conflict-mutation completion.

use iced::Task;
use knotra_vcs::{VcsAdapter, model::operation::ProjectOperationResult};

use super::shared;
use crate::{
    message::{BackgroundMessage, Message},
    state::{AppState, OperationLeaseId, conflict_ops::ConflictPhase},
};

pub(super) fn conflict_files_loaded(
    state: &mut AppState,
    detail: knotra_vcs::ProjectConflictDetail,
    operations: Vec<knotra_vcs::OperationInProgress>,
) -> Task<Message> {
    let id = detail.project_id.clone();
    state.conflict_ops.cached.insert(id.clone(), detail.clone());
    state.conflict_ops.operations.insert(id.clone(), operations);
    state.conflict_ops.phase = ConflictPhase::Browsing {
        project_id: id,
        detail,
    };
    Task::none()
}

pub(super) fn conflict_operation_completed(
    state: &mut AppState,
    lease_id: OperationLeaseId,
    result: ProjectOperationResult,
    detail: knotra_vcs::ProjectConflictDetail,
    operations: Vec<knotra_vcs::OperationInProgress>,
) -> Task<Message> {
    if !state.operation_interlock.release_if_matches(lease_id) {
        return Task::none();
    }
    let id = detail.project_id.clone();
    let success = result.success;
    let message = if success {
        state.t("plain.resolve.done").to_owned()
    } else {
        state.t("plain.resolve.failed").to_owned()
    };
    state.conflict_ops.cached.insert(id.clone(), detail.clone());
    state.conflict_ops.operations.insert(id.clone(), operations);
    if success {
        state.conflict_ops.phase = ConflictPhase::Browsing {
            project_id: id.clone(),
            detail,
        };
    } else {
        state.conflict_ops.phase = ConflictPhase::Done {
            project_id: id.clone(),
            success,
            message,
            result: Some(result),
        };
    }
    // RFC-077 D1 (Review 349 F2): after a successful Mark done or Stop, the
    // dashboard row updates itself — read this one project's status again,
    // exactly as `ProjectMessage::StatusRefreshRequested` does for a single
    // row's own Refresh, rather than waiting for a full workspace refresh.
    if success && let Some(project) = shared::find_project(state, &id) {
        return Task::perform(
            async move { VcsAdapter::read_project_status(&project).await },
            |s| {
                Message::Background(BackgroundMessage::WorkspaceStatusRefreshed(
                    knotra_vcs::WorkspaceStatus {
                        projects: vec![s],
                        last_refresh: Some(jiff::Timestamp::now()),
                    },
                ))
            },
        );
    }
    Task::none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use knotra_vcs::model::operation::ProjectOperationOutcome;
    use knotra_vcs::{ConflictedFile, Project, ProjectConflictDetail, Workspace};

    use crate::state::OperationOwner;

    fn state_with_project() -> (AppState, Project) {
        let project = Project::new("svc", "/tmp");
        let mut state = AppState::new(crate::config::AppConfig::default());
        let mut workspace = Workspace::new("Demo");
        workspace.projects.push(project.clone());
        state.all_workspaces = vec![workspace];
        state.active_workspace_idx = 0;
        state.workspace = state.all_workspaces.first().cloned();
        (state, project)
    }

    fn operation_result(project: &Project, success: bool) -> ProjectOperationResult {
        ProjectOperationResult {
            project_id: project.id.clone(),
            project_name: Some(project.name.clone()),
            outcome: if success {
                ProjectOperationOutcome::Succeeded
            } else {
                ProjectOperationOutcome::Failed
            },
            success,
            skip_reason: None,
            commands_executed: Vec::new(),
            stdout: String::new(),
            stderr: String::new(),
            exit_code: Some(if success { 0 } else { 1 }),
            error_message: None,
        }
    }

    fn detail_for(project: &Project) -> ProjectConflictDetail {
        ProjectConflictDetail {
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            conflicted_files: Vec::<ConflictedFile>::new(),
            read_error: None,
        }
    }

    /// RFC-077 D1 (Review 349 F2): a successful Mark done or Stop must fire
    /// a real follow-up task (not `Task::none()`) that re-reads this one
    /// project's status, so the row updates itself with no Refresh.
    #[test]
    fn successful_completion_fires_a_single_project_status_refresh() {
        let (mut state, project) = state_with_project();
        let lease_id = state
            .operation_interlock
            .try_acquire(OperationOwner::ConflictMutation)
            .expect("acquire conflict lease");

        let task = conflict_operation_completed(
            &mut state,
            lease_id,
            operation_result(&project, true),
            detail_for(&project),
            Vec::new(),
        );

        assert!(
            task.units() > 0,
            "a successful Mark done/Stop must dispatch a status-refresh task"
        );
        assert!(matches!(
            state.conflict_ops.phase,
            ConflictPhase::Browsing { .. }
        ));
    }

    /// A failed operation leaves the row's stale status alone — the sheet
    /// already shows the failure, and nothing changed on disk to re-read.
    #[test]
    fn failed_completion_fires_no_status_refresh() {
        let (mut state, project) = state_with_project();
        let lease_id = state
            .operation_interlock
            .try_acquire(OperationOwner::ConflictMutation)
            .expect("acquire conflict lease");

        let task = conflict_operation_completed(
            &mut state,
            lease_id,
            operation_result(&project, false),
            detail_for(&project),
            Vec::new(),
        );

        assert_eq!(task.units(), 0);
        assert!(matches!(
            state.conflict_ops.phase,
            ConflictPhase::Done { success: false, .. }
        ));
    }
}

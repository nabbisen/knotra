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

/// RFC-077 D1/D4 (Review 349 F2): a successful Mark done (no stopped
/// operation) shows no banner — the phase moves straight to
/// `Browsing` — but still fires a real follow-up task (not
/// `Task::none()`) that re-reads this one project's status, so the
/// row updates itself with no Refresh.
#[test]
fn successful_mark_done_shows_no_banner_but_still_refreshes() {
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
        None,
    );

    assert!(
        task.units() > 0,
        "a successful Mark done must dispatch a status-refresh task"
    );
    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Browsing { .. }
    ));
}

/// RFC-077 D4: a successful Stop shows the Stopped banner, naming the
/// operation it stopped — and, like Mark done, still refreshes the
/// row's own status.
#[test]
fn successful_stop_shows_the_stopped_outcome_and_still_refreshes() {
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
        Some(GitOperation::Rebase),
    );

    assert!(
        task.units() > 0,
        "a successful Stop must also dispatch a status-refresh task"
    );
    match state.conflict_ops.phase {
        ConflictPhase::Done {
            outcome: crate::state::conflict_ops::ConflictOutcome::Stopped(op),
            ..
        } => assert_eq!(op, GitOperation::Rebase),
        other => panic!("expected Done{{Stopped(Rebase)}}, got {other:?}"),
    }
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
        None,
    );

    assert_eq!(task.units(), 0);
    match state.conflict_ops.phase {
        ConflictPhase::Done {
            outcome: crate::state::conflict_ops::ConflictOutcome::Failed { .. },
            ..
        } => {}
        other => panic!("expected Done{{Failed{{..}}}}, got {other:?}"),
    }
}

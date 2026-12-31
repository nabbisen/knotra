use super::*;
use knotra_vcs::{
    GitOperation, OperationInProgress, OperationStage, Project, ProjectConflictDetail, ProjectId,
    Workspace,
};

use crate::message::ConflictOpsMessage;

fn state_with_operations(project_id: ProjectId, operations: Vec<OperationInProgress>) -> AppState {
    let mut state = AppState::new(crate::config::AppConfig::default());
    state.conflict_ops.operations.insert(project_id, operations);
    state
}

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

/// RFC-089 Amendment A3 D10: `ProjectSelected` must never answer from
/// `conflict_ops.cached` — even a project with a (possibly stale) cached
/// detail goes through `Loading` and a real, freshly dispatched read, not
/// straight to `Browsing` with the old data.
#[test]
fn project_selected_never_answers_from_cached_but_goes_through_loading() {
    let (mut state, project) = state_with_project();
    state.conflict_ops.cached.insert(
        project.id.clone(),
        ProjectConflictDetail {
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            conflicted_files: Vec::new(),
            read_error: None,
        },
    );

    let task = handle_conflict_ops(
        &mut state,
        ConflictOpsMessage::ProjectSelected(project.id.clone()),
    );

    assert!(
        matches!(&state.conflict_ops.phase, ConflictPhase::Loading(id) if *id == project.id),
        "a cached detail must never short-circuit straight to Browsing, got: {:?}",
        state.conflict_ops.phase
    );
    assert!(
        task.units() > 0,
        "selecting a project must dispatch a real read, not Task::none()"
    );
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

use super::*;
use knotra_vcs::{GitOperation, OperationInProgress, OperationStage, ProjectId};

fn state_with_operations(project_id: ProjectId, operations: Vec<OperationInProgress>) -> AppState {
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

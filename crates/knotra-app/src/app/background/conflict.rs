//! Conflict background completions (RFC-041 D1, Stage 1): conflict file
//! loading and conflict-mutation completion.

use iced::Task;
use knotra_vcs::{GitOperation, model::operation::ProjectOperationResult};

use super::shared;
use crate::{
    message::Message,
    state::{
        AppState, OperationLeaseId,
        conflict_ops::{ConflictOutcome, ConflictPhase},
    },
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
    stopped_operation: Option<GitOperation>,
) -> Task<Message> {
    if !state.operation_interlock.release_if_matches(lease_id) {
        return Task::none();
    }
    let id = detail.project_id.clone();
    let success = result.success;
    state.conflict_ops.cached.insert(id.clone(), detail.clone());
    state.conflict_ops.operations.insert(id.clone(), operations);
    state.conflict_ops.phase = match (success, stopped_operation) {
        // RFC-077 D4: a successful Mark done needs no banner — the file
        // leaves the list, and the row updates itself (below) rather than
        // the sheet announcing anything.
        (true, None) => ConflictPhase::Browsing {
            project_id: id.clone(),
            detail,
        },
        // A successful Stop — one whole sentence per operation, named by
        // the view from `GitOperation`, never from its `Display`.
        (true, Some(op)) => ConflictPhase::Done {
            project_id: id.clone(),
            outcome: ConflictOutcome::Stopped(op),
        },
        (false, _) => ConflictPhase::Done {
            project_id: id.clone(),
            outcome: ConflictOutcome::Failed {
                message_key: "plain.resolve.failed",
                result: Some(result),
            },
        },
    };
    // RFC-077 D1 (Review 349 F2): after a successful Mark done or Stop, the
    // dashboard row updates itself — read this one project's status again,
    // the same shared constructor `ProjectMessage::StatusRefreshRequested`
    // uses for a single row's own Refresh, rather than waiting for a full
    // workspace refresh.
    if success {
        return shared::refresh_single_project_status_task(state, &id);
    }
    Task::none()
}

#[cfg(test)]
mod tests;

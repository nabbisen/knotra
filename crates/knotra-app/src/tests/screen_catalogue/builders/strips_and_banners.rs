//! RFC-084 §3's "Strips and banners" row, and the startup banner's `PartlyFellBack`
//! case (`squeeze_guard::scenes()` already gives the `Unreadable` case,
//! "case b", details open).

use crate::config::ConfigRead;
use crate::state::{
    ActivityRetryAction, AppState, LatestOpState, RetryAvailability, UndoableChange,
    UndoableRemoval,
};
use crate::tests::screen_catalogue::entry::{Entry, fixed_time};
use knotra_vcs::OperationId;
use knotra_vcs::model::operation::{
    OperationKind, OperationLog, OperationResult, ProjectOperationOutcome, ProjectOperationResult,
};

fn undo_strip_removed() -> AppState {
    let mut state = crate::tests::make_state();
    let project = crate::tests::make_project("Removed project");
    state.recent_change = Some(UndoableChange::Removed(Box::new(UndoableRemoval {
        project,
        status_snapshot: None,
    })));
    state
}

fn undo_strip_added() -> AppState {
    let mut state = crate::tests::make_state();
    state.recent_change = Some(UndoableChange::Added {
        ids: vec![knotra_vcs::ProjectId::new(), knotra_vcs::ProjectId::new()],
        count: 2,
    });
    state
}

fn result_strip(outcome: ProjectOperationOutcome, retry: RetryAvailability) -> AppState {
    let mut state = crate::tests::make_state();
    let now = fixed_time();
    state.activity.latest = LatestOpState::Completed {
        log: OperationLog {
            result: OperationResult {
                operation_id: OperationId::new(),
                kind: OperationKind::SmartPull,
                started_at: now,
                finished_at: now,
                per_project: vec![ProjectOperationResult {
                    project_id: knotra_vcs::ProjectId::new(),
                    project_name: Some("project-0".to_owned()),
                    outcome: outcome.clone(),
                    success: outcome == ProjectOperationOutcome::Succeeded,
                    skip_reason: None,
                    commands_executed: Vec::new(),
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: Some(0),
                    error_message: None,
                }],
                rollback_attempted: false,
                rollback_succeeded: None,
            },
            recovery_hints: Vec::new(),
        },
        retry,
    };
    state
}

fn result_strip_succeeded() -> AppState {
    result_strip(
        ProjectOperationOutcome::Succeeded,
        RetryAvailability::NotApplicable,
    )
}

fn result_strip_failed_retry_available() -> AppState {
    result_strip(
        ProjectOperationOutcome::Failed,
        RetryAvailability::Available(ActivityRetryAction::FetchFailed {
            source_operation_id: OperationId::new(),
            project_ids: vec![knotra_vcs::ProjectId::new()],
        }),
    )
}

fn result_strip_retry_unavailable(reason: crate::state::RetryUnavailableReason) -> AppState {
    result_strip(
        ProjectOperationOutcome::Failed,
        RetryAvailability::Unavailable(reason),
    )
}

fn startup_banner_case_a_partly_fell_back() -> AppState {
    let mut state = crate::tests::make_state();
    state.config_read = ConfigRead::PartlyFellBack(vec!["theme", "locale"]);
    state.startup_banner_details_open = true;
    state
}

pub(in crate::tests::screen_catalogue) fn entries() -> Vec<Entry> {
    vec![
        Entry::new("undo-strip-removed", undo_strip_removed),
        Entry::new("undo-strip-added", undo_strip_added),
        Entry::new("result-strip-succeeded", result_strip_succeeded),
        Entry::new(
            "result-strip-failed-retry-available",
            result_strip_failed_retry_available,
        ),
        Entry::new("result-strip-retry-unavailable-context-switch", || {
            result_strip_retry_unavailable(crate::state::RetryUnavailableReason::ContextSwitch)
        }),
        Entry::new("result-strip-retry-unavailable-freeze", || {
            result_strip_retry_unavailable(crate::state::RetryUnavailableReason::Freeze)
        }),
        Entry::new("result-strip-retry-unavailable-freeze-rollback", || {
            result_strip_retry_unavailable(crate::state::RetryUnavailableReason::FreezeRollback)
        }),
        Entry::new("result-strip-retry-unavailable-status-refresh", || {
            result_strip_retry_unavailable(crate::state::RetryUnavailableReason::StatusRefresh)
        }),
        Entry::new(
            "startup-banner-case-a-partly-fell-back",
            startup_banner_case_a_partly_fell_back,
        ),
    ]
}

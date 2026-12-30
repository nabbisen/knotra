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

fn result_strip(
    kind: OperationKind,
    outcome: ProjectOperationOutcome,
    retry: RetryAvailability,
) -> AppState {
    let mut state = crate::tests::make_state();
    let now = fixed_time();
    state.activity.latest = LatestOpState::Completed {
        log: OperationLog {
            result: OperationResult {
                operation_id: OperationId::new(),
                kind,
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
        OperationKind::SmartPull,
        ProjectOperationOutcome::Succeeded,
        RetryAvailability::NotApplicable,
    )
}

fn result_strip_failed_retry_available() -> AppState {
    result_strip(
        OperationKind::Fetch,
        ProjectOperationOutcome::Failed,
        RetryAvailability::Available(ActivityRetryAction::FetchFailed {
            source_operation_id: OperationId::new(),
            project_ids: vec![knotra_vcs::ProjectId::new()],
        }),
    )
}

/// RFC-084 Amendment A1 §2: every `RetryUnavailableReason` names a
/// specific operation (its own `i18n_key`'s own wording: "the context
/// switch", "the freeze") -- the strip's own `kind` now matches it,
/// rather than always showing "Smart Pull" regardless of which
/// operation the reason actually belongs to.
fn result_strip_retry_unavailable(reason: crate::state::RetryUnavailableReason) -> AppState {
    use crate::state::RetryUnavailableReason;
    let kind = match reason {
        RetryUnavailableReason::NoEligibleTargets => OperationKind::SmartPull,
        RetryUnavailableReason::ContextSwitch => OperationKind::ContextSwitch,
        RetryUnavailableReason::Freeze => OperationKind::Freeze,
        RetryUnavailableReason::FreezeRollback => OperationKind::FreezeRollback,
        RetryUnavailableReason::StatusRefresh => OperationKind::StatusRefresh,
    };
    result_strip(
        kind,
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

/// RFC-084 Amendment A1 §3: `squeeze_guard`'s own "startup banner, case
/// b, details open" stays as it is, for its own purpose (every banner
/// action at once) -- this catalogue-only entry adds the one missing
/// state, the same case with `startup_banner_details_open` at the
/// banner's own default (closed). `PartlyFellBack`'s "Show details"
/// toggle has no effect either way: `view/startup_banner.rs`'s own
/// `has_details` is true only when `config_read` is `Unreadable` or a
/// workspace is unreadable, never for `PartlyFellBack` alone -- found
/// when this entry, built first against `PartlyFellBack`, drew
/// byte-for-byte the same picture as the existing open one.
fn startup_banner_case_b_details_closed() -> AppState {
    let mut state = crate::tests::make_state();
    state.config_read = ConfigRead::Unreadable("parse error at line 3".to_owned());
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
        Entry::new(
            "startup-banner-case-b-details-closed",
            startup_banner_case_b_details_closed,
        ),
    ]
}

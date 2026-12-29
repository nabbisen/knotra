//! RFC-084 §2's exhaustive matches, one per `knotra-vcs` type the handoff lists.

use super::Coverage;
use knotra_vcs::model::operation::{
    FreezeBlocker, FreezeOutcome, ProjectOperationOutcome, RetryExclusionReason,
    SmartPullSkipReason,
};

pub(in crate::tests::screen_catalogue) fn project_operation_outcome_coverage(
    v: &ProjectOperationOutcome,
) -> Coverage {
    match v {
        ProjectOperationOutcome::Succeeded
        | ProjectOperationOutcome::Failed
        | ProjectOperationOutcome::Skipped => Coverage::ShownBy(&["history-the-list"]),
    }
}

pub(in crate::tests::screen_catalogue) fn retry_exclusion_reason_coverage(
    v: &RetryExclusionReason,
) -> Coverage {
    match v {
        RetryExclusionReason::NotInActiveWorkspace
        | RetryExclusionReason::ProjectPathMissing
        | RetryExclusionReason::UnsupportedRepository
        | RetryExclusionReason::StatusUnavailable => {
            Coverage::ShownBy(&["history-retry-exclusions"])
        }
    }
}

pub(in crate::tests::screen_catalogue) fn smart_pull_skip_reason_coverage(
    v: &SmartPullSkipReason,
) -> Coverage {
    match v {
        SmartPullSkipReason::Deselected
        | SmartPullSkipReason::NoUpstream
        | SmartPullSkipReason::Conflict
        | SmartPullSkipReason::MissingStatus
        | SmartPullSkipReason::ProjectNotFound => {
            Coverage::ShownBy(&["get-latest-plan-with-skip-reasons"])
        }
    }
}

pub(in crate::tests::screen_catalogue) fn freeze_blocker_coverage(v: &FreezeBlocker) -> Coverage {
    match v {
        FreezeBlocker::UnresolvedConflict
        | FreezeBlocker::ReadyToFinish
        | FreezeBlocker::UncommittedChanges
        | FreezeBlocker::NameInUse => Coverage::ShownBy(&["release-point-every-blocker"]),
        FreezeBlocker::Unreadable { .. } => Coverage::ShownBy(&[
            "dialog: freezer ValidationReady, unreadable entry (Cancel, with Show details)",
        ]),
    }
}

pub(in crate::tests::screen_catalogue) fn freeze_outcome_coverage(v: &FreezeOutcome) -> Coverage {
    match v {
        FreezeOutcome::Success => Coverage::ShownBy(&["dialog: freezer Done (Close alone)"]),
        FreezeOutcome::RolledBack => Coverage::ShownBy(&["release-point-done-rolled-back"]),
        FreezeOutcome::RollbackFailed => Coverage::ShownBy(&["release-point-done-rollback-failed"]),
        FreezeOutcome::NothingDone => Coverage::ShownBy(&["release-point-done-nothing-done"]),
    }
}

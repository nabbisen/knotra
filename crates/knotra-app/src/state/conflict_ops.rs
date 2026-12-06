//! Conflict resolution UI state.

use knotra_vcs::{
    GitOperation, OperationInProgress, ProjectConflictDetail, ProjectId,
    model::operation::ProjectOperationResult,
};
use std::collections::HashMap;

/// RFC-077 D4: what `Done` carries, instead of a `success: bool` plus a
/// pre-translated `message: String`. `Failed`'s `message_key` is one of
/// three distinct sentences (`plain.resolve.failed`, the generic one;
/// `plain.resolve.unsupported`; `plain.resolve.stop_unavailable`) — all
/// three ultimately named by the view, from `state.t(message_key)`, so a
/// live locale switch while `Done` is showing still reads correctly
/// (unlike the `String` it replaces, baked in at completion time).
#[derive(Debug, Clone)]
pub enum ConflictOutcome {
    /// A successful Stop — one whole sentence per operation
    /// (`plain.resolve.stopped.<operation>`), never built from
    /// `GitOperation`'s `Display` (that word is for logs).
    Stopped(GitOperation),
    Failed {
        message_key: &'static str,
        result: Option<ProjectOperationResult>,
    },
}

#[derive(Debug, Clone, Default)]
pub enum ConflictPhase {
    #[default]
    Idle,
    /// Loading conflict file list for one project.
    Loading(ProjectId),
    /// Showing file list + actions for one project.
    Browsing {
        project_id: ProjectId,
        detail: ProjectConflictDetail,
    },
    /// RFC-067: confirming "Stop this fix attempt" before it discards the
    /// user's edits. Carries the `Browsing` detail unchanged, so "Keep
    /// fixing" restores the file list exactly as it was, with no reload.
    ConfirmStop {
        project_id: ProjectId,
        detail: ProjectConflictDetail,
    },
    /// A mark-resolved or abort operation is in progress.
    Operating {
        project_id: ProjectId,
        action: String,
    },
    /// Show the operation result.
    Done {
        project_id: ProjectId,
        outcome: ConflictOutcome,
    },
}

#[derive(Debug, Default)]
pub struct ConflictOpsState {
    pub phase: ConflictPhase,
    /// Cached detail per project (invalidated on re-check).
    pub cached: HashMap<ProjectId, ProjectConflictDetail>,
    /// Which Git operations are in progress per project, and how far into
    /// each (Task 146; RFC-077 A1 adds the stage). Fetched at the same
    /// moments `cached` is — every site that inserts into one inserts into
    /// the other, so a project present in `cached` is always present here
    /// too. Read by `view/overlays/conflict.rs` to decide "Stop this fix
    /// attempt"'s enabled state, and "Ready to finish"'s command, without
    /// doing I/O from a view function.
    pub operations: HashMap<ProjectId, Vec<OperationInProgress>>,
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {

    use knotra_vcs::{ConflictMarker, ConflictedFile, ProjectConflictDetail, ProjectId};

    #[test]
    fn conflict_detail_resolved_when_no_files() {
        let detail = ProjectConflictDetail {
            project_id: ProjectId::new(),
            project_name: "svc".to_owned(),
            conflicted_files: vec![],
            read_error: None,
        };
        assert!(detail.is_resolved());
    }

    #[test]
    fn conflict_detail_not_resolved_with_files() {
        let detail = ProjectConflictDetail {
            project_id: ProjectId::new(),
            project_name: "svc".to_owned(),
            conflicted_files: vec![ConflictedFile {
                path: "src/lib.rs".to_owned(),
                marker: ConflictMarker::BothModified,
            }],
            read_error: None,
        };
        assert!(!detail.is_resolved());
        assert_eq!(detail.file_count(), 1);
    }
}

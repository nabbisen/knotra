//! Conflict resolution domain types.

use crate::model::project::ProjectId;
use serde::{Deserialize, Serialize};

/// A Git operation that can be stopped (RFC-026, Task 146).
///
/// Enumerated from git's own source, `wt-status.c`
/// (`wt_status_get_state`/`wt_status_check_rebase`), read at the version the
/// CI runner installs (`ubuntu-latest`'s documented Git 2.56.1, matching the
/// locally installed `git --version`):
///
/// - [`GitOperation::Merge`] — `MERGE_HEAD` (`wt-status.c:1934`).
/// - [`GitOperation::CherryPick`] — `CHERRY_PICK_HEAD` (`wt-status.c:1939-1941`).
/// - [`GitOperation::Revert`] — `REVERT_HEAD` (`wt-status.c:1945-1947`).
/// - [`GitOperation::Rebase`] — `rebase-merge/` (interactive or not,
///   `wt-status.c:1865-1871`), or `rebase-apply/` without
///   `rebase-apply/applying` (`wt-status.c:1855-1864`, the `am` branch below).
/// - [`GitOperation::Am`] — `rebase-apply/applying` present
///   (`wt-status.c:1856-1859`).
///
/// `git bisect` (`BISECT_LOG`, `wt_status_check_bisect`, `wt-status.c:1877-1890`)
/// is deliberately not a variant here: it never leaves a conflicted file for
/// knotra's "needs a choice" state, and the Resolve sheet — the only place
/// "Stop this fix attempt" is shown — never opens for a bisect in progress.
/// `wt_status_get_state` also calls `sequencer_get_last_command` to label a
/// cherry-pick/revert that already finished its last step but has not been
/// cleared (`wt-status.c:1949-1956`, the "sequencer case"); that is a
/// display-only fallback for git's own status text, not a state `--abort`
/// recognises (`git cherry-pick --abort`/`git revert --abort` act on
/// `CHERRY_PICK_HEAD`/`REVERT_HEAD`, not on the sequencer log), so it is not
/// folded into detection here either.
///
/// `#[non_exhaustive]`: `knotra-vcs`'s public API may add a variant without
/// that being a breaking change (Review 337, item G).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum GitOperation {
    Merge,
    CherryPick,
    Revert,
    Rebase,
    Am,
}

impl std::fmt::Display for GitOperation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Merge => write!(f, "merge"),
            Self::CherryPick => write!(f, "cherry-pick"),
            Self::Revert => write!(f, "revert"),
            Self::Rebase => write!(f, "rebase"),
            Self::Am => write!(f, "am"),
        }
    }
}

/// Conflict state of one file in a repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictMarker {
    /// Both sides modified the file (`UU` in git status).
    BothModified,
    /// Deleted by one side, modified by the other (`UD` or `DU`).
    DeleteModify,
    /// Both sides added different content (`AA`).
    BothAdded,
    /// Unspecified conflict.
    Other,
}

impl std::fmt::Display for ConflictMarker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BothModified => write!(f, "both modified"),
            Self::DeleteModify => write!(f, "delete/modify"),
            Self::BothAdded => write!(f, "both added"),
            Self::Other => write!(f, "conflict"),
        }
    }
}

/// A single conflicted file entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConflictedFile {
    /// Repository-relative path.
    pub path: String,
    pub marker: ConflictMarker,
}

/// Conflict state for one project.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProjectConflictDetail {
    pub project_id: ProjectId,
    pub project_name: String,
    pub conflicted_files: Vec<ConflictedFile>,
    pub read_error: Option<String>,
}

impl ProjectConflictDetail {
    pub fn file_count(&self) -> usize {
        self.conflicted_files.len()
    }
    pub fn is_resolved(&self) -> bool {
        self.conflicted_files.is_empty() && self.read_error.is_none()
    }
}

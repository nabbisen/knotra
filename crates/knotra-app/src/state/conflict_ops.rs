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
    /// The last-known detail per project — kept around for `Operating` and
    /// `Done`, which show it while or after a mutation runs (RFC-089
    /// Amendment A3 D10: never read from here to answer `ProjectSelected`
    /// itself; that always re-reads, so Resolve shows what is true now).
    pub cached: HashMap<ProjectId, ProjectConflictDetail>,
    /// Which Git operations are in progress per project, and how far into
    /// each (RFC-077 A1 adds the stage). Fetched at the same
    /// moments `cached` is — every site that inserts into one inserts into
    /// the other, so a project present in `cached` is always present here
    /// too. Read by `view/overlays/conflict.rs` to decide "Stop this fix
    /// attempt"'s enabled state, and "Ready to finish"'s command, without
    /// doing I/O from a view function.
    pub operations: HashMap<ProjectId, Vec<OperationInProgress>>,
    /// RFC-089 Amendment A3 D10: the read currently considered current for
    /// a project, bumped every time a new one is dispatched (`ProjectSelected`,
    /// or a re-read while `Browsing` it). An answer may arrive late — one
    /// is accepted only if its own number still matches the entry here for
    /// that project; an action that starts (a mark/stop request) removes
    /// the entry, making every earlier read old.
    active_read: HashMap<ProjectId, u64>,
    next_read_id: u64,
}

impl ConflictOpsState {
    /// Starts a new read for `project_id`, returning the id to carry
    /// through to its own `ConflictFilesLoaded` answer.
    pub fn start_read(&mut self, project_id: ProjectId) -> u64 {
        self.next_read_id += 1;
        let id = self.next_read_id;
        self.active_read.insert(project_id, id);
        id
    }

    /// Whether `read_id` is still the latest dispatched read for
    /// `project_id`.
    pub fn is_current_read(&self, project_id: &ProjectId, read_id: u64) -> bool {
        self.active_read.get(project_id) == Some(&read_id)
    }

    /// Makes every read dispatched for `project_id` so far old — called
    /// when an action that is not itself a read (a mark or stop request)
    /// starts, so a late answer to a read dispatched before it can never
    /// land afterward.
    pub fn invalidate_reads(&mut self, project_id: &ProjectId) {
        self.active_read.remove(project_id);
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests;

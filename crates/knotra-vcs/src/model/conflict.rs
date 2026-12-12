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
///
/// RFC-077 Amendment A1 (Review 349 F1): `wt_status_get_state` also calls
/// `sequencer_get_last_command` (`wt-status.c:1949-1956`) when neither
/// `CHERRY_PICK_HEAD` nor `REVERT_HEAD` is present — a cherry-pick or revert
/// with more than one step, between two of them: the step that hit a
/// conflict is already resolved and committed, so its own marker file is
/// gone, but the sequencer's own todo list (`sequencer_get_last_command`,
/// `sequencer.c:2886-2906`, reading `.git/sequencer/todo`,
/// `git_path_todo_file`, `sequencer.c:71`) still names the operation by its
/// first remaining step (`pick`/`revert`). This is *not* "display-only": git
/// itself calls it "cherry-pick currently in progress" with a `--continue`
/// hint, and `git cherry-pick --abort`/`git revert --abort` both act on it —
/// clearing the sequencer state (confirmed directly: a two-commit
/// cherry-pick, resolved and committed at the first conflict, still reports
/// `in progress` from `git status`, and `--abort` exits 0, printing "You
/// seem to have moved HEAD. Not rewinding" to say it will not undo the
/// already-committed step). [`OperationStage`] distinguishes the two: `Stop`
/// cannot honestly offer its "discard edits" promise once a step is already
/// committed, so the app disables it in that state rather than running an
/// abort that cannot fully undo the operation.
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

impl GitOperation {
    /// RFC-077 D2: the one command that finishes this operation. Exhaustive
    /// over every variant, in this same crate where `#[non_exhaustive]`
    /// does not force a wildcard arm — a sixth operation is a compile
    /// error here, not a silently wrong command. Not built from
    /// [`Display`](std::fmt::Display) (that word is for logs; see D4's
    /// identical rule for the Stopped sentences): this method owns the
    /// command's wording on its own, so a future change to `Display`'s
    /// wording cannot silently change the command a user is told to run.
    ///
    /// RFC-080 D1: takes `folder` and builds `git -C <folder> <op>
    /// --continue`, not a `cd <folder>` step joined to it with `&&` — this
    /// method has not shipped in a release yet (added after `0.37.0`), so
    /// this is not a breaking signature change for any `knotra-vcs` consumer.
    pub fn finish_command(self, folder: &str) -> String {
        let op = match self {
            Self::Merge => "merge",
            Self::CherryPick => "cherry-pick",
            Self::Revert => "revert",
            Self::Rebase => "rebase",
            Self::Am => "am",
        };
        crate::vcs::command_line::git_command_line(folder, &[op, "--continue"])
    }

    /// RFC-077 D4: the catalog key for the one whole sentence a successful
    /// Stop shows for this operation. Same exhaustiveness reasoning as
    /// [`finish_command`](Self::finish_command) — no wildcard arm, so a
    /// sixth operation is a compile error here rather than a silently
    /// missing sentence.
    pub fn stopped_message_key(self) -> &'static str {
        match self {
            Self::Merge => "plain.resolve.stopped.merge",
            Self::CherryPick => "plain.resolve.stopped.cherry_pick",
            Self::Revert => "plain.resolve.stopped.revert",
            Self::Rebase => "plain.resolve.stopped.rebase",
            Self::Am => "plain.resolve.stopped.am",
        }
    }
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

/// How far into a [`GitOperation`] a project is (RFC-077 Amendment A1) — a
/// separate axis from *which* operation, not a variant folded into
/// [`GitOperation`] itself, since every one of the five operations can be
/// probed for *which* without knowing *how far*, and `Merge`/`Rebase`/`Am`
/// are only ever found [`AtStep`](Self::AtStep) (git's own `wt-status.c`
/// never runs their sequencer fallback — only `CHERRY_PICK_HEAD`/
/// `REVERT_HEAD` have one). Keeping it a separate type lets detection add
/// `Merge`/`Rebase`/`Am` at `AtStep` without a dead `BetweenSteps` arm those
/// three can never reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum OperationStage {
    /// A marker file (`MERGE_HEAD`, `CHERRY_PICK_HEAD`, `REVERT_HEAD`, or a
    /// `rebase-merge`/`rebase-apply` directory) is present. `--abort`
    /// restores the state from before the operation began.
    AtStep,
    /// Only the sequencer's own todo list still names the operation: one or
    /// more of its steps is already committed, so `--abort` cannot restore
    /// the state from before the operation began — it can only clear the
    /// sequencer's own bookkeeping.
    BetweenSteps,
}

/// One [`GitOperation`] in progress, paired with its [`OperationStage`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct OperationInProgress {
    pub operation: GitOperation,
    pub stage: OperationStage,
}

impl OperationInProgress {
    pub fn new(operation: GitOperation, stage: OperationStage) -> Self {
        Self { operation, stage }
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

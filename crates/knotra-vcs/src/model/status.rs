//! Repository status types: the primary data surfaced on the dashboard.

use serde::{Deserialize, Serialize};

use super::project::ProjectId;

/// Which VCS backs this repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VcsKind {
    Git,
    Jujutsu,
}

impl std::fmt::Display for VcsKind {
    // Review 268: "Jujutsu" is the name, as "Git" is a name; `jj` is only
    // the command. On-screen text only — the saved variant name (serde's
    // `Jujutsu`) is unaffected.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VcsKind::Git => write!(f, "Git"),
            VcsKind::Jujutsu => write!(f, "Jujutsu"),
        }
    }
}

/// Stable identity of a repository on disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryIdentity {
    /// Resolved absolute path to the repository root.
    pub path: String,
    /// VCS kind detected at that path.
    pub vcs_kind: VcsKind,
}

/// The user's current "where am I working" position.
///
/// For Git this is a branch name (or a detached-HEAD description).
/// For jj this is a change-id short hash plus an optional bookmark name.
/// The GUI displays the `label` string, which is always populated.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VcsContext {
    /// Human-readable label shown in the dashboard card.
    pub label: String,
    /// Git branch name, if applicable.
    pub branch: Option<String>,
    /// jj change-id (short), if applicable.
    pub jj_change_id: Option<String>,
    /// jj bookmark name, if applicable.
    pub jj_bookmark: Option<String>,
    /// True when HEAD is detached (Git) or the workcopy has no description (jj).
    pub is_detached: bool,
    /// RFC-073 Amendment A6 §2: true when HEAD names a branch that has no
    /// commits yet (`HeadState::Unborn`, endringer 0.33.4 — a fresh
    /// `git init`). The row still follows the files for its tier (an
    /// unborn repo with an untracked file is still "Unsaved work"); this
    /// only changes the *label text* the row displays, since `label` alone
    /// (just the branch name) would be indistinguishable from an ordinary
    /// branch with commits.
    pub unborn: bool,
}

/// Ahead / Behind relative to the upstream remote.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RemoteStatus {
    /// Commits local has that the remote does not.
    pub ahead: u32,
    /// Commits the remote has that local does not.
    pub behind: u32,
    /// Name of the tracked remote, e.g. `origin/main`.
    pub upstream: Option<String>,
}

/// Whether the working tree has uncommitted or untracked content.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkingTreeStatus {
    /// Number of modified / staged / deleted tracked files.
    pub uncommitted_count: u32,
    /// Number of untracked files (not git-ignored).
    pub untracked_count: u32,
}

impl WorkingTreeStatus {
    pub fn is_dirty(&self) -> bool {
        self.uncommitted_count > 0 || self.untracked_count > 0
    }
}

/// Merge / rebase conflict state.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConflictStatus {
    /// True when a Git operation (merge, cherry-pick, revert, rebase or
    /// `am`) is in progress — regardless of whether any file still needs a
    /// choice (RFC-077 D1) — **or** when no operation is in progress but at
    /// least one file is unmerged (RFC-081 D1: a stopped `git stash pop`
    /// leaves files this way with no operation marker). This is "needs a
    /// choice" **or** "ready to finish", not "needs a choice" alone;
    /// [`Self::conflict_count`] tells the two apart.
    pub has_conflict: bool,
    /// For Git (RFC-077 D1): `Some(n)`, the exact count from the same `git
    /// diff --diff-filter=U` the Resolve sheet lists — `Some(0)` with
    /// [`Self::has_conflict`] true is "ready to finish" (an operation is in
    /// progress, but no file is unmerged). `None` for Jujutsu, and for Git
    /// only if the count itself could not be read even though
    /// [`Self::has_conflict`] could be.
    pub conflict_count: Option<u32>,
    /// True when the conflict-detection mechanism was unavailable
    /// (e.g. the `jj` binary is absent for a jj repository, or — RFC-081
    /// D9 S2 — Git's unmerged-file count could not be read while no
    /// operation was in progress, so [`Self::has_conflict`] cannot be
    /// decided). The UI should show "Unknown" rather than "No conflict."
    #[serde(default)]
    pub detection_unavailable: bool,
}

/// Aggregate health of one repository, as displayed in a dashboard card.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectStatus {
    pub project_id: ProjectId,
    pub identity: RepositoryIdentity,
    pub context: Option<VcsContext>,
    pub remote: RemoteStatus,
    pub working_tree: WorkingTreeStatus,
    pub conflict: ConflictStatus,
    /// Wall-clock time this status snapshot was produced.
    pub refreshed_at: jiff::Timestamp,
    /// Short description of the last read error, if the repository could not
    /// be read successfully.
    pub read_error: Option<String>,
}

impl ProjectStatus {
    /// Convenience: is the repository in any kind of unhealthy state?
    pub fn is_healthy(&self) -> bool {
        self.read_error.is_none()
            && !self.conflict.has_conflict
            && !self.working_tree.is_dirty()
            && self.remote.behind == 0
    }

    /// True when there is any local-only content not yet pushed.
    pub fn is_ahead(&self) -> bool {
        self.remote.ahead > 0
    }

    /// True when the remote has commits not yet merged locally.
    pub fn is_behind(&self) -> bool {
        self.remote.behind > 0
    }
}

/// Composite state across an entire workspace.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceStatus {
    /// Ordered list of per-project statuses.
    pub projects: Vec<ProjectStatus>,
    /// Timestamp of the most recent workspace-wide refresh.
    pub last_refresh: Option<jiff::Timestamp>,
}

// ---------------------------------------------------------------------------
// Context listing (branches / change-sets available to switch to)
// ---------------------------------------------------------------------------

/// Typed target used to change a repository's current work area.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContextTarget {
    GitLocalBranch {
        name: String,
    },
    GitRemoteBranch {
        remote: String,
        branch: String,
        full_name: String,
    },
    JjBookmark {
        name: String,
    },
    JjChange {
        id: String,
    },
    Manual {
        vcs_kind: VcsKind,
        input: String,
    },
}

impl ContextTarget {
    pub fn display_target(&self) -> String {
        match self {
            ContextTarget::GitLocalBranch { name }
            | ContextTarget::JjBookmark { name }
            | ContextTarget::Manual { input: name, .. } => name.clone(),
            ContextTarget::GitRemoteBranch { full_name, .. } => full_name.clone(),
            ContextTarget::JjChange { id } => id.clone(),
        }
    }

    pub fn vcs_kind(&self) -> VcsKind {
        match self {
            ContextTarget::GitLocalBranch { .. } | ContextTarget::GitRemoteBranch { .. } => {
                VcsKind::Git
            }
            ContextTarget::JjBookmark { .. } | ContextTarget::JjChange { .. } => VcsKind::Jujutsu,
            ContextTarget::Manual { vcs_kind, .. } => *vcs_kind,
        }
    }

    pub fn is_remote_git_branch(&self) -> bool {
        matches!(self, ContextTarget::GitRemoteBranch { .. })
    }
}

/// One switchable context candidate for a repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextCandidate {
    /// Short human-readable label (branch name, jj change-id + description).
    pub label: String,
    /// Typed target to execute if the user chooses this candidate.
    pub target: ContextTarget,
    /// True when this is the currently active context.
    pub is_current: bool,
}

/// All context candidates for one repository.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextList {
    pub project_id: crate::model::project::ProjectId,
    pub vcs_kind: VcsKind,
    pub candidates: Vec<ContextCandidate>,
    /// Non-fatal warning produced during listing (e.g. detached HEAD).
    pub warning: Option<String>,
}

impl Default for ContextList {
    fn default() -> Self {
        ContextList {
            project_id: crate::model::project::ProjectId::new(),
            vcs_kind: VcsKind::Git,
            candidates: Vec::new(),
            warning: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Stash and worktree detail types (new in Phase migration)
// ---------------------------------------------------------------------------

/// A single stash entry (maps to knotra_vcs-backend StashEntry).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StashEntry {
    pub index: usize,
    /// Short (8-char) hex hash of the stash commit.
    pub commit_id: String,
    pub message: String,
}

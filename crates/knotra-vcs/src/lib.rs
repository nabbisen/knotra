//! `knotra-vcs` — VCS facade for knotra: multi-project `VcsAdapter` + domain model over the published `endringer` crates.

pub mod error;
pub mod model;
pub mod process;
pub mod scan;
pub mod vcs;
pub mod watcher;

pub use endringer_core::types::WorktreeStatus as BackendWorktreeStatus;
pub use error::EndringerError;
pub use model::topology::parse_cargo_toml;
pub use model::{
    changelog::{ChangelogDraft, CommitEntry, ProjectCommits, RecentCommits},
    conflict::{
        ConflictMarker, ConflictedFile, GitOperation, OperationInProgress, OperationStage,
        ProjectConflictDetail,
    },
    operation::{
        ContextSwitchResult, FreezeBlocker, FreezeNote, FreezeOutcome, FreezeProjectResult,
        FreezeResult, FreezeValidation, FreezeValidationEntry, OperationId, OperationLog,
        OperationPlan, OperationResult, RecoveryHint, RecoverySituation, SmartPullDisposition,
        SmartPullPlan, SmartPullPlanEntry, SmartPullProgress,
    },
    project::{Project, ProjectId},
    release_point_name::{NameProblem, release_point_name_problem},
    status::{
        ConflictStatus, ContextCandidate, ContextList, ContextTarget, ProjectStatus, RemoteStatus,
        RepositoryIdentity, VcsContext, VcsKind, WorkingTreeStatus, WorkspaceStatus,
    },
    topology::{DependencyEdge, DependencyGraph, ImpactWarning},
    workspace::{Workspace, WorkspaceId},
};
pub use vcs::adapter::{VcsAdapter, release_point_removal_command};
pub use vcs::jj::jj_resolve_file_command;
pub use watcher::{FsChangeEvent, FsPoller};

#[cfg(test)]
mod tests;

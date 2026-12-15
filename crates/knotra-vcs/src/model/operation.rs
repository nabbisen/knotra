//! Operation planning, execution result, and audit-log types.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::project::ProjectId;

/// Unique identifier for a logged operation.
///
/// RFC-075 stage 4 §2: `Copy` (a `Uuid` already is) — `iced::widget::keyed::
/// Column`'s own `Key` bound requires it, so History's own list can use
/// this id directly as the hint that keeps a row's real focus with it
/// across a reorder or an insertion, rather than letting whichever row
/// slides into its old tree position inherit its focus instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OperationId(pub Uuid);

impl OperationId {
    pub fn new() -> Self {
        OperationId(Uuid::new_v4())
    }
}

impl Default for OperationId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for OperationId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// High-level kind of operation that can be planned and executed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum OperationKind {
    /// Background or manual status refresh.
    StatusRefresh,
    /// `git fetch` / `jj git fetch` for one or more repositories.
    Fetch,
    /// Safe pull including dirty-state detection and optional stash.
    SmartPull,
    /// Branch / context switch for a single repository.
    ContextSwitch,
    /// Atomic freeze: tag / bookmark creation across repositories.
    Freeze,
    /// Rollback of a partial freeze operation.
    FreezeRollback,
}

impl std::fmt::Display for OperationKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OperationKind::StatusRefresh => write!(f, "Status Refresh"),
            OperationKind::Fetch => write!(f, "Fetch"),
            OperationKind::SmartPull => write!(f, "Smart Pull"),
            OperationKind::ContextSwitch => write!(f, "Context Switch"),
            OperationKind::Freeze => write!(f, "Freeze"),
            OperationKind::FreezeRollback => write!(f, "Freeze Rollback"),
        }
    }
}

/// Planned operation before execution; shown to the user for confirmation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationPlan {
    pub id: OperationId,
    pub kind: OperationKind,
    /// Projects included in this operation, in intended execution order.
    pub target_projects: Vec<ProjectId>,
    /// Human-readable description of what will happen.
    pub description: String,
    /// Potential risks or side effects the user should be aware of.
    pub risks: Vec<String>,
}

/// Explicit per-project outcome within a larger operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectOperationOutcome {
    Succeeded,
    Failed,
    Skipped,
}

/// Stable audit reason for a project excluded from an Activity retry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetryExclusionReason {
    NotInActiveWorkspace,
    ProjectPathMissing,
    UnsupportedRepository,
    StatusUnavailable,
}

impl RetryExclusionReason {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotInActiveWorkspace => "retry:not_in_active_workspace",
            Self::ProjectPathMissing => "retry:project_path_missing",
            Self::UnsupportedRepository => "retry:unsupported_repository",
            Self::StatusUnavailable => "retry:status_unavailable",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "retry:not_in_active_workspace" => Some(Self::NotInActiveWorkspace),
            "retry:project_path_missing" => Some(Self::ProjectPathMissing),
            "retry:unsupported_repository" => Some(Self::UnsupportedRepository),
            "retry:status_unavailable" => Some(Self::StatusUnavailable),
            _ => None,
        }
    }

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::NotInActiveWorkspace => "plain.activity.excluded_workspace",
            Self::ProjectPathMissing => "plain.activity.excluded_missing",
            Self::UnsupportedRepository => "plain.activity.excluded_unsupported",
            Self::StatusUnavailable => "plain.activity.excluded_status",
        }
    }
}

impl ProjectOperationOutcome {
    pub fn from_success(success: bool) -> Self {
        if success {
            Self::Succeeded
        } else {
            Self::Failed
        }
    }
}

/// Per-project outcome within a larger operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectOperationResult {
    pub project_id: ProjectId,
    /// Task 103: the project's name as it was when this operation ran —
    /// History shows this (or, failing that, the project's *current* name
    /// looked up by `project_id`, or "removed") instead of the bare
    /// `project_id` a user cannot recognise. `None` only for a log written
    /// before this field existed; every construction site in the app sets
    /// `Some`, never an empty string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_name: Option<String>,
    #[serde(default = "ProjectOperationResult::default_outcome")]
    pub outcome: ProjectOperationOutcome,
    pub success: bool,
    /// RFC-046 D1: a stable [`RetryExclusionReason`] code (`.code()`),
    /// **never rendered UI text**. This value is serialised to disk and
    /// reloaded at startup, so it outlives the locale — and the knotra
    /// version — that produced it; a rendered sentence baked in here would
    /// be permanent, wrong-language history a user cannot fix by changing
    /// their locale later. Readers map a code back to display text through
    /// the catalog at render time (`view.rs`'s `skip_reason_display`),
    /// falling back to the stored value verbatim for a value that predates
    /// this contract (RFC-046 D4) — deliberate forward/backward
    /// compatibility with logs written before this field's contract was
    /// enforced, not an oversight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip_reason: Option<String>,
    /// The VCS command(s) that were executed, for transparency.
    pub commands_executed: Vec<String>,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub error_message: Option<String>,
}

impl ProjectOperationResult {
    fn default_outcome() -> ProjectOperationOutcome {
        ProjectOperationOutcome::Succeeded
    }

    /// Normalize logs written before explicit outcomes existed.
    pub fn effective_outcome(&self) -> ProjectOperationOutcome {
        if self.outcome == ProjectOperationOutcome::Succeeded && !self.success {
            ProjectOperationOutcome::Failed
        } else {
            self.outcome.clone()
        }
    }

    pub fn is_succeeded(&self) -> bool {
        self.effective_outcome() == ProjectOperationOutcome::Succeeded
    }

    pub fn is_failed(&self) -> bool {
        self.effective_outcome() == ProjectOperationOutcome::Failed
    }

    pub fn is_skipped(&self) -> bool {
        self.effective_outcome() == ProjectOperationOutcome::Skipped
    }
}

/// Aggregate result for an entire operation across all target projects.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationResult {
    pub operation_id: OperationId,
    pub kind: OperationKind,
    pub started_at: Timestamp,
    pub finished_at: Timestamp,
    pub per_project: Vec<ProjectOperationResult>,
    pub rollback_attempted: bool,
    pub rollback_succeeded: Option<bool>,
}

impl OperationResult {
    pub fn all_succeeded(&self) -> bool {
        self.per_project.iter().all(|r| r.is_succeeded())
    }

    pub fn any_failed(&self) -> bool {
        self.per_project.iter().any(|r| r.is_failed())
    }

    pub fn failed_projects(&self) -> Vec<&ProjectOperationResult> {
        self.per_project.iter().filter(|r| r.is_failed()).collect()
    }

    pub fn successful_projects(&self) -> Vec<&ProjectOperationResult> {
        self.per_project
            .iter()
            .filter(|r| r.is_succeeded())
            .collect()
    }

    pub fn skipped_projects(&self) -> Vec<&ProjectOperationResult> {
        self.per_project.iter().filter(|r| r.is_skipped()).collect()
    }
}

/// RFC-081 D5: what went wrong, in the user's own language — one variant
/// per case a [`RecoveryHint`] can carry, each naming its own catalog key
/// through [`Self::message_key`]. `#[non_exhaustive]`: a future RFC adds a
/// case here, in this crate, where a non-exhaustive match is a compile
/// error — not a silent fallthrough at every reader across `knotra-app`,
/// the same shape [`crate::model::conflict::GitOperation::stopped_message_key`]
/// already uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum RecoverySituation {
    /// D1 (Git): a stopped restore — the latest changed the same places
    /// the user's stashed work also changed.
    WorkNotRestored,
    /// D1 (Jujutsu): some files need a choice after getting the latest.
    ChoiceNeededAfterUpdate,
    /// D9 S1: knotra's own stash entry is no longer where it was saved.
    WorkNotFound,
    /// D2 (Git): both sides have new commits; `merge --ff-only` refused.
    HistorySplit,
    /// D2/D5: checking the shared source for updates failed.
    FetchFailed,
    /// D2: any other Get latest safely failure.
    GetLatestFailed,
    /// D2: any other Save release point failure.
    ReleasePointNotSaved,
    /// D5: Change work area refused — uncommitted changes appeared after
    /// the plan was built.
    SwitchBlockedByChanges,
    /// D5: Change work area failed.
    SwitchFailed,
    /// D5: undoing (rolling back) a release point failed.
    ReleasePointNotRemoved,
}

impl RecoverySituation {
    /// The catalog key this situation's sentence lives under in both
    /// locales (D1/D2/D5's own tables name these exactly).
    pub fn message_key(self) -> &'static str {
        match self {
            Self::WorkNotRestored => "plain.recovery.work_not_restored",
            Self::ChoiceNeededAfterUpdate => "plain.recovery.choice_needed_after_update",
            Self::WorkNotFound => "plain.recovery.work_not_found",
            Self::HistorySplit => "plain.recovery.history_split",
            Self::FetchFailed => "plain.recovery.fetch_failed",
            Self::GetLatestFailed => "plain.recovery.get_latest_failed",
            Self::ReleasePointNotSaved => "plain.recovery.release_point_not_saved",
            Self::SwitchBlockedByChanges => "plain.recovery.switch_blocked_by_changes",
            Self::SwitchFailed => "plain.recovery.switch_failed",
            Self::ReleasePointNotRemoved => "plain.recovery.release_point_not_removed",
        }
    }
}

/// Hint presented to the user when manual recovery is required.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryHint {
    pub project_id: ProjectId,
    /// Plain-language description of the situation, in English
    /// (developer-written). RFC-081 D3 draws it on screen, always, under
    /// its own failed project — an interim step only: D5/D6-D8 (commit
    /// 4) replace this with [`Self::situation_kind`]'s own
    /// [`RecoverySituation::message_key`] through the catalog, once that
    /// catalog has the texts to look up. Until then this field is the
    /// only sentence there is to show.
    pub situation: String,
    /// RFC-081 D5: which situation this is, so the UI can render it in
    /// the user's own language instead of drawing [`Self::situation`]
    /// (English, developer-written) directly. `None` only for a
    /// [`RecoveryHint`] loaded from a History file written before this
    /// field existed (RFC-081 S6) — never for one newly constructed; a
    /// guard test enforces that every construction site in this crate
    /// sets one.
    #[serde(default)]
    pub situation_kind: Option<RecoverySituation>,
    /// One or more shell commands the user can run to recover.
    pub suggested_commands: Vec<String>,
    /// Documentation link or further reading, if available.
    pub see_also: Option<String>,
}

/// Persisted audit record for one completed operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationLog {
    pub result: OperationResult,
    pub recovery_hints: Vec<RecoveryHint>,
}

// ---------------------------------------------------------------------------
// Smart Pull plan types
// ---------------------------------------------------------------------------

/// Disposition for one project in a Smart Pull plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SmartPullDisposition {
    /// Clean project: fetch + ff-merge.
    Pull,
    /// Dirty project, user chose to stash, merge, then pop.
    StashAndPull,
    /// Dirty project, user chose to fetch only (merge skipped).
    FetchOnly,
    /// Project excluded from this run entirely.
    Excluded,
}

/// Reason an entry is skipped before Smart Pull execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SmartPullSkipReason {
    Deselected,
    NoUpstream,
    Conflict,
    MissingStatus,
    ProjectNotFound,
}

impl SmartPullSkipReason {
    pub fn i18n_key(&self) -> &'static str {
        match self {
            SmartPullSkipReason::Deselected => "plain.get_latest.note_not_selected",
            SmartPullSkipReason::NoUpstream => "plain.get_latest.note_no_upstream",
            SmartPullSkipReason::Conflict => "plain.get_latest.note_needs_choice",
            SmartPullSkipReason::MissingStatus => "plain.get_latest.note_status_missing",
            SmartPullSkipReason::ProjectNotFound => "plain.get_latest.note_project_not_found",
        }
    }

    /// Task 144 §3: the same stable-code shape `RetryExclusionReason`
    /// already uses (`code()`/`from_code()`) for a `ProjectOperationResult
    /// .skip_reason: Option<String>` written from a detached background
    /// task that has no `AppState`/`Catalog` to translate through. Before
    /// this, `app/sync.rs`'s own `smart_pull_skip_reason_text` wrote
    /// hard-coded English straight into that field — untranslated even in
    /// the Japanese UI, since `view.rs`'s `skip_reason_display` only ever
    /// recognised a `retry:` code and fell through to the stored value
    /// verbatim for anything else.
    pub fn code(&self) -> &'static str {
        match self {
            SmartPullSkipReason::Deselected => "skip:deselected",
            SmartPullSkipReason::NoUpstream => "skip:no_upstream",
            SmartPullSkipReason::Conflict => "skip:conflict",
            SmartPullSkipReason::MissingStatus => "skip:missing_status",
            SmartPullSkipReason::ProjectNotFound => "skip:project_not_found",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "skip:deselected" => Some(Self::Deselected),
            "skip:no_upstream" => Some(Self::NoUpstream),
            "skip:conflict" => Some(Self::Conflict),
            "skip:missing_status" => Some(Self::MissingStatus),
            "skip:project_not_found" => Some(Self::ProjectNotFound),
            _ => None,
        }
    }
}

/// Pre-execution plan for a Smart Pull operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartPullPlan {
    pub id: OperationId,
    /// Per-project dispositions, in execution order.
    pub entries: Vec<SmartPullPlanEntry>,
}

/// One entry in a `SmartPullPlan`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartPullPlanEntry {
    pub project_id: ProjectId,
    pub project_name: String,
    pub is_dirty: bool,
    pub has_conflict: bool,
    pub skip_reason: Option<SmartPullSkipReason>,
    pub disposition: SmartPullDisposition,
}

impl SmartPullPlan {
    /// True when no project will undergo a merge (nothing to do).
    pub fn is_noop(&self) -> bool {
        self.entries.iter().all(|e| {
            matches!(
                e.disposition,
                SmartPullDisposition::FetchOnly | SmartPullDisposition::Excluded
            )
        })
    }

    pub fn pull_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| {
                matches!(
                    e.disposition,
                    SmartPullDisposition::Pull | SmartPullDisposition::StashAndPull
                )
            })
            .count()
    }

    pub fn excluded_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.disposition == SmartPullDisposition::Excluded)
            .count()
    }

    /// RFC-074 Stage 1 D2: projects that will only check for updates, not
    /// get the latest — the plan's summary line's own third count.
    pub fn fetch_only_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.disposition == SmartPullDisposition::FetchOnly)
            .count()
    }
}

/// Progress event emitted during Smart Pull execution (one per project).
#[derive(Debug, Clone)]
pub struct SmartPullProgress {
    pub project_id: ProjectId,
    pub project_name: String,
    pub result: ProjectOperationResult,
    pub recovery_hint: Option<RecoveryHint>,
}

// ---------------------------------------------------------------------------
// Context switch result
// ---------------------------------------------------------------------------

/// Result of a single context-switch operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextSwitchResult {
    pub project_id: ProjectId,
    pub project_name: String,
    /// The target context the switch was attempted to.
    pub target: String,
    pub operation_result: ProjectOperationResult,
    pub recovery_hint: Option<RecoveryHint>,
}

// ---------------------------------------------------------------------------
// Freezer (static-point creation) types
// ---------------------------------------------------------------------------

/// A reason a project cannot be included in a freeze (RFC-065 D2).
///
/// Owned by `knotra-vcs`, not parsed back from a producer's own diagnostic
/// string the way the pre-RFC-065 view did — that let a Jujutsu "bookmark
/// … already exists" fall through to a generic "Needs help" message, since
/// the view's substring match only knew the word `tag`. `Unreadable`'s
/// `reason` carries the diagnostic that explains *it*, and only it, so a
/// reason can never be read as describing a different blocker.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FreezeBlocker {
    /// The working copy has an unresolved merge/rebase conflict: at least
    /// one file still needs a choice (`conflict_count` is `None` or > 0).
    UnresolvedConflict,
    /// RFC-073 A8 handoff §1: the merge/rebase conflict's own files are all
    /// marked done (`conflict_count` is exactly `Some(0)`) — one command
    /// left to run in the user's own Git/Jujutsu tool, not a choice left to
    /// make. The same condition as `knotra-app`'s own
    /// `state::dashboard::conflict_is_ready_to_finish`, computed here from
    /// the same two fields rather than shared across the crate boundary.
    ReadyToFinish,
    /// The working copy has uncommitted changes.
    UncommittedChanges,
    /// A Git tag or Jujutsu bookmark with this release name already exists.
    NameInUse,
    /// The repository is missing, could not be opened, or a probe needed to
    /// answer one of the other variants failed — the diagnostic names which.
    Unreadable { reason: String },
}

/// A non-blocking fact about a project worth telling the user (RFC-065 D2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FreezeNote {
    /// `n` files are untracked and so will not be part of the release point
    /// (Git only — Jujutsu snapshots new files automatically).
    UntrackedFiles(usize),
}

/// Per-project pre-execution validation result.
///
/// Every entry is a project **selected** for this freeze — `validate_freeze`
/// (RFC-065 D1) never opens or reports on an unselected project, so there is
/// no `included` field left to carry: it could only ever be `true`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FreezeValidationEntry {
    pub project_id: ProjectId,
    pub project_name: String,
    /// Non-fatal diagnostic notes for the user (e.g. untracked file count).
    pub notes: Vec<FreezeNote>,
    /// Reasons the project cannot be frozen (blocks execution).
    pub blockers: Vec<FreezeBlocker>,
}

impl FreezeValidationEntry {
    /// An entry whose project could not be checked (RFC-065 A1.1): the only
    /// blocker is `Unreadable`, carrying `reason`, and nothing else is
    /// reported, since no other probe's result can be trusted.
    pub fn unreadable(project_id: ProjectId, project_name: String, reason: String) -> Self {
        Self {
            project_id,
            project_name,
            notes: Vec::new(),
            blockers: vec![FreezeBlocker::Unreadable { reason }],
        }
    }

    /// True when this project blocks execution.
    pub fn is_blocked(&self) -> bool {
        !self.blockers.is_empty()
    }

    /// True when this project can be frozen.
    pub fn ready(&self) -> bool {
        !self.is_blocked()
    }
}

/// Pre-execution validation across all selected projects.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FreezeValidation {
    pub freeze_name: String,
    pub entries: Vec<FreezeValidationEntry>,
}

impl FreezeValidation {
    /// True when every entry is ready — every entry is already part of the
    /// selection (RFC-065 D1), so there is no `included` filter left to
    /// apply here either.
    pub fn all_ready(&self) -> bool {
        self.entries.iter().all(|e| !e.is_blocked())
    }

    pub fn blocked_count(&self) -> usize {
        self.entries.iter().filter(|e| e.is_blocked()).count()
    }

    pub fn ready_count(&self) -> usize {
        self.entries.iter().filter(|e| e.ready()).count()
    }
}

/// Outcome of freezing one project.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FreezeProjectResult {
    pub project_id: ProjectId,
    pub project_name: String,
    pub success: bool,
    pub commands_executed: Vec<String>,
    pub stdout: String,
    pub stderr: String,
    /// True when a rollback was attempted for this project.
    pub rollback_attempted: bool,
    /// True when the rollback succeeded (only meaningful when `rollback_attempted`).
    pub rollback_succeeded: Option<bool>,
    pub recovery_hint: Option<RecoveryHint>,
    /// RFC-073 A8 handoff Amendment A4 §2: a reason with no command output
    /// at all (no repository found at this project's path) left `stderr`
    /// empty and the reason unrecorded anywhere on this type — "Show
    /// details" had nothing to show for exactly that failure. Set from the
    /// underlying operation's own `error_message` for every result, whether
    /// or not `stderr` is also empty (Amendment A5 §3, Review 374: this
    /// field itself is never conditional on `stderr`); it is the Save
    /// release point window that prefers `stderr`'s first line and falls
    /// back to this field only when that is empty.
    pub error_message: Option<String>,
}

/// Aggregate result for a complete freeze operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FreezeResult {
    pub freeze_name: String,
    pub project_results: Vec<FreezeProjectResult>,
    /// Overall outcome.
    pub outcome: FreezeOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FreezeOutcome {
    /// All projects tagged successfully.
    Success,
    /// Some projects failed; rollback succeeded for all that had been tagged.
    RolledBack,
    /// Some projects failed and rollback itself partially or fully failed.
    RollbackFailed,
    /// All projects excluded or nothing to do.
    NothingDone,
}

impl FreezeResult {
    pub fn success_count(&self) -> usize {
        self.project_results.iter().filter(|r| r.success).count()
    }
    pub fn failed_count(&self) -> usize {
        self.project_results.iter().filter(|r| !r.success).count()
    }
    pub fn rollback_partial_failure(&self) -> bool {
        self.project_results
            .iter()
            .any(|r| r.rollback_attempted && r.rollback_succeeded == Some(false))
    }
    pub fn recovery_hints(&self) -> Vec<&RecoveryHint> {
        self.project_results
            .iter()
            .filter_map(|r| r.recovery_hint.as_ref())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_exclusion_code_survives_operation_log_json_round_trip() {
        let reason = RetryExclusionReason::ProjectPathMissing;
        let now = Timestamp::now();
        let log = OperationLog {
            result: OperationResult {
                operation_id: OperationId::new(),
                kind: OperationKind::Fetch,
                started_at: now,
                finished_at: now,
                per_project: vec![ProjectOperationResult {
                    project_id: ProjectId::new(),
                    project_name: Some("test-project".to_owned()),
                    outcome: ProjectOperationOutcome::Skipped,
                    success: true,
                    skip_reason: Some(reason.code().to_owned()),
                    commands_executed: Vec::new(),
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: None,
                    error_message: None,
                }],
                rollback_attempted: false,
                rollback_succeeded: None,
            },
            recovery_hints: Vec::new(),
        };

        let json = serde_json::to_string(&log).expect("serialize operation log");
        let decoded: OperationLog = serde_json::from_str(&json).expect("deserialize operation log");
        assert_eq!(
            decoded.result.per_project[0]
                .skip_reason
                .as_deref()
                .and_then(RetryExclusionReason::from_code),
            Some(reason)
        );
    }

    /// Task 144 §3: `SmartPullSkipReason`'s own `code()`/`from_code()`
    /// pair, the same stable-code round trip the test above already
    /// covers for `RetryExclusionReason` — every variant's code resolves
    /// back to itself, and no variant's code collides with another's.
    #[test]
    fn every_smart_pull_skip_reason_code_round_trips() {
        let all = [
            SmartPullSkipReason::Deselected,
            SmartPullSkipReason::NoUpstream,
            SmartPullSkipReason::Conflict,
            SmartPullSkipReason::MissingStatus,
            SmartPullSkipReason::ProjectNotFound,
        ];
        let mut codes = std::collections::HashSet::new();
        for reason in &all {
            assert!(
                codes.insert(reason.code()),
                "duplicate code: {}",
                reason.code()
            );
            assert_eq!(
                SmartPullSkipReason::from_code(reason.code()),
                Some(reason.clone())
            );
        }
        assert_eq!(
            SmartPullSkipReason::from_code("retry:project_path_missing"),
            None
        );
    }

    fn sample_project_operation_result(project_name: Option<String>) -> ProjectOperationResult {
        ProjectOperationResult {
            project_id: ProjectId::new(),
            project_name,
            outcome: ProjectOperationOutcome::Succeeded,
            success: true,
            skip_reason: None,
            commands_executed: vec!["git fetch".to_owned()],
            stdout: String::new(),
            stderr: String::new(),
            exit_code: Some(0),
            error_message: None,
        }
    }

    /// Task 103: a new result's `project_name` survives a JSON round trip —
    /// the common case, any log written from this version of knotra on.
    #[test]
    fn project_name_round_trips_when_present() {
        let result = sample_project_operation_result(Some("dirty-1".to_owned()));

        let json = serde_json::to_string(&result).expect("serialize");
        let decoded: ProjectOperationResult = serde_json::from_str(&json).expect("deserialize");

        assert_eq!(decoded.project_name.as_deref(), Some("dirty-1"));
    }

    /// Task 103: a log JSON written before this field existed has no
    /// `project_name` key at all — `#[serde(default)]` must still load it
    /// as `None`, not fail to parse and not invent an empty string.
    #[test]
    fn a_log_without_the_project_name_key_loads_as_none() {
        let result = sample_project_operation_result(None);
        let mut json = serde_json::to_value(&result).expect("serialize to value");
        // `project_name: None` is already omitted by `skip_serializing_if`
        // (confirmed by this assertion, not assumed), so removing it again
        // here is a no-op in practice — kept anyway so this test still
        // proves the loading behaviour even if that attribute is ever
        // dropped by accident.
        assert!(
            json.get("project_name").is_none(),
            "a None project_name must already be omitted, not written as null"
        );
        json.as_object_mut().expect("object").remove("project_name");

        let decoded: ProjectOperationResult =
            serde_json::from_value(json).expect("deserialize a pre-Task-103 record");

        assert_eq!(decoded.project_name, None);
    }
}

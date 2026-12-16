//! Sync Center UI state.

use knotra_vcs::{
    OperationId, ProjectId, WorkspaceId, WorkspaceStatus,
    model::operation::{
        ProjectOperationOutcome, RecoveryHint, SmartPullDisposition, SmartPullPlan,
        SmartPullPlanEntry, SmartPullProgress, SmartPullSkipReason,
    },
};

use super::{OperationLeaseId, RetryExclusion};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RetryPreparationId(pub u64);

#[derive(Debug, Clone)]
pub struct SmartPullRetryPreparation {
    pub id: RetryPreparationId,
    pub workspace_id: WorkspaceId,
    pub source_operation_id: OperationId,
    pub lease_id: OperationLeaseId,
    pub eligible_ids: Vec<ProjectId>,
    pub exclusions: Vec<RetryExclusion>,
}

// ---------------------------------------------------------------------------
// Sync Center phase
// ---------------------------------------------------------------------------

/// The current phase of the Sync Center workflow.
#[derive(Debug, Clone, Default)]
pub enum SyncPhase {
    /// Idle — waiting for the user to select an operation.
    #[default]
    Idle,
    /// A bulk fetch is running.
    FetchRunning {
        operation_id: OperationId,
        lease_id: OperationLeaseId,
        started_at: jiff::Timestamp,
        total: usize,
        done: usize,
        completed: Vec<ProjectOutcome>,
        operation_results: Vec<knotra_vcs::model::operation::ProjectOperationResult>,
    },
    /// Computing the Smart Pull plan (checking dirty states).
    Planning,
    /// Refreshing current status for a correlated Activity retry review.
    RetryPreparing,
    /// Retry status collection failed for every eligible project.
    RetryPreparationFailed,
    /// Plan ready — awaiting user confirmation.
    AwaitingConfirm(SmartPullPlan),
    /// Smart Pull in progress — collecting streaming results.
    PullRunning {
        plan: SmartPullPlan,
        lease_id: OperationLeaseId,
        started_at: jiff::Timestamp,
        completed: Vec<SmartPullProgress>,
    },
    /// Operation finished — show results.
    Done(SyncResult),
}

/// Aggregate result shown after an operation completes.
#[derive(Debug, Clone)]
pub struct SyncResult {
    pub per_project: Vec<ProjectOutcome>,
}

#[derive(Debug, Clone)]
pub struct ProjectOutcome {
    pub project_name: String,
    pub outcome: ProjectOperationOutcome,
    pub skip_reason: Option<String>,
    pub commands_executed: Vec<String>,
    pub stderr: String,
    /// RFC-081 D3: carried through so Get latest's own result rows can
    /// show a failed project's step — `view::reason_line`'s fallback
    /// when `stderr` has nothing usable.
    pub error_message: Option<String>,
    /// RFC-081 D3: a failed project's step, shown always under its own
    /// row (never gated behind Show details) — before this field, the
    /// hint `progress.recovery_hint` carried was dropped before it ever
    /// reached this type, even though `SyncPhase::PullRunning`'s own
    /// completion collected it into the `OperationLog`'s
    /// `recovery_hints` for History.
    pub recovery_hint: Option<RecoveryHint>,
}

impl SyncResult {
    pub fn success_count(&self) -> usize {
        self.per_project
            .iter()
            .filter(|p| p.outcome == ProjectOperationOutcome::Succeeded)
            .count()
    }
    pub fn fail_count(&self) -> usize {
        self.per_project
            .iter()
            .filter(|p| p.outcome == ProjectOperationOutcome::Failed)
            .count()
    }
    pub fn skipped_count(&self) -> usize {
        self.per_project
            .iter()
            .filter(|p| p.outcome == ProjectOperationOutcome::Skipped)
            .count()
    }
}

// ---------------------------------------------------------------------------
// Sync Center state
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct SyncCenterState {
    /// Per-project inclusion toggle (true = included).
    pub project_selection: std::collections::HashMap<ProjectId, bool>,
    /// Disposition overrides set by the user in the plan view.
    pub disposition_overrides: std::collections::HashMap<ProjectId, SmartPullDisposition>,
    pub phase: SyncPhase,
    /// RFC-0009: project ids pre-populated from dashboard selection.
    pub selected_project_ids: std::collections::HashSet<knotra_vcs::ProjectId>,
    pub retry_preparation: Option<SmartPullRetryPreparation>,
    pub retry_exclusions: Vec<RetryExclusion>,
    next_retry_preparation_id: u64,
    /// RFC-074 Amendment A2 D7: which projects' last-built plan showed
    /// `remote.behind > 0`. Filled by [`Self::build_plan`] and frozen at
    /// that moment — a background refresh while the plan is awaiting
    /// confirmation must not make a row's words, or the summary line's
    /// count, change out from under the user, or disagree with each
    /// other. `knotra-vcs`'s own `SmartPullPlanEntry` cannot carry this
    /// (it is a published struct; a new public field would break its
    /// users' struct literals), so it lives here instead.
    pub updates_known: std::collections::HashSet<ProjectId>,
}

impl SyncCenterState {
    pub fn next_retry_preparation_id(&mut self) -> RetryPreparationId {
        self.next_retry_preparation_id = self.next_retry_preparation_id.wrapping_add(1).max(1);
        RetryPreparationId(self.next_retry_preparation_id)
    }

    /// RFC-074 Amendment A2 D7 — the one function the rows, the summary
    /// line, and every test use to tell a `Pull` entry with updates known
    /// ("Get latest") apart from one with none known yet ("Check, then
    /// get anything new").
    pub fn has_updates_known(&self, id: &ProjectId) -> bool {
        self.updates_known.contains(id)
    }

    pub fn set_selection(
        &mut self,
        projects: &[knotra_vcs::Project],
        selected: &std::collections::HashSet<ProjectId>,
    ) {
        self.project_selection.clear();
        for p in projects {
            self.project_selection
                .insert(p.id.clone(), selected.contains(&p.id));
        }
    }

    pub fn is_selected(&self, id: &ProjectId) -> bool {
        *self.project_selection.get(id).unwrap_or(&true)
    }

    pub fn selected_ids(&self) -> Vec<ProjectId> {
        self.project_selection
            .iter()
            .filter(|(_, v)| **v)
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Build a Smart Pull plan from the current workspace status + user selections.
    pub fn build_plan(
        &mut self,
        projects: &[knotra_vcs::Project],
        workspace_status: Option<&WorkspaceStatus>,
    ) -> SmartPullPlan {
        use knotra_vcs::OperationId;

        let statuses = workspace_status
            .map(|ws| ws.projects.as_slice())
            .unwrap_or(&[]);

        // RFC-074 Amendment A2 D7: taken now, frozen for this plan — see
        // `updates_known`'s own doc comment for why this must happen here
        // rather than being read live later.
        self.updates_known.clear();
        for p in projects {
            if statuses
                .iter()
                .any(|s| s.project_id == p.id && s.is_behind())
            {
                self.updates_known.insert(p.id.clone());
            }
        }

        let entries: Vec<SmartPullPlanEntry> = projects
            .iter()
            .map(|p| {
                let selected = self.is_selected(&p.id);
                let status = statuses.iter().find(|s| s.project_id == p.id);
                let is_dirty = status.map(|s| s.working_tree.is_dirty()).unwrap_or(false);
                let has_conflict = status.map(|s| s.conflict.has_conflict).unwrap_or(false);
                let detection_unavailable = status
                    .map(|s| s.conflict.detection_unavailable)
                    .unwrap_or(false);
                let has_upstream = status.and_then(|s| s.remote.upstream.as_ref()).is_some();

                // RFC-081 D9 S2: a choice and an unknown state come before
                // any override — an override must never reach a project
                // that needs a choice, or whose state is unknown, so it is
                // checked here, after those two, not before them as it was
                // before this RFC.
                let (disposition, skip_reason) = if !selected {
                    (
                        SmartPullDisposition::Excluded,
                        Some(SmartPullSkipReason::Deselected),
                    )
                } else if status.is_none() {
                    (
                        SmartPullDisposition::Excluded,
                        Some(SmartPullSkipReason::MissingStatus),
                    )
                } else if detection_unavailable {
                    // Same skip reason/text as "no status" — the project's
                    // conflict state could not be read, which is no safer
                    // a basis for an override than no status at all.
                    (
                        SmartPullDisposition::Excluded,
                        Some(SmartPullSkipReason::MissingStatus),
                    )
                } else if has_conflict {
                    (
                        SmartPullDisposition::Excluded,
                        Some(SmartPullSkipReason::Conflict),
                    )
                } else if let Some(d) = self.disposition_overrides.get(&p.id) {
                    (d.clone(), None)
                } else if status.is_some_and(would_pull) {
                    // RFC-074 Stage 3: the shared "would this resolve to
                    // Pull" fact, checked before the specific skip reasons
                    // below so a row's own button (which only ever asks
                    // this one question) can never disagree with the plan.
                    (SmartPullDisposition::Pull, None)
                } else if !has_upstream {
                    (
                        SmartPullDisposition::Excluded,
                        Some(SmartPullSkipReason::NoUpstream),
                    )
                } else {
                    (SmartPullDisposition::FetchOnly, None)
                };

                SmartPullPlanEntry {
                    project_id: p.id.clone(),
                    project_name: p.name.clone(),
                    is_dirty,
                    has_conflict,
                    skip_reason,
                    disposition,
                }
            })
            .collect();

        SmartPullPlan {
            id: OperationId::new(),
            entries,
        }
    }
}

/// RFC-074 Stage 3 D3: true when a selected project with this status, and
/// no disposition override, would resolve to `Pull` — a clean work area,
/// no conflict, and a shared source. Shared between [`SyncCenterState::
/// build_plan`]'s own disposition logic (above) and a dashboard row's own
/// "Get latest safely" button (`view/dashboard/row.rs`), so the button and
/// the plan can never disagree about which projects qualify.
pub fn would_pull(status: &knotra_vcs::ProjectStatus) -> bool {
    !status.conflict.has_conflict
        && status.remote.upstream.is_some()
        && !status.working_tree.is_dirty()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests;

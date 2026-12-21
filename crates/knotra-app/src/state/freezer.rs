//! Freezer screen state.

use std::collections::HashSet;

use knotra_vcs::{FreezeResult, FreezeValidation, ImpactWarning, ProjectId};

use super::OperationLeaseId;

// ---------------------------------------------------------------------------
// Phase FSM
// ---------------------------------------------------------------------------

/// The active phase of the Freezer workflow.
#[derive(Debug, Clone, Default)]
pub enum FreezerPhase {
    /// Idle — user is entering the freeze name and selecting projects.
    #[default]
    Idle,
    /// Validation in progress.
    Validating { lease_id: OperationLeaseId },
    /// Validation complete — awaiting user confirmation.
    ValidationReady(FreezeValidation),
    /// Execution in progress.
    Executing,
    /// Execution complete — show result.
    Done(FreezeResult),
}

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct FreezerState {
    pub phase: FreezerPhase,
    /// When the current execution phase started. Used for operation history.
    pub execution_started_at: Option<jiff::Timestamp>,
    /// The name of the freeze point (tag / bookmark name).
    pub freeze_name: String,
    /// Optional annotation message. Empty = lightweight tag.
    pub tag_message: String,
    /// RFC-044 D1: impact warnings for the current `ValidationReady`,
    /// computed once at validation time from the freeze selection —
    /// not `FreezeValidation`'s own payload (R8 forbids reshaping that;
    /// `tests.rs` constructs it as a plain tuple in several places), and
    /// not a whole-workspace cache on `TopologyState` (that shape is what
    /// went stale before). Set in lockstep with `phase` entering
    /// `ValidationReady`, cleared wherever `phase` leaves it.
    pub impact_warnings: Vec<ImpactWarning>,
    /// Whether topology data existed to check against for the current
    /// `ValidationReady`. `false` is "not checked" — distinct from `true`
    /// with `impact_warnings` empty, "checked, found nothing" (RFC-044 R3).
    pub topology_checked: bool,
    /// Per-project inclusion: true = include in freeze.
    pub project_selection: std::collections::HashMap<ProjectId, bool>,
}

impl FreezerState {
    /// Initialise project selection from workspace (all included by default).
    pub fn init_selection(&mut self, project_ids: &[ProjectId]) {
        for id in project_ids {
            self.project_selection.entry(id.clone()).or_insert(true);
        }
        // Remove stale entries.
        let id_set: HashSet<_> = project_ids.iter().collect();
        self.project_selection.retain(|id, _| id_set.contains(id));
    }

    pub fn selected_ids(&self) -> HashSet<ProjectId> {
        self.project_selection
            .iter()
            .filter(|(_, v)| **v)
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// RFC-081 D4: the first rule the name breaks, the same one-way check
    /// (`knotra_vcs::release_point_name_problem`) Save release point
    /// itself refuses on (S3) — so the field never accepts a name Save
    /// would then refuse.
    pub fn freeze_name_problem(&self) -> Option<knotra_vcs::NameProblem> {
        knotra_vcs::release_point_name_problem(self.freeze_name.trim())
    }

    pub fn freeze_name_is_valid(&self) -> bool {
        self.freeze_name_problem().is_none()
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests;

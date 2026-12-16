//! Changelog aggregation screen state.

use knotra_vcs::{ChangelogDraft, ProjectId};

#[derive(Debug, Clone, Default)]
pub enum ChangelogPhase {
    #[default]
    Idle,
    /// Collecting commits across projects.
    Collecting,
    /// Draft ready for review / copy.
    Ready(ChangelogDraft),
}

#[derive(Debug, Default)]
pub struct ChangelogState {
    /// The "since" reference (tag or commit hash) for the Changelog modal.
    pub since_ref: String,
    pub phase: ChangelogPhase,
    /// Per-project inclusion.
    pub project_selection: std::collections::HashMap<ProjectId, bool>,
    /// Latest in-flight collection request. Used to ignore stale async results.
    pub active_request_id: Option<u64>,
    next_request_id: u64,
}

impl ChangelogState {
    pub fn selected_ids(&self) -> Vec<ProjectId> {
        self.project_selection
            .iter()
            .filter(|(_, v)| **v)
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn is_ready_to_collect(&self) -> bool {
        !self.since_ref.trim().is_empty() && self.project_selection.values().any(|&v| v)
    }

    pub fn begin_collection(&mut self) -> u64 {
        self.next_request_id = self.next_request_id.saturating_add(1);
        let request_id = self.next_request_id;
        self.active_request_id = Some(request_id);
        self.phase = ChangelogPhase::Collecting;
        request_id
    }

    pub fn invalidate_collection(&mut self) {
        self.active_request_id = None;
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests;

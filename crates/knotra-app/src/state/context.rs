//! Context Operations screen state.

use knotra_vcs::{ContextCandidate, ContextList, ContextSwitchResult, ContextTarget, ProjectId};

// ---------------------------------------------------------------------------
// Phase enum
// ---------------------------------------------------------------------------

/// The active phase of the Context Operations workflow.
#[derive(Debug, Clone, Default)]
pub enum ContextPhase {
    /// No project selected; waiting for the user to pick one.
    #[default]
    Idle,
    /// Loading the branch/changeset list for the selected project.
    LoadingList(ProjectId),
    /// List is ready; user is browsing candidates.
    BrowsingList {
        project_id: ProjectId,
        list: ContextList,
        /// Filter text typed by the user.
        search: String,
    },
    /// User chose a target; showing the confirmation dialog.
    ConfirmSwitch {
        project_id: ProjectId,
        project_name: String,
        target: ContextTarget,
        target_label: String,
        /// True when the working tree was detected as dirty.
        is_dirty: bool,
        disabled_reason_key: Option<&'static str>,
    },
    /// Switch in progress.
    Switching { target_label: String },
    /// Switch completed — show result.
    Done(ContextSwitchResult),
}

// ---------------------------------------------------------------------------
// State struct
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct ContextOpsState {
    pub phase: ContextPhase,
    /// Context lists cached per project (invalidated on switch / refresh).
    pub cached_lists: std::collections::HashMap<ProjectId, ContextList>,
    /// RFC-075 stage 3 §4: which candidate ↓/↑ has highlighted, if any —
    /// the same second-cursor-beside-real-focus design as
    /// [`crate::state::PaletteState::highlighted`].
    pub highlighted: Option<usize>,
}

impl ContextOpsState {
    /// Return filtered candidates for the currently browsed project.
    pub fn filtered_candidates(&self) -> Vec<&ContextCandidate> {
        if let ContextPhase::BrowsingList { list, search, .. } = &self.phase {
            let q = search.to_lowercase();
            list.candidates
                .iter()
                .filter(|c| q.is_empty() || c.label.to_lowercase().contains(&q))
                .collect()
        } else {
            Vec::new()
        }
    }

    /// RFC-075 stage 3 §4: moves the highlight ↓ (`forward`)/↑ through
    /// [`Self::filtered_candidates`], skipping the current target (it has
    /// no press), wrapping at the last back to the first; ↑ on (or
    /// before) the first returns to the field, with nothing highlighted.
    pub fn move_highlight(&mut self, forward: bool) {
        let enabled: Vec<usize> = self
            .filtered_candidates()
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.is_current)
            .map(|(i, _)| i)
            .collect();
        if enabled.is_empty() {
            self.highlighted = None;
            return;
        }
        self.highlighted = match (self.highlighted, forward) {
            (None, true) => Some(enabled[0]),
            (None, false) => None,
            (Some(cur), true) => match enabled.iter().position(|&i| i == cur) {
                Some(p) if p + 1 < enabled.len() => Some(enabled[p + 1]),
                _ => Some(enabled[0]),
            },
            (Some(cur), false) => match enabled.iter().position(|&i| i == cur) {
                Some(0) | None => None,
                Some(p) => Some(enabled[p - 1]),
            },
        };
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests;

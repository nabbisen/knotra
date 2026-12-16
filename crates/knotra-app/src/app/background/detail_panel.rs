//! Detail panel background completion (RFC-039 D4): recent-commits loaded.

use iced::Task;

use crate::{
    message::Message,
    state::{AppState, detail_panel::RecentCommitsPhase},
};

pub(super) fn recent_commits_loaded(
    state: &mut AppState,
    commits: knotra_vcs::RecentCommits,
) -> Task<Message> {
    let id = commits.project_id.clone();
    state
        .detail_panel
        .commits_cached
        .insert(id.clone(), commits.clone());
    if state.detail_panel.open_project_id.as_ref() == Some(&id) {
        state.detail_panel.commits_phase = RecentCommitsPhase::Loaded {
            project_id: id,
            commits,
        };
    }
    Task::none()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests;

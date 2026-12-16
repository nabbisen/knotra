//! The project detail panel domain: `handle_detail_panel` (RFC-039 D4).
//!
//! `DetailPanelMessage::Opened` mirrors `ConflictOpsMessage::ProjectSelected`
//! (`conflict_ops.rs`): cache checked first, a background task dispatched
//! only on a miss, the cache filled and the phase advanced together on
//! completion (`app/background/detail_panel.rs`).

use iced::Task;

use super::shared;
use crate::{
    message::{BackgroundMessage, DetailPanelMessage, Message},
    state::{AppState, detail_panel::RecentCommitsPhase},
};
use knotra_vcs::VcsAdapter;

/// Recent-commits entry count (RFC-039 D6) — matches "Recent operations"
/// directly above it in the panel. Not configurable.
pub(super) const RECENT_COMMITS_LIMIT: usize = 5;

pub(super) fn handle_detail_panel(state: &mut AppState, msg: DetailPanelMessage) -> Task<Message> {
    match msg {
        DetailPanelMessage::Opened(id) => {
            state.detail_panel.open_project_id = Some(id.clone());
            if let Some(cached) = state.detail_panel.commits_cached.get(&id).cloned() {
                state.detail_panel.commits_phase = RecentCommitsPhase::Loaded {
                    project_id: id,
                    commits: cached,
                };
                return Task::none();
            }
            let project = match shared::find_project(state, &id) {
                Some(p) => p,
                None => return Task::none(),
            };
            state.detail_panel.commits_phase = RecentCommitsPhase::Loading(id);
            Task::perform(
                async move { VcsAdapter::recent_commits(&project, RECENT_COMMITS_LIMIT).await },
                |commits| Message::Background(BackgroundMessage::RecentCommitsLoaded(commits)),
            )
        }
        DetailPanelMessage::Closed => {
            state.detail_panel.open_project_id = None;
            state.detail_panel.commits_phase = RecentCommitsPhase::Idle;
            Task::none()
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests;

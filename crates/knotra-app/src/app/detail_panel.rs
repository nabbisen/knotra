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
            // RFC-089 D9: the only caller not already on the dashboard is
            // the command palette's project entry (`state/palette.rs`) —
            // today this left `state.screen` wherever it was, so the
            // panel this opened drew over History or Settings — the
            // wrong screen, not no screen (RFC-089 Amendment A1 §3).
            // `go_to_screen` runs before `open_project_id` is set below,
            // so its own "a real screen change closes the details panel"
            // rule never immediately undoes what this handler is about
            // to do.
            shared::go_to_screen(state, crate::state::Screen::Dashboard);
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

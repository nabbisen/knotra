//! Status/misc background completions (RFC-041 D1, Stage 1): workspace
//! status refresh, topology scan, changelog draft, missing-project
//! detection, and task-level errors.

use iced::Task;
use knotra_vcs::WorkspaceStatus;

use super::{conflict_ops, shared};
use crate::{
    message::Message,
    state::{
        AppState, LoadPhase, changelog::ChangelogPhase, conflict_ops::ConflictPhase,
        topology::TopologyPhase,
    },
};

pub(super) fn workspace_status_refreshed(
    state: &mut AppState,
    new_status: WorkspaceStatus,
) -> Task<Message> {
    // Detect missing-path projects.
    if let Some(ws) = &state.workspace {
        let missing: Vec<_> = ws
            .projects
            .iter()
            .filter(|p| !knotra_vcs::VcsAdapter::repo_exists(p))
            .map(|p| p.id.clone())
            .collect();
        if missing != state.missing_projects.iter().cloned().collect::<Vec<_>>() {
            state.missing_projects = missing.into_iter().collect();
        }
    }
    // RFC-089 Amendment A3 D10: Resolve shows what is true now — if the
    // project it is Browsing just had its own status re-read, read its
    // conflicted files and in-progress operations again too. The old list
    // stays on screen meanwhile (this never changes `phase`); every other
    // phase is left alone.
    let browsing_project_id = match &state.conflict_ops.phase {
        ConflictPhase::Browsing { project_id, .. }
            if new_status
                .projects
                .iter()
                .any(|p| p.project_id == *project_id) =>
        {
            Some(project_id.clone())
        }
        _ => None,
    };
    let reread_task = match browsing_project_id.and_then(|id| shared::find_project(state, &id)) {
        Some(project) => conflict_ops::dispatch_conflict_read(state, project),
        None => Task::none(),
    };
    super::merge_workspace_status(state, new_status);
    state.load_phase = LoadPhase::Ready;
    state.is_refreshing = false;
    state.status_bar = None;
    reread_task
}

pub(super) fn topology_scanned(
    state: &mut AppState,
    graph: knotra_vcs::DependencyGraph,
) -> Task<Message> {
    // RFC-044 D1: impact warnings are computed at freeze-validation time,
    // from the freeze selection — not here, and not for the whole
    // workspace. This handler only stores the graph.
    state.topology.phase = TopologyPhase::Ready(graph);
    Task::none()
}

pub(super) fn changelog_draft_ready(
    state: &mut AppState,
    request_id: u64,
    draft: knotra_vcs::ChangelogDraft,
) -> Task<Message> {
    if state.changelog.active_request_id == Some(request_id) {
        state.changelog.active_request_id = None;
        state.changelog.phase = ChangelogPhase::Ready(draft);
    }
    Task::none()
}

#[cfg(test)]
mod tests;

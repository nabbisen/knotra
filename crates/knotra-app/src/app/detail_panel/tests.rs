use super::*;
use crate::config::AppConfig;
use knotra_vcs::{Project, RecentCommits, Workspace};

fn state_with_project(name: &str) -> (AppState, knotra_vcs::ProjectId) {
    let mut state = AppState::new(AppConfig::default());
    let project = Project::new(name, "/tmp");
    let id = project.id.clone();
    state.workspace = Some(Workspace {
        projects: vec![project],
        ..Workspace::new("Test")
    });
    (state, id)
}

/// Cache miss (RFC-039 D4, mirroring `ConflictOpsMessage::ProjectSelected`
/// at a cold `conflict_ops::cached`): the phase transitions to `Loading`
/// for the opened project rather than dispatching straight to `Loaded`.
#[test]
fn opened_with_a_cold_cache_enters_loading() {
    let (mut state, id) = state_with_project("alpha");

    let _ = handle_detail_panel(&mut state, DetailPanelMessage::Opened(id.clone()));

    assert_eq!(state.detail_panel.open_project_id, Some(id.clone()));
    assert!(matches!(
        state.detail_panel.commits_phase,
        RecentCommitsPhase::Loading(loading_id) if loading_id == id
    ));
}

/// Cache hit: the synchronous `Loaded` transition, no background task —
/// same shape as `conflict_ops`'s `cached.get(&id).cloned()` branch.
#[test]
fn opened_with_a_warm_cache_enters_loaded_synchronously() {
    let (mut state, id) = state_with_project("alpha");
    let cached = RecentCommits {
        project_id: id.clone(),
        entries: vec![],
        error: None,
    };
    state
        .detail_panel
        .commits_cached
        .insert(id.clone(), cached.clone());

    let _ = handle_detail_panel(&mut state, DetailPanelMessage::Opened(id.clone()));

    match &state.detail_panel.commits_phase {
        RecentCommitsPhase::Loaded {
            project_id,
            commits,
        } => {
            assert_eq!(project_id, &id);
            assert_eq!(commits.entries.len(), cached.entries.len());
        }
        other => panic!("expected Loaded from a warm cache, got {other:?}"),
    }
}

/// `Closed` resets both the open project and the commits phase — a
/// stale `Loading`/`Loaded` from the previously open project must not
/// leak into the next `Opened` (`RecentCommitsPhase::Idle` is the only
/// state the view's catch-all is meant to see between panels).
#[test]
fn closed_resets_open_project_and_phase() {
    let (mut state, id) = state_with_project("alpha");
    let _ = handle_detail_panel(&mut state, DetailPanelMessage::Opened(id));

    let _ = handle_detail_panel(&mut state, DetailPanelMessage::Closed);

    assert_eq!(state.detail_panel.open_project_id, None);
    assert!(matches!(
        state.detail_panel.commits_phase,
        RecentCommitsPhase::Idle
    ));
}

// ---------------------------------------------------------------------
// RFC-089 D9: the command palette's project entry is the only caller not
// already on the dashboard — before, this left `state.screen` wherever
// it was, so the panel it opened drew over History or Settings — the
// wrong screen, not no screen (RFC-089 Amendment A1 §3).
// ---------------------------------------------------------------------

#[test]
fn opened_from_history_switches_to_the_dashboard() {
    let (mut state, id) = state_with_project("alpha");
    state.screen = crate::state::Screen::History;

    let _ = handle_detail_panel(&mut state, DetailPanelMessage::Opened(id.clone()));

    assert_eq!(state.screen, crate::state::Screen::Dashboard);
    assert_eq!(state.detail_panel.open_project_id, Some(id));
}

#[test]
fn opened_from_settings_switches_to_the_dashboard_and_closes_settings_own_open_list() {
    let (mut state, id) = state_with_project("alpha");
    state.screen = crate::state::Screen::Settings;
    state.settings_select_open = Some(crate::state::SettingsSelect::Theme);

    let _ = handle_detail_panel(&mut state, DetailPanelMessage::Opened(id.clone()));

    assert_eq!(state.screen, crate::state::Screen::Dashboard);
    assert_eq!(state.settings_select_open, None);
    assert_eq!(state.detail_panel.open_project_id, Some(id));
}

/// Already on the dashboard (a card's own name control, not the palette):
/// unchanged — opening a second project's details while the panel is
/// already open simply replaces which project it names.
#[test]
fn opened_while_already_on_the_dashboard_does_not_disturb_the_screen() {
    let (mut state, first) = state_with_project("alpha");
    let second = Project::new("beta", "/tmp");
    let second_id = second.id.clone();
    state.workspace.as_mut().unwrap().projects.push(second);
    let _ = handle_detail_panel(&mut state, DetailPanelMessage::Opened(first));

    let _ = handle_detail_panel(&mut state, DetailPanelMessage::Opened(second_id.clone()));

    assert_eq!(state.screen, crate::state::Screen::Dashboard);
    assert_eq!(state.detail_panel.open_project_id, Some(second_id));
}

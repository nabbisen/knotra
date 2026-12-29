//! RFC-084 §3's first-screen and dashboard rows not already given by
//! `squeeze_guard::scenes()`.

use crate::state::{AppState, LoadPhase, SettingsSelect};
use crate::tests::screen_catalogue::entry::{Entry, fixed_time};

fn dashboard_startup() -> AppState {
    crate::tests::make_state()
}

fn dashboard_groups_one_closed() -> AppState {
    let mut state = crate::tests::make_state();
    crate::tests::install_dashboard_projects(&mut state);
    state.config.dashboard_in_progress_collapsed = true;
    state
}

/// Every dashboard status at once: a missing path, a dirty work area, an
/// unresolved conflict, and a clean project, all in the same workspace.
fn dashboard_every_status_at_once() -> AppState {
    use knotra_vcs::{Workspace, WorkspaceStatus};

    let mut state = crate::tests::make_state();
    let missing = crate::tests::make_project("Alpha");
    let dirty = crate::tests::make_project("Beta");
    let conflicted = crate::tests::make_project("Gamma");
    let clean = crate::tests::make_project("Delta");
    let missing_id = missing.id.clone();
    let dirty_id = dirty.id.clone();
    let conflicted_id = conflicted.id.clone();
    let clean_id = clean.id.clone();

    let mut workspace = Workspace::new("Main");
    workspace.projects = vec![missing, dirty, conflicted, clean];
    crate::tests::install_workspaces(&mut state, vec![workspace], 0);
    state.missing_projects.insert(missing_id);

    let mut dirty_status = crate::tests::make_project_status(dirty_id, Some("origin/main"));
    dirty_status.working_tree.uncommitted_count = 2;
    let mut conflicted_status =
        crate::tests::make_project_status(conflicted_id, Some("origin/main"));
    conflicted_status.conflict.has_conflict = true;
    conflicted_status.conflict.conflict_count = Some(3);
    let clean_status = crate::tests::make_project_status(clean_id, Some("origin/main"));

    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![dirty_status, conflicted_status, clean_status],
        last_refresh: Some(fixed_time()),
    });
    state.load_phase = LoadPhase::Ready;
    state.config.dashboard_in_progress_collapsed = false;
    state.config.dashboard_all_set_collapsed = false;
    state
}

fn dashboard_refreshing() -> AppState {
    let mut state = crate::tests::make_state();
    crate::tests::install_dashboard_projects(&mut state);
    state.is_refreshing = true;
    state
}

fn dashboard_arrange_panel_open() -> AppState {
    let mut state = crate::tests::make_state();
    crate::tests::install_dashboard_projects(&mut state);
    state.dashboard_arrange_open = true;
    state
}

fn dashboard_selection_mode_nothing_ticked() -> AppState {
    let mut state = crate::tests::make_state();
    crate::tests::install_dashboard_projects(&mut state);
    state.selection_mode = true;
    state
}

/// The welcome screen's own Theme list, open. Same state
/// `squeeze_guard`'s own `dashboard_empty_workspace_theme_open_scene`
/// builds, kept out of its own `scenes()` list for an unrelated reason
/// (its own doc comment: an open select's menu items have no stable id
/// across a redraw, which breaks `tab_stop_guard`'s walk) that does not
/// apply here — this catalogue never looks anything up by id.
fn first_screen_theme_list_open() -> AppState {
    use knotra_vcs::Workspace;

    let mut state = crate::tests::make_state();
    let workspace = Workspace::new("Main");
    state.all_workspaces = vec![workspace.clone()];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);
    state.load_phase = LoadPhase::Ready;
    state.settings_select_open = Some(SettingsSelect::Theme);
    state
}

pub(in crate::tests::screen_catalogue) fn entries() -> Vec<Entry> {
    vec![
        Entry::new("dashboard-startup", dashboard_startup),
        Entry::new("dashboard-groups-one-closed", dashboard_groups_one_closed),
        Entry::new(
            "dashboard-every-status-at-once",
            dashboard_every_status_at_once,
        ),
        Entry::new("dashboard-refreshing", dashboard_refreshing),
        Entry::new("dashboard-arrange-panel-open", dashboard_arrange_panel_open),
        Entry::new(
            "dashboard-selection-mode-nothing-ticked",
            dashboard_selection_mode_nothing_ticked,
        ),
        Entry::new("first-screen-theme-list-open", first_screen_theme_list_open),
    ]
}

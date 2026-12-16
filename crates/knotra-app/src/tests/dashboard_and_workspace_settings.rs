use super::*;

#[test]
fn initial_screen_is_dashboard() {
    let state = make_state();
    assert_eq!(state.screen, Screen::Dashboard);
}

#[test]
fn filter_search_updates_state() {
    let mut state = make_state();
    state.apply_filter(FilterMessage::SearchChanged("api".to_owned()));
    assert_eq!(state.filter.search_text, "api");
}

#[test]
fn filter_toggle_adds_and_removes() {
    use crate::message::StatusFilter;
    let mut state = make_state();

    state.apply_filter(FilterMessage::StatusFilterToggled(StatusFilter::Behind));
    assert_eq!(state.filter.status_filters.len(), 1);

    state.apply_filter(FilterMessage::StatusFilterToggled(StatusFilter::Behind));
    assert_eq!(state.filter.status_filters.len(), 0);
}

#[test]
fn default_config_has_sensible_values() {
    let cfg = AppConfig::default();
    assert!(cfg.max_concurrent_reads > 0);
    assert!(cfg.max_log_entries > 0);
}

#[test]
fn legacy_config_uses_dashboard_serde_defaults() {
    let config: AppConfig = toml::from_str("").expect("empty legacy config");
    assert_eq!(config.dashboard_grouping, DashboardGrouping::Attention);
    assert_eq!(config.dashboard_sort, DashboardSort::Recommended);
    assert!(!config.dashboard_in_progress_collapsed);
    assert!(config.dashboard_all_set_collapsed);
}

#[test]
fn dashboard_preferences_persist_and_round_trip() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    let mut state = make_state_with_paths(paths.clone());

    dispatch(
        &mut state,
        Message::Dashboard(DashboardMessage::GroupingChanged(
            DashboardGrouping::ProjectGroup,
        )),
    );
    dispatch(
        &mut state,
        Message::Dashboard(DashboardMessage::SortChanged(DashboardSort::NameAscending)),
    );
    dispatch(
        &mut state,
        Message::Dashboard(DashboardMessage::GroupingChanged(
            DashboardGrouping::Attention,
        )),
    );
    dispatch(
        &mut state,
        Message::Dashboard(DashboardMessage::TierToggled(
            crate::state::dashboard::DashboardTier::InProgress,
        )),
    );
    dispatch(
        &mut state,
        Message::Dashboard(DashboardMessage::TierToggled(
            crate::state::dashboard::DashboardTier::AllSet,
        )),
    );

    let (loaded, read) = load_config(&paths);
    assert_eq!(read, crate::config::ConfigRead::AllRead, "{read:?}");
    assert_eq!(loaded.dashboard_grouping, DashboardGrouping::Attention);
    assert_eq!(loaded.dashboard_sort, DashboardSort::NameAscending);
    assert!(loaded.dashboard_in_progress_collapsed);
    assert!(!loaded.dashboard_all_set_collapsed);
}

#[test]
fn dashboard_preference_save_failure_keeps_session_choice_and_warns() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let blocked_parent = tmp.path().join("blocked");
    std::fs::write(&blocked_parent, "not a directory").expect("blocking file");
    let paths = AppPaths {
        config_file: blocked_parent.join("config.toml"),
        workspaces_dir: tmp.path().join("workspaces"),
        history_dir: tmp.path().join("history"),
    };
    let mut state = make_state_with_paths(paths);

    dispatch(
        &mut state,
        Message::Dashboard(DashboardMessage::GroupingChanged(DashboardGrouping::None)),
    );

    assert_eq!(state.config.dashboard_grouping, DashboardGrouping::None);
    // RFC-071 Amendment A7: `persist_config` is now the one function every
    // setting-changing path saves through, including this dashboard one —
    // its failure message is `settings.save_error`, not the removed
    // `dashboard.preference_save_failed`, and it shows in both places
    // `persist_config` writes on failure.
    let expected = format!("{} ", state.t("settings.save_error"));
    assert!(
        state
            .status_bar
            .as_deref()
            .is_some_and(|s| s.starts_with(&expected)),
        "{:?}",
        state.status_bar
    );
    assert_eq!(state.status_bar, state.settings_save_msg);
}

// ---------------------------------------------------------------------------
// RFC-071 Amendment A7: every setting is saved when it changes.
// ---------------------------------------------------------------------------

/// A7 item 1: a select (theme), the file-monitoring switch, and a valid
/// typed field all reach disk with no "Save settings" step — there is no
/// such message any more, only the change itself.
#[test]
fn every_kind_of_setting_persists_without_a_save_step() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    let mut state = make_state_with_paths(paths.clone());

    dispatch(
        &mut state,
        Message::Settings(SettingsMessage::ThemeChanged(
            knotra_ui::ThemeChoice::HighContrastDark,
        )),
    );
    dispatch(
        &mut state,
        Message::Settings(SettingsMessage::ZoomChanged(130)),
    );
    dispatch(
        &mut state,
        Message::Settings(SettingsMessage::FsWatchEnabledChanged(true)),
    );
    dispatch(
        &mut state,
        Message::Settings(SettingsMessage::RefreshAutoChanged(900)),
    );
    dispatch(
        &mut state,
        Message::Settings(SettingsMessage::ExternalEditorChanged(
            "/usr/bin/nvim".to_owned(),
        )),
    );

    assert_eq!(state.settings_save_msg, None, "no failure occurred");

    let (loaded, read) = load_config(&paths);
    assert_eq!(read, crate::config::ConfigRead::AllRead, "{read:?}");
    assert_eq!(loaded.theme, knotra_ui::ThemeChoice::HighContrastDark);
    assert_eq!(loaded.zoom_percent, 130);
    assert!(loaded.fs_watch_enabled);
    assert_eq!(loaded.refresh_interval_secs, 900);
    assert_eq!(loaded.external_editor.as_deref(), Some("/usr/bin/nvim"));
}

/// A7's refinement (Review 259 §1): a failed save must show in the
/// activity line *and* in Settings, for a change made from Settings
/// itself — the case the un-amended handoff already covered.
#[test]
fn a_failed_save_from_settings_shows_in_both_places() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let blocked_parent = tmp.path().join("blocked");
    std::fs::write(&blocked_parent, "not a directory").expect("blocking file");
    let paths = AppPaths {
        config_file: blocked_parent.join("config.toml"),
        workspaces_dir: tmp.path().join("workspaces"),
        history_dir: tmp.path().join("history"),
    };
    let mut state = make_state_with_paths(paths);

    dispatch(
        &mut state,
        Message::Settings(SettingsMessage::ThemeChanged(knotra_ui::ThemeChoice::Dark)),
    );

    // The change still takes effect live — only the save failed.
    assert_eq!(state.config.theme, knotra_ui::ThemeChoice::Dark);
    let expected_prefix = format!("{} ", state.t("settings.save_error"));
    assert!(
        state
            .status_bar
            .as_deref()
            .unwrap()
            .starts_with(&expected_prefix)
    );
    assert_eq!(state.status_bar, state.settings_save_msg);
}

/// A7's refinement (Review 259 §1): zoom's shortcuts work *outside*
/// Settings, so a failed save from one must still reach the activity line
/// — not only `settings_save_msg`, which nothing would be on screen to
/// read at the moment a dashboard-bound `Ctrl+Plus` fires.
#[test]
fn a_failed_save_from_a_zoom_shortcut_shows_in_the_activity_line() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let blocked_parent = tmp.path().join("blocked");
    std::fs::write(&blocked_parent, "not a directory").expect("blocking file");
    let paths = AppPaths {
        config_file: blocked_parent.join("config.toml"),
        workspaces_dir: tmp.path().join("workspaces"),
        history_dir: tmp.path().join("history"),
    };
    let mut state = make_state_with_paths(paths);

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::ZoomIn));

    // The zoom change still takes effect live — only the save failed.
    assert_eq!(state.config.zoom_percent, 115);
    let expected_prefix = format!("{} ", state.t("settings.save_error"));
    assert!(
        state
            .status_bar
            .as_deref()
            .unwrap()
            .starts_with(&expected_prefix)
    );
    assert_eq!(state.status_bar, state.settings_save_msg);
}

#[test]
fn attention_collapse_keeps_hidden_selection_but_needs_help_cannot_collapse() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut state = make_state_with_paths(AppPaths::under(tmp.path().to_path_buf()));
    let project = make_project("work");
    let mut workspace = Workspace::new("Main");
    workspace.projects.push(project.clone());
    install_workspaces(&mut state, vec![workspace], 0);
    let mut project_status = make_project_status(project.id.clone(), Some("origin/main"));
    project_status.working_tree.uncommitted_count = 1;
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![project_status],
        last_refresh: None,
    });
    state.selection_mode = true;
    state.selection.toggle(project.id.clone());

    dispatch(
        &mut state,
        Message::Dashboard(DashboardMessage::TierToggled(
            crate::state::dashboard::DashboardTier::InProgress,
        )),
    );
    // RFC-074 Amendment A1 (D6): collapsing the group that holds a ticked
    // project never removes the tick. `selection_summary()` is the one
    // place that stops counting it while it is hidden.
    assert!(state.selection.contains(&project.id));
    assert_eq!(state.selection_summary().selected_count, 0);
    assert!(state.selection_mode);

    dispatch(
        &mut state,
        Message::Dashboard(DashboardMessage::TierToggled(
            crate::state::dashboard::DashboardTier::NeedsHelp,
        )),
    );
    assert!(state.config.dashboard_in_progress_collapsed);
    assert!(state.config.dashboard_all_set_collapsed);
}

#[test]
fn filter_changes_keep_selection_and_summary_defensively_intersects_visibility() {
    let mut state = make_state();
    state.config.dashboard_all_set_collapsed = false;
    let project = make_project("api");
    let mut workspace = Workspace::new("Main");
    workspace.projects.push(project.clone());
    install_workspaces(&mut state, vec![workspace], 0);
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![make_project_status(project.id.clone(), None)],
        last_refresh: None,
    });
    state.selection.toggle(project.id.clone());

    dispatch(
        &mut state,
        Message::Filter(FilterMessage::StatusFilterToggled(StatusFilter::NeedsHelp)),
    );
    // RFC-074 Amendment A1 (D6): a filter that hides a ticked project
    // never unticks it. `selection_summary()` is the one place that stops
    // counting it while it is hidden.
    assert!(state.selection.contains(&project.id));
    let summary = state.selection_summary();
    assert_eq!(summary.selected_count, 0);
    assert!(summary.selected_ids.is_empty());
}

#[test]
fn create_workspace_confirm_persists_and_switches() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    let mut state = make_state_with_paths(paths.clone());
    install_workspaces(&mut state, vec![Workspace::new("Main")], 0);

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::CreateWorkspaceDialogOpened),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::CreateWorkspaceNameChanged(
            "Lab".to_owned(),
        )),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::CreateWorkspaceConfirmed),
    );

    assert_eq!(state.all_workspaces.len(), 2);
    assert_eq!(state.active_workspace_idx, 1);
    assert!(state.is_refreshing);
    assert_eq!(
        state.workspace.as_ref().map(|ws| ws.name.as_str()),
        Some("Lab")
    );
    assert!(state.workspace_mgr.create_dialog.is_none());

    let (loaded, errors) = load_workspaces(&paths);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].name, "Lab");
}

#[test]
fn create_workspace_save_failure_keeps_dialog_and_state() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = blocked_workspace_paths(&tmp);
    let mut state = make_state_with_paths(paths);
    install_workspaces(&mut state, vec![Workspace::new("Main")], 0);

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::CreateWorkspaceDialogOpened),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::CreateWorkspaceNameChanged(
            "Lab".to_owned(),
        )),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::CreateWorkspaceConfirmed),
    );

    assert_eq!(state.all_workspaces.len(), 1);
    assert_eq!(state.active_workspace_idx, 0);
    assert!(!state.is_refreshing);
    assert!(
        state
            .workspace_mgr
            .create_dialog
            .as_ref()
            .and_then(|d| d.error.as_deref())
            .is_some_and(|error| error.starts_with("We could not save this workspace."))
    );
}

#[test]
fn create_workspace_rejects_duplicate_name() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    let mut state = make_state_with_paths(paths);
    install_workspaces(&mut state, vec![Workspace::new("Main")], 0);

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::CreateWorkspaceDialogOpened),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::CreateWorkspaceNameChanged(
            " main ".to_owned(),
        )),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::CreateWorkspaceConfirmed),
    );

    assert_eq!(state.all_workspaces.len(), 1);
    assert_eq!(
        state
            .workspace_mgr
            .create_dialog
            .as_ref()
            .and_then(|d| d.error.as_deref()),
        Some("That workspace already exists.")
    );
}

#[test]
fn rename_workspace_confirm_persists_and_updates_active_workspace() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    let mut state = make_state_with_paths(paths.clone());
    let workspace = Workspace::new("Main");
    save_workspace(&workspace, &paths).expect("save initial workspace");
    install_workspaces(&mut state, vec![workspace], 0);

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::RenameWorkspaceDialogOpened),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::RenameWorkspaceNameChanged(
            "Renamed".to_owned(),
        )),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::RenameWorkspaceConfirmed),
    );

    assert_eq!(
        state.workspace.as_ref().map(|ws| ws.name.as_str()),
        Some("Renamed")
    );
    assert_eq!(state.all_workspaces[0].name, "Renamed");
    assert!(state.workspace_mgr.rename_dialog.is_none());

    let (loaded, errors) = load_workspaces(&paths);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].name, "Renamed");
}

#[test]
fn rename_workspace_save_failure_keeps_original_name_and_dialog() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = blocked_workspace_paths(&tmp);
    let mut state = make_state_with_paths(paths);
    install_workspaces(&mut state, vec![Workspace::new("Main")], 0);

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::RenameWorkspaceDialogOpened),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::RenameWorkspaceNameChanged(
            "Renamed".to_owned(),
        )),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::RenameWorkspaceConfirmed),
    );

    assert_eq!(
        state.workspace.as_ref().map(|ws| ws.name.as_str()),
        Some("Main")
    );
    assert_eq!(state.all_workspaces[0].name, "Main");
    assert!(
        state
            .workspace_mgr
            .rename_dialog
            .as_ref()
            .and_then(|d| d.error.as_deref())
            .is_some_and(|error| error.starts_with("We could not save this workspace."))
    );
}

#[test]
fn delete_workspace_confirm_removes_file_and_selects_nearest_workspace() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    let mut state = make_state_with_paths(paths.clone());
    let first = Workspace::new("Main");
    let second = Workspace::new("Lab");
    let deleted_id = second.id;
    save_workspace(&first, &paths).expect("save first");
    save_workspace(&second, &paths).expect("save second");
    install_workspaces(&mut state, vec![first, second], 1);

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::DeleteWorkspaceRequested),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::DeleteWorkspaceConfirmed),
    );

    assert_eq!(state.all_workspaces.len(), 1);
    assert_eq!(state.active_workspace_idx, 0);
    assert!(state.is_refreshing);
    assert_eq!(
        state.workspace.as_ref().map(|ws| ws.name.as_str()),
        Some("Main")
    );
    assert!(state.workspace_mgr.confirm_delete.is_none());

    let deleted_path = paths.workspaces_dir.join(format!("{deleted_id}.toml"));
    assert!(!deleted_path.exists());
}

#[test]
fn delete_workspace_failure_keeps_state_and_dialog() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = blocked_workspace_paths(&tmp);
    let mut state = make_state_with_paths(paths);
    let first = Workspace::new("Main");
    let second = Workspace::new("Lab");
    install_workspaces(&mut state, vec![first, second], 1);

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::DeleteWorkspaceRequested),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::DeleteWorkspaceConfirmed),
    );

    assert_eq!(state.all_workspaces.len(), 2);
    assert_eq!(state.active_workspace_idx, 1);
    assert_eq!(
        state.workspace.as_ref().map(|ws| ws.name.as_str()),
        Some("Lab")
    );
    assert!(!state.is_refreshing);
    assert!(
        state
            .workspace_mgr
            .confirm_delete
            .as_ref()
            .and_then(|d| d.error.as_deref())
            .is_some_and(|error| error.starts_with("We could not remove this workspace."))
    );
}

// Task 081: `delete_workspace_file` on its own, without going through
// dispatch — a blocked workspaces directory must error on every platform,
// while a workspaces directory that never existed at all is not an error.

#[test]
fn delete_workspace_file_blocked_by_a_plain_file_is_an_error() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = blocked_workspace_paths(&tmp);
    let workspace = Workspace::new("Main");

    assert!(delete_workspace_file(&workspace, &paths).is_err());
}

#[test]
fn delete_workspace_file_with_no_workspaces_directory_is_ok() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = AppPaths {
        config_file: tmp.path().join("config.toml"),
        workspaces_dir: tmp.path().join("workspaces"),
        history_dir: tmp.path().join("history"),
    };
    let workspace = Workspace::new("Main");

    assert_eq!(delete_workspace_file(&workspace, &paths), Ok(()));
}

// Task 082: `load_workspaces` must not read a blocked workspaces directory
// as "nothing here yet" — the same ambiguity Task 081 removed from
// `delete_workspace_file`, one directory up.

#[test]
fn load_workspaces_blocked_by_a_plain_file_reports_an_error() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = blocked_workspace_paths(&tmp);

    let (loaded, errors) = load_workspaces(&paths);

    assert!(loaded.is_empty());
    assert!(!errors.is_empty(), "a blocked directory must be reported");
}

// RFC-075 stage 3 §5: retired. `create_dialog_open_enters_focus_at_the_
// name_field_r6` and `create_dialog_tab_wraps_within_the_dialog_and_
// never_touches_shell_focus_r5` both exercised the retired declared-order
// model directly (`overlay_focus` via `FocusNext`) — every window is real
// snora controls now (stage 3 §2), with no declared order left to walk.
// Stage 5 replaces this coverage.

// RFC-066 D4/R5's "reveal the ring instead of pressing" tests for the page
// (`activate_focused_with_hidden_ring_reveals_it_without_pressing`,
// `activate_focused_with_visible_ring_would_press_the_target`) are retired
// with the page's own knotra-focus model (RFC-075 §2): `ActivateFocused`
// is a flat no-op on the page now, never reaching this logic at all (see
// `app.rs`'s own comment on that match arm). The rule still holds for a
// window, which is what `handle_shortcut`'s unit-level coverage for it now
// exercises.
// RFC-075 stage 3 §5: retired. `assert_entry_never_starts_a_change`,
// `every_layer_and_phase_entry_never_starts_a_change_r2`,
// `settle_layer_focus_moves_off_a_stale_none_onto_a_newly_real_entry`,
// `tab_all_the_way_around_a_windows_order_returns_to_the_entry_r4` and
// `tab_and_shift_tab_stay_inside_five_more_windows_task_110` all exercised
// the retired declared-order model directly (`layer_focus`, `overlay_focus`,
// `advance_focus` via `FocusNext`/`FocusPrevious`) — every window is real
// snora controls now (stage 3 §2), with no declared order left to walk.
// Stage 5 replaces this coverage.

/// RFC-066 D6: Remove project is a dialog over any screen now, not a
/// Dashboard-only inline block — `top_layer` never reads `state.screen`
/// at all, so this is also a regression guard against a future change
/// that makes it read-gated on the Dashboard again.
#[test]
fn remove_project_is_the_top_layer_on_the_history_screen() {
    let mut state = make_state();
    let project = make_project("svc");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.screen = Screen::History;

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::RemoveProjectRequested(project.id)),
    );

    assert_eq!(state.screen, Screen::History);
    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(crate::state::layer::Layer::RemoveProject)
    );
    assert!(crate::view::remove_project_dialog::view(&state).is_some());
}

// `arrow_down_matches_j_on_the_dashboard_with_no_window_open` (RFC-066 D5)
// read `state.dashboard_focus` after dispatching, which RFC-075 retires —
// the page's real focus lives in the live widget tree now, not a value
// this test file's single-`update()` `dispatch` helper can read
// synchronously afterward. `knotra_ui::widget::keyboard`'s own tests cover
// `↓`/`↑`/`j`/`k` landing on the same real id through the harness instead
// (RFC-075 stage 2 §5's acceptance tests, `keyboard_acceptance.rs`).

// RFC-075 stage 3 §5: `delete_dialog_open_does_not_affect_focus_traversal_
// pure_function_tests` retired along with it — `state::focus` itself is
// gone (nothing in production called any of it once stage 3 converted
// every window's own controls to real snora focus targets); its own
// pure-function tests (`resolve`/`advance`/`reconcile`, deleted with the
// module) covered this directly, and there is nothing left to be a
// sanity check "on top of".

// ---------------------------------------------------------------------------
// RFC-036 Stage 4 — dashboard-row focus targets and bare `/`
// ---------------------------------------------------------------------------

#[test]
fn delete_last_workspace_is_not_allowed() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    let mut state = make_state_with_paths(paths);
    install_workspaces(&mut state, vec![Workspace::new("Main")], 0);

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::DeleteWorkspaceRequested),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::DeleteWorkspaceConfirmed),
    );

    assert_eq!(state.all_workspaces.len(), 1);
    assert_eq!(
        state
            .workspace_mgr
            .confirm_delete
            .as_ref()
            .and_then(|d| d.error.as_deref()),
        Some("Keep at least one workspace.")
    );
}

#[test]
fn close_shortcut_closes_only_topmost_layer() {
    let mut state = make_state();
    state.active_modal = ActiveModal::Changelog;
    state.workspace_mgr.create_dialog = Some(Default::default());
    state.add_project_dialog = Some(AddProjectDialog::default());
    state.palette.open = true;
    state.keyboard.cheat_sheet_open = true;

    // Task 098 Amendment A2: the shortcuts sheet outranks every other
    // layer in `layer::top_layer`'s priority order, so it must be the
    // first thing an Escape closes when every layer is open at once.
    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));
    assert!(!state.keyboard.cheat_sheet_open);
    assert!(state.palette.open);
    assert!(state.add_project_dialog.is_some());
    assert!(state.workspace_mgr.create_dialog.is_some());
    assert!(matches!(state.active_modal, ActiveModal::Changelog));

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));
    assert!(!state.palette.open);
    assert!(state.add_project_dialog.is_some());
    assert!(state.workspace_mgr.create_dialog.is_some());
    assert!(matches!(state.active_modal, ActiveModal::Changelog));

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));
    assert!(state.add_project_dialog.is_none());
    assert!(state.workspace_mgr.create_dialog.is_some());
    assert!(matches!(state.active_modal, ActiveModal::Changelog));

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));
    assert!(state.workspace_mgr.create_dialog.is_none());
    assert!(matches!(state.active_modal, ActiveModal::Changelog));

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));
    assert!(matches!(state.active_modal, ActiveModal::None));
}

/// RFC-074 Stage 1 D4: with no window open (`layer::top_layer`'s `None`
/// arm), Escape used to end selection mode on any screen. The selection
/// bar — the only place the choice is shown — is now drawn only on the
/// dashboard, so clearing it from History or Settings would discard a
/// choice the user cannot even see there, with nothing else open for
/// Escape to close instead. On the dashboard, where the bar is visible,
/// Escape still clears it exactly as before.
#[test]
fn close_shortcut_with_no_window_open_clears_selection_only_on_the_dashboard() {
    let mut state = make_state();
    let project = make_project("svc");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project],
            ..Workspace::new("Main")
        }],
        0,
    );
    dispatch(&mut state, Message::Selection(SelectionMessage::SelectAll));
    assert!(state.selection_mode, "sanity: selection mode must be on");

    state.screen = Screen::History;
    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));
    assert!(
        state.selection_mode,
        "Escape on History must not clear a selection the bar there cannot show"
    );
    assert_eq!(state.selection.selected_ids.len(), 1);

    state.screen = Screen::Settings;
    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));
    assert!(
        state.selection_mode,
        "Escape on Settings must not clear the selection either"
    );

    state.screen = Screen::Dashboard;
    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));
    assert!(
        !state.selection_mode,
        "Escape on the dashboard, where the bar is visible, still clears it"
    );
    assert_eq!(state.selection.selected_ids.len(), 0);
}

/// RFC-074 Stage 1 D4: "the bar is drawn only on the dashboard" and "the
/// selection survives leaving and returning" — rendered through the real
/// `app_view`, not read off `AppState` alone, since D4's own requirement
/// is about what is drawn, not just what is stored.
#[test]
fn selection_bar_is_drawn_only_on_the_dashboard_and_survives_the_round_trip() {
    let mut state = make_state();
    let project = make_project("svc");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    dispatch(&mut state, Message::Selection(SelectionMessage::SelectAll));
    assert!(state.selection_mode, "sanity: selection mode must be on");

    let exit_label = state.t("plain.exit_selection").to_owned();
    let size = iced_test::core::Size::new(1280.0, 800.0);

    state.screen = Screen::Dashboard;
    {
        let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), size);
        assert!(
            ui.find(exit_label.as_str()).is_ok(),
            "the bar must be drawn on the dashboard"
        );
    }

    state.screen = Screen::History;
    {
        let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), size);
        assert!(
            ui.find(exit_label.as_str()).is_err(),
            "the bar must not be drawn on History"
        );
    }

    state.screen = Screen::Settings;
    {
        let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), size);
        assert!(
            ui.find(exit_label.as_str()).is_err(),
            "the bar must not be drawn on Settings"
        );
    }

    state.screen = Screen::Dashboard;
    {
        let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), size);
        assert!(
            ui.find(exit_label.as_str()).is_ok(),
            "the bar must be drawn again, back on the dashboard"
        );
    }
    assert!(
        state.selection.contains(&project.id),
        "the selection itself must survive the round trip unchanged"
    );
}

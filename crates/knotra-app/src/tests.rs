//! Integration-level tests for knotra-app.

use crate::config::{AppConfig, AppPaths, DashboardGrouping, DashboardSort, load_config};
use crate::message::{
    ActivityMessage, BackgroundMessage, ChangelogMessage, ConflictOpsMessage, ContextMessage,
    DashboardMessage, DetailPanelMessage, FilterMessage, FreezerMessage, Message, PaletteMessage,
    SelectionMessage, SettingsMessage, ShortcutMessage, StatusFilter, SyncMessage, TagPushMessage,
    WorkspaceMessage,
};
use crate::persistence::{delete_workspace_file, load_workspaces, save_workspace};
use crate::state::{
    ActiveModal, ActivityRetryAction, AddProjectDialog, AddProjectStep, AppState, LatestOpState,
    OperationOwner, RetryAvailability, RetryExclusion, RetryUnavailableReason, Screen,
    UndoableChange,
    changelog::ChangelogPhase,
    conflict_ops::ConflictPhase,
    context::ContextPhase,
    freezer::FreezerPhase,
    sync::{RetryPreparationId, SmartPullRetryPreparation, SyncPhase},
};
use jiff::Timestamp;
use knotra_vcs::{
    ChangelogDraft, CommitEntry, ConflictMarker, ConflictedFile, ContextTarget, OperationId,
    Project, ProjectCommits, ProjectConflictDetail, ProjectId, Workspace, WorkspaceStatus,
    model::{
        operation::{
            FreezeOutcome, FreezeProjectResult, FreezeResult, FreezeValidation,
            FreezeValidationEntry, OperationKind, OperationLog, OperationResult,
            ProjectOperationOutcome, ProjectOperationResult, RetryExclusionReason,
            SmartPullDisposition, SmartPullPlan, SmartPullPlanEntry, SmartPullProgress,
            SmartPullSkipReason,
        },
        status::{ConflictStatus, RemoteStatus, RepositoryIdentity, VcsKind, WorkingTreeStatus},
    },
};

fn make_state() -> AppState {
    AppState::new(AppConfig::default())
}

fn make_state_with_paths(paths: AppPaths) -> AppState {
    AppState::new_with_paths(AppConfig::default(), paths)
}

fn blocked_workspace_paths(tmp: &tempfile::TempDir) -> AppPaths {
    let workspaces_dir = tmp.path().join("not-a-directory");
    std::fs::write(&workspaces_dir, "file").expect("create blocking file");
    AppPaths::for_test(
        tmp.path().join("config.toml"),
        workspaces_dir,
        tmp.path().join("history"),
    )
}

fn install_workspaces(state: &mut AppState, workspaces: Vec<Workspace>, active_idx: usize) {
    state.all_workspaces = workspaces;
    state.active_workspace_idx = active_idx;
    state.workspace = state.all_workspaces.get(active_idx).cloned();
}

fn make_project(name: &str) -> Project {
    Project::new(name, "/tmp")
}

fn make_project_at(name: &str, path: impl Into<String>) -> Project {
    Project::new(name, path)
}

fn make_operation_result(
    project_id: ProjectId,
    outcome: ProjectOperationOutcome,
) -> ProjectOperationResult {
    let success = outcome != ProjectOperationOutcome::Failed;
    ProjectOperationResult {
        project_id,
        // Task 103: this generic fixture is shared by tests that are not
        // about project naming at all — `None` (not an empty string)
        // honestly says "this synthetic result never recorded one", the
        // same shape a genuinely pre-Task-103 log carries.
        project_name: None,
        outcome,
        success,
        skip_reason: None,
        commands_executed: Vec::new(),
        stdout: String::new(),
        stderr: String::new(),
        exit_code: Some(if success { 0 } else { 1 }),
        error_message: (!success).then(|| "failed".to_owned()),
    }
}

fn make_operation_log(kind: OperationKind, results: Vec<ProjectOperationResult>) -> OperationLog {
    let now = Timestamp::now();
    OperationLog {
        result: OperationResult {
            operation_id: OperationId::new(),
            kind,
            started_at: now,
            finished_at: now,
            per_project: results,
            rollback_attempted: false,
            rollback_succeeded: None,
        },
        recovery_hints: Vec::new(),
    }
}

fn make_project_status(project_id: ProjectId, upstream: Option<&str>) -> knotra_vcs::ProjectStatus {
    knotra_vcs::ProjectStatus {
        project_id,
        identity: RepositoryIdentity {
            path: "/tmp".into(),
            vcs_kind: VcsKind::Git,
        },
        context: None,
        remote: RemoteStatus {
            upstream: upstream.map(str::to_owned),
            ..RemoteStatus::default()
        },
        working_tree: WorkingTreeStatus::default(),
        conflict: ConflictStatus::default(),
        refreshed_at: Timestamp::now(),
        read_error: None,
    }
}

fn make_project_status_with_kind(
    project_id: ProjectId,
    vcs_kind: VcsKind,
) -> knotra_vcs::ProjectStatus {
    knotra_vcs::ProjectStatus {
        project_id,
        identity: RepositoryIdentity {
            path: "/tmp".into(),
            vcs_kind,
        },
        context: None,
        remote: RemoteStatus::default(),
        working_tree: WorkingTreeStatus::default(),
        conflict: ConflictStatus::default(),
        refreshed_at: Timestamp::now(),
        read_error: None,
    }
}

/// RFC-074 Amendment A2 D7's own fixtures need more control than
/// `make_project_status` gives: a specific `behind` count, a dirty work
/// area, or a conflict, each independently of the others.
fn make_project_status_detailed(
    project_id: ProjectId,
    upstream: Option<&str>,
    behind: u32,
    uncommitted: u32,
    conflict: bool,
) -> knotra_vcs::ProjectStatus {
    knotra_vcs::ProjectStatus {
        remote: RemoteStatus {
            upstream: upstream.map(str::to_owned),
            behind,
            ..RemoteStatus::default()
        },
        working_tree: WorkingTreeStatus {
            uncommitted_count: uncommitted,
            untracked_count: 0,
        },
        conflict: ConflictStatus {
            has_conflict: conflict,
            conflict_count: None,
            detection_unavailable: false,
        },
        ..make_project_status(project_id, None)
    }
}

fn make_changelog_draft(project: &Project, entries: Vec<CommitEntry>) -> ChangelogDraft {
    ChangelogDraft {
        release_name: "v1.2.0".to_owned(),
        generated_at: Timestamp::now(),
        projects: vec![ProjectCommits {
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            since_ref: "v1.1.0".to_owned(),
            entries,
            error: None,
        }],
    }
}

fn make_commit(hash: &str, subject: &str) -> CommitEntry {
    CommitEntry {
        hash: hash.to_owned(),
        subject: subject.to_owned(),
        author: "Maintainer".to_owned(),
        date: Timestamp::now(),
    }
}

fn ready_freeze_validation(project: &Project, freeze_name: &str) -> FreezeValidation {
    FreezeValidation {
        freeze_name: freeze_name.to_owned(),
        entries: vec![FreezeValidationEntry {
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            notes: Vec::new(),
            blockers: Vec::new(),
        }],
    }
}

fn install_pending_push(state: &mut AppState, freeze_name: &str, project_id: ProjectId) {
    state.pending_tag_push = Some(crate::state::PendingTagPush {
        freeze_name: freeze_name.to_owned(),
        project_ids: vec![project_id],
        is_pushing: false,
    });
}

fn dispatch(state: &mut AppState, message: Message) {
    let _ = crate::app::update(state, message);
}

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

    let (loaded, error) = load_config(&paths);
    assert!(error.is_none(), "{error:?}");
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
    let paths = AppPaths::for_test(
        blocked_parent.join("config.toml"),
        tmp.path().join("workspaces"),
        tmp.path().join("history"),
    );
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

    let (loaded, warning) = load_config(&paths);
    assert_eq!(warning, None, "{warning:?}");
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
    let paths = AppPaths::for_test(
        blocked_parent.join("config.toml"),
        tmp.path().join("workspaces"),
        tmp.path().join("history"),
    );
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
    let paths = AppPaths::for_test(
        blocked_parent.join("config.toml"),
        tmp.path().join("workspaces"),
        tmp.path().join("history"),
    );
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
    let paths = AppPaths::for_test(
        tmp.path().join("config.toml"),
        tmp.path().join("workspaces"),
        tmp.path().join("history"),
    );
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

#[test]
fn confirm_reason_shown_only_while_genuinely_disabled() {
    // Reproduces `guided_button`'s own rule directly (RFC-036 Stage 5):
    // this codebase's tests have no way to inspect rendered output, so the
    // extracted decision is what's asserted, matching how Stage 3/4 tested
    // `Task`-producing decisions they also couldn't observe by side effect.
    assert!(crate::view::workspace_manager::confirm_shows_reason(
        false,
        Some("empty name")
    ));
    assert!(!crate::view::workspace_manager::confirm_shows_reason(
        false, None
    ));
    assert!(!crate::view::workspace_manager::confirm_shows_reason(
        true,
        Some("empty name")
    ));
    assert!(!crate::view::workspace_manager::confirm_shows_reason(
        true, None
    ));
}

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

/// Three projects, one per tier under the default `Attention` grouping:
/// Alpha (NeedsHelp, missing path), Beta (InProgress, one uncommitted
/// change), Gamma (AllSet, clean). Returns their ids in that order.
fn install_dashboard_projects(state: &mut AppState) -> (ProjectId, ProjectId, ProjectId) {
    let alpha = make_project("Alpha");
    let beta = make_project("Beta");
    let gamma = make_project("Gamma");
    let (alpha_id, beta_id, gamma_id) = (alpha.id.clone(), beta.id.clone(), gamma.id.clone());

    let mut workspace = Workspace::new("Main");
    workspace.projects = vec![alpha, beta, gamma];
    install_workspaces(state, vec![workspace], 0);

    state.missing_projects.insert(alpha_id.clone());

    let mut beta_status = make_project_status(beta_id.clone(), None);
    beta_status.working_tree.uncommitted_count = 1;
    let gamma_status = make_project_status(gamma_id.clone(), None);

    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![beta_status, gamma_status],
        last_refresh: Some(Timestamp::now()),
    });
    state.load_phase = crate::state::LoadPhase::Ready;
    // `AppConfig::default()` collapses AllSet by default; expand both
    // collapsible tiers so all three projects are selectable/visible unless
    // a specific test re-collapses one deliberately.
    state.config.dashboard_in_progress_collapsed = false;
    state.config.dashboard_all_set_collapsed = false;

    (alpha_id, beta_id, gamma_id)
}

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
        let mut ui = crate::headless::simulator(crate::view::app_view(&state), size);
        assert!(
            ui.find(exit_label.as_str()).is_ok(),
            "the bar must be drawn on the dashboard"
        );
    }

    state.screen = Screen::History;
    {
        let mut ui = crate::headless::simulator(crate::view::app_view(&state), size);
        assert!(
            ui.find(exit_label.as_str()).is_err(),
            "the bar must not be drawn on History"
        );
    }

    state.screen = Screen::Settings;
    {
        let mut ui = crate::headless::simulator(crate::view::app_view(&state), size);
        assert!(
            ui.find(exit_label.as_str()).is_err(),
            "the bar must not be drawn on Settings"
        );
    }

    state.screen = Screen::Dashboard;
    {
        let mut ui = crate::headless::simulator(crate::view::app_view(&state), size);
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

#[test]
fn add_project_back_returns_to_folder_step_with_the_path_kept() {
    let mut state = make_state();
    state.add_project_dialog = Some(AddProjectDialog {
        step: AddProjectStep::NameProject,
        path: "/home/user/projects/svc".to_owned(),
        name: "svc".to_owned(),
        error: None,
        ..Default::default()
    });

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectBack),
    );

    let dialog = state.add_project_dialog.expect("dialog stays open");
    assert_eq!(dialog.step, AddProjectStep::ChooseFolder);
    assert_eq!(dialog.path, "/home/user/projects/svc");
}

// ---------------------------------------------------------------------------
// RFC-076 stage 2 — the dialog: a chosen folder that is not a project
// ---------------------------------------------------------------------------
//
// `dispatch` (above) discards every `Task` a handler returns, so the real
// background search never actually runs in these tests — matching this
// file's own established style of testing message *handling*, not the
// executor. Each test that needs a search's result calls
// `knotra_vcs::scan::scan_for_projects` directly, synchronously, against
// real fixture folders under `tempfile::tempdir()` (never inside knotra's
// own checkout), then dispatches the exact `AddProjectSearchCompleted`
// message the real background task would eventually have produced — this
// still exercises the real `build_search_outcome`/view code the handler
// runs on genuine filesystem-derived data, just without needing a live
// Tokio reactor (`workspace.rs`'s own fallback for exactly that is
// covered separately, by `keyboard_acceptance.rs`'s
// `add_project_step2_tab_sequence_wraps`, whose own `Rig` does run real
// `Task`s).

fn make_git_project_dir(path: &std::path::Path) {
    std::fs::create_dir_all(path).unwrap();
    std::fs::create_dir(path.join(".git")).unwrap();
}

/// The generation the dialog's current search carries, or panics — every
/// test below that reaches this helper has just started a search and
/// needs its real tag to build the matching completion message.
fn current_search_generation(state: &AppState) -> u64 {
    match &state.add_project_dialog.as_ref().expect("dialog open").step {
        AddProjectStep::Search(search) => search.generation,
        other => panic!("expected the Search step, got {other:?}"),
    }
}

#[test]
fn choosing_a_project_folder_goes_to_the_name_step() {
    let mut state = make_state();
    let tmp = tempfile::tempdir().expect("tempdir");
    make_git_project_dir(&tmp.path().join("my-project"));

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectPathChanged(
            tmp.path().join("my-project").display().to_string(),
        )),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectNextStep),
    );

    let dialog = state.add_project_dialog.expect("dialog stays open");
    assert_eq!(dialog.step, AddProjectStep::NameProject);
    assert!(!dialog.already_in_workspace);
}

#[test]
fn choosing_a_folder_already_in_the_workspace_shows_the_duplicate_reason() {
    let mut state = make_state();
    let tmp = tempfile::tempdir().expect("tempdir");
    let project_path = tmp.path().join("existing");
    make_git_project_dir(&project_path);

    let existing = make_project_at("existing", project_path.display().to_string());
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![existing],
            ..Workspace::new("Main")
        }],
        0,
    );

    for typed in [
        project_path.display().to_string(),
        project_path.join(".").display().to_string(),
    ] {
        dispatch(
            &mut state,
            Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
        );
        dispatch(
            &mut state,
            Message::Workspace(WorkspaceMessage::AddProjectPathChanged(typed.clone())),
        );
        dispatch(
            &mut state,
            Message::Workspace(WorkspaceMessage::AddProjectNextStep),
        );

        let dialog = state.add_project_dialog.as_ref().expect("dialog open");
        assert_eq!(dialog.step, AddProjectStep::NameProject, "typed {typed}");
        assert!(dialog.already_in_workspace, "typed {typed}");
    }
}

#[test]
fn search_finds_three_one_already_added_one_unreadable() {
    let mut state = make_state();
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("src");
    std::fs::create_dir_all(&root).unwrap();

    make_git_project_dir(&root.join("new-one"));
    make_git_project_dir(&root.join("already-added"));
    let locked = root.join("locked");
    make_git_project_dir(&locked.join("unreachable"));

    let existing = make_project_at(
        "already-added",
        root.join("already-added").display().to_string(),
    );
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![existing],
            ..Workspace::new("Main")
        }],
        0,
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    }

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectPathChanged(
            root.display().to_string(),
        )),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectNextStep),
    );
    let generation = current_search_generation(&state);

    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let result = knotra_vcs::scan::scan_for_projects(
        &root,
        knotra_vcs::scan::ScanLimits::default(),
        &cancelled,
        |_| {},
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755))
            .expect("restore permission for cleanup");
    }

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchCompleted(
            generation, result,
        )),
    );

    let dialog = state.add_project_dialog.as_ref().expect("dialog open");
    let AddProjectStep::Search(search) = &dialog.step else {
        panic!("expected Search step");
    };
    let crate::state::add_project_search::SearchPhase::Done(outcome) = &search.phase else {
        panic!("expected the search to be Done");
    };

    // Unix permissions make `locked` genuinely unreadable, so the project
    // inside it is never found; elsewhere (no portable permission knob in
    // this test) `locked` reads normally and that project is found too —
    // the search itself behaves identically either way, only this one
    // fixture's own lock does not apply.
    #[cfg(unix)]
    {
        assert_eq!(
            outcome.found.len(),
            1,
            "only the un-added, readable project"
        );
        assert_eq!(outcome.found[0].name, "new-one");
        assert_eq!(outcome.unreadable.len(), 1);
        assert_eq!(outcome.ticked_count(), 1);
    }
    #[cfg(not(unix))]
    {
        let mut names: Vec<&str> = outcome.found.iter().map(|r| r.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, vec!["new-one", "unreachable"]);
        assert!(outcome.unreadable.is_empty());
    }
    assert!(
        outcome.found.iter().all(|r| r.ticked),
        "ticked on by default"
    );

    assert_eq!(outcome.already_added.len(), 1);
    assert_eq!(outcome.already_added[0].name, "already-added");
}

#[test]
fn untick_all_disables_the_add_button_reason() {
    let mut state = make_state();
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("src");
    make_git_project_dir(&root.join("a"));
    make_git_project_dir(&root.join("b"));

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectPathChanged(
            root.display().to_string(),
        )),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectNextStep),
    );
    let generation = current_search_generation(&state);
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let result = knotra_vcs::scan::scan_for_projects(
        &root,
        knotra_vcs::scan::ScanLimits::default(),
        &cancelled,
        |_| {},
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchCompleted(
            generation, result,
        )),
    );

    // "All" starts ticked (every row defaults ticked) — toggling it once
    // unticks everything.
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchAllToggled),
    );

    let dialog = state.add_project_dialog.as_ref().expect("dialog open");
    let AddProjectStep::Search(search) = &dialog.step else {
        panic!("expected Search step");
    };
    let crate::state::add_project_search::SearchPhase::Done(outcome) = &search.phase else {
        panic!("expected Done");
    };
    assert_eq!(outcome.ticked_count(), 0);
    assert!(!outcome.all_ticked());

    // Toggling again re-ticks everything.
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchAllToggled),
    );
    let dialog = state.add_project_dialog.as_ref().expect("dialog open");
    let AddProjectStep::Search(search) = &dialog.step else {
        panic!("expected Search step");
    };
    let crate::state::add_project_search::SearchPhase::Done(outcome) = &search.phase else {
        panic!("expected Done");
    };
    assert_eq!(outcome.ticked_count(), 2);
}

#[test]
fn search_confirmed_adds_ticked_projects_one_save_one_refresh() {
    let tmp_paths = tempfile::tempdir().expect("tempdir for AppPaths");
    let paths = AppPaths::under(tmp_paths.path().to_path_buf());
    let mut state = make_state_with_paths(paths);
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![],
            ..Workspace::new("Main")
        }],
        0,
    );

    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("src");
    make_git_project_dir(&root.join("keep-a"));
    make_git_project_dir(&root.join("keep-b"));
    make_git_project_dir(&root.join("skip-me"));

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectPathChanged(
            root.display().to_string(),
        )),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectNextStep),
    );
    let generation = current_search_generation(&state);
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let result = knotra_vcs::scan::scan_for_projects(
        &root,
        knotra_vcs::scan::ScanLimits::default(),
        &cancelled,
        |_| {},
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchCompleted(
            generation, result,
        )),
    );

    // Untick "skip-me" alone.
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchTickToggled(
            std::path::PathBuf::from("skip-me"),
        )),
    );

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchConfirmed),
    );

    assert!(
        state.add_project_dialog.is_none(),
        "dialog closes once confirmed"
    );
    let ws = state.workspace.as_ref().expect("workspace");
    let mut names: Vec<&str> = ws.projects.iter().map(|p| p.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, vec!["keep-a", "keep-b"], "only the ticked rows");
    assert!(state.is_refreshing, "one refresh");
    assert_eq!(
        state.config.last_project_parent.as_deref(),
        Some(root.as_path()),
        "RFC-076 §5: remembered as the chosen folder itself"
    );

    let (reloaded, load_errors) = load_workspaces(&state.paths);
    assert!(load_errors.is_empty(), "{load_errors:?}");
    assert_eq!(
        reloaded
            .first()
            .map(|ws| ws.projects.len())
            .unwrap_or_default(),
        2,
        "one save"
    );
}

/// RFC-076 stage 3 §1: adds every project found under `root` through the
/// search's own list (all ticked by default — `AddProjectSearchConfirmed`
/// alone, no ticks to toggle), the same dispatch sequence `search_
/// confirmed_adds_ticked_projects_one_save_one_refresh` already
/// established. Returns the ids the add actually gave each one (by
/// before/after diff, so it is correct regardless of ordering), for a
/// test that needs them to drive or check an undo.
fn add_all_found_via_search(state: &mut AppState, root: &std::path::Path) -> Vec<ProjectId> {
    dispatch(
        state,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
    );
    dispatch(
        state,
        Message::Workspace(WorkspaceMessage::AddProjectPathChanged(
            root.display().to_string(),
        )),
    );
    dispatch(
        state,
        Message::Workspace(WorkspaceMessage::AddProjectNextStep),
    );
    let generation = current_search_generation(state);
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let result = knotra_vcs::scan::scan_for_projects(
        root,
        knotra_vcs::scan::ScanLimits::default(),
        &cancelled,
        |_| {},
    );
    dispatch(
        state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchCompleted(
            generation, result,
        )),
    );
    let before: std::collections::HashSet<ProjectId> = state
        .workspace
        .as_ref()
        .map(|ws| ws.projects.iter().map(|p| p.id.clone()).collect())
        .unwrap_or_default();
    dispatch(
        state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchConfirmed),
    );
    state
        .workspace
        .as_ref()
        .map(|ws| {
            ws.projects
                .iter()
                .filter(|p| !before.contains(&p.id))
                .map(|p| p.id.clone())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn undo_removes_everything_the_search_just_added() {
    let tmp_paths = tempfile::tempdir().expect("tempdir for AppPaths");
    let paths = AppPaths::under(tmp_paths.path().to_path_buf());
    let mut state = make_state_with_paths(paths);
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![],
            ..Workspace::new("Main")
        }],
        0,
    );

    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("src");
    for name in ["alpha", "beta", "gamma"] {
        make_git_project_dir(&root.join(name));
    }

    let added_ids = add_all_found_via_search(&mut state, &root);
    assert_eq!(added_ids.len(), 3, "sanity: all three found and ticked");
    assert!(
        matches!(
            &state.recent_change,
            Some(UndoableChange::Added { count: 3, .. })
        ),
        "the slot holds the addition"
    );

    state.selection_mode = true;
    state.selection.selected_ids.insert(added_ids[0].clone());

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::UndoRecentChange),
    );

    assert_eq!(
        state.workspace.as_ref().map(|ws| ws.projects.len()),
        Some(0),
        "all three gone"
    );
    assert!(
        !state.selection_mode,
        "selection pruned to nothing ends selection mode, as a removal's own undo already does"
    );
    assert!(state.selection.selected_ids.is_empty());
    assert!(state.recent_change.is_none(), "the slot is spent");

    let (reloaded, load_errors) = load_workspaces(&state.paths);
    assert!(load_errors.is_empty(), "{load_errors:?}");
    assert_eq!(
        reloaded
            .first()
            .map(|ws| ws.projects.len())
            .unwrap_or_default(),
        0,
        "one save"
    );
}

#[test]
fn undo_after_removing_one_of_three_just_added_brings_back_only_that_one() {
    let tmp_paths = tempfile::tempdir().expect("tempdir for AppPaths");
    let paths = AppPaths::under(tmp_paths.path().to_path_buf());
    let mut state = make_state_with_paths(paths);
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![],
            ..Workspace::new("Main")
        }],
        0,
    );

    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("src");
    for name in ["alpha", "beta", "gamma"] {
        make_git_project_dir(&root.join(name));
    }
    let added_ids = add_all_found_via_search(&mut state, &root);
    assert_eq!(added_ids.len(), 3);

    let removed_id = added_ids[0].clone();
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::RemoveProjectConfirmed(removed_id.clone())),
    );
    assert!(
        matches!(&state.recent_change, Some(UndoableChange::Removed(_))),
        "a removal replaces the slot — it is the latest change, not the earlier addition"
    );
    assert_eq!(
        state.workspace.as_ref().map(|ws| ws.projects.len()),
        Some(2)
    );

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::UndoRecentChange),
    );

    let ws = state.workspace.as_ref().expect("workspace");
    assert_eq!(
        ws.projects.len(),
        3,
        "the removed one comes back; the other two, untouched by this undo, stay"
    );
    assert!(ws.projects.iter().any(|p| p.id == removed_id));
}

#[test]
fn dismissing_the_addition_undo_leaves_everything_in_place() {
    let tmp_paths = tempfile::tempdir().expect("tempdir for AppPaths");
    let paths = AppPaths::under(tmp_paths.path().to_path_buf());
    let mut state = make_state_with_paths(paths);
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![],
            ..Workspace::new("Main")
        }],
        0,
    );

    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("src");
    for name in ["alpha", "beta", "gamma"] {
        make_git_project_dir(&root.join(name));
    }
    add_all_found_via_search(&mut state, &root);

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::DismissUndoSnackbar),
    );
    assert!(state.recent_change.is_none(), "no Undo");

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::UndoRecentChange),
    );
    assert_eq!(
        state.workspace.as_ref().map(|ws| ws.projects.len()),
        Some(3),
        "the stale message changes nothing; all three stay"
    );
}

#[test]
fn adding_from_the_list_after_a_removal_replaces_the_slot_with_the_addition() {
    let tmp_paths = tempfile::tempdir().expect("tempdir for AppPaths");
    let paths = AppPaths::under(tmp_paths.path().to_path_buf());
    let mut state = make_state_with_paths(paths);
    let existing = make_project("existing");
    let existing_id = existing.id.clone();
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![existing],
            ..Workspace::new("Main")
        }],
        0,
    );

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::RemoveProjectConfirmed(
            existing_id.clone(),
        )),
    );
    assert!(matches!(
        &state.recent_change,
        Some(UndoableChange::Removed(_))
    ));

    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("src");
    for name in ["alpha", "beta"] {
        make_git_project_dir(&root.join(name));
    }
    let added_ids = add_all_found_via_search(&mut state, &root);
    assert_eq!(added_ids.len(), 2);
    assert!(
        matches!(
            &state.recent_change,
            Some(UndoableChange::Added { count: 2, .. })
        ),
        "the slot holds the addition, not the earlier removal"
    );

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::UndoRecentChange),
    );

    let ws = state.workspace.as_ref().expect("workspace");
    assert_eq!(ws.projects.len(), 0, "undo removes only the addition");
    assert!(
        !ws.projects.iter().any(|p| p.id == existing_id),
        "the earlier removal is not restored — its own undo opportunity was already spent"
    );
}

/// RFC-076 stage 3 §2 (Review 333 §3): a workspace change clears
/// `recent_change` regardless of which kind it holds — the three
/// handlers each carry the identical one-line clear, so a removal's own
/// undo (tested here, for switching) stands in for proving the mechanism
/// itself; `workspace_switch_clears_a_pending_addition_undo` below proves
/// it once more for the other kind, and `creating_a_workspace_clears_a_
/// pending_removal_undo`/`deleting_a_workspace_clears_a_pending_removal_
/// undo` prove the other two change kinds — six combinations would only
/// re-prove the same single statement a third and fourth time.
#[test]
fn workspace_switch_clears_a_pending_removal_undo() {
    let mut state = make_state();
    let project = make_project("alpha");
    let project_id = project.id.clone();
    let first = Workspace {
        projects: vec![project],
        ..Workspace::new("Main")
    };
    let second = Workspace::new("Second");
    let second_id = second.id;
    install_workspaces(&mut state, vec![first, second], 0);

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::RemoveProjectConfirmed(project_id)),
    );
    assert!(state.recent_change.is_some());

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::WorkspaceSwitched(second_id)),
    );
    assert!(state.recent_change.is_none(), "no Undo offered");

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::UndoRecentChange),
    );
    let ws = state.workspace.as_ref().expect("workspace");
    assert_eq!(ws.id, second_id, "still the workspace switched to");
    assert_eq!(
        ws.projects.len(),
        0,
        "the stale message changes nothing — the removed project never arrives here"
    );
}

#[test]
fn workspace_switch_clears_a_pending_addition_undo() {
    let tmp_paths = tempfile::tempdir().expect("tempdir for AppPaths");
    let paths = AppPaths::under(tmp_paths.path().to_path_buf());
    let mut state = make_state_with_paths(paths);
    install_workspaces(
        &mut state,
        vec![
            Workspace {
                projects: vec![],
                ..Workspace::new("Main")
            },
            Workspace::new("Second"),
        ],
        0,
    );
    let second_id = state.all_workspaces[1].id;

    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("src");
    for name in ["alpha", "beta"] {
        make_git_project_dir(&root.join(name));
    }
    add_all_found_via_search(&mut state, &root);
    assert!(state.recent_change.is_some());

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::WorkspaceSwitched(second_id)),
    );
    assert!(state.recent_change.is_none(), "no Undo offered");

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::UndoRecentChange),
    );
    assert_eq!(
        state.workspace.as_ref().map(|ws| ws.projects.len()),
        Some(0),
        "the stale message changes nothing in the workspace switched to"
    );
}

#[test]
fn creating_a_workspace_clears_a_pending_removal_undo() {
    let tmp_paths = tempfile::tempdir().expect("tempdir for AppPaths");
    let paths = AppPaths::under(tmp_paths.path().to_path_buf());
    let mut state = make_state_with_paths(paths);
    let project = make_project("alpha");
    let project_id = project.id.clone();
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project],
            ..Workspace::new("Main")
        }],
        0,
    );

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::RemoveProjectConfirmed(project_id)),
    );
    assert!(state.recent_change.is_some());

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
    assert!(state.recent_change.is_none(), "no Undo offered");

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::UndoRecentChange),
    );
    assert_eq!(
        state.workspace.as_ref().map(|ws| ws.projects.len()),
        Some(0),
        "the stale message changes nothing in the new workspace"
    );
}

#[test]
fn deleting_a_workspace_clears_a_pending_removal_undo() {
    let tmp_paths = tempfile::tempdir().expect("tempdir for AppPaths");
    let paths = AppPaths::under(tmp_paths.path().to_path_buf());
    let mut state = make_state_with_paths(paths.clone());
    let project = make_project("alpha");
    let project_id = project.id.clone();
    let main = Workspace {
        projects: vec![project],
        ..Workspace::new("Main")
    };
    let lab = Workspace::new("Lab");
    save_workspace(&main, &paths).expect("save main");
    save_workspace(&lab, &paths).expect("save lab");
    install_workspaces(&mut state, vec![main, lab], 0);

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::RemoveProjectConfirmed(project_id)),
    );
    assert!(state.recent_change.is_some());

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::DeleteWorkspaceRequested),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::DeleteWorkspaceConfirmed),
    );
    assert!(state.recent_change.is_none(), "no Undo offered");

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::UndoRecentChange),
    );
    let ws = state.workspace.as_ref().expect("workspace");
    assert_eq!(ws.name, "Lab");
    assert_eq!(
        ws.projects.len(),
        0,
        "the stale message changes nothing in the remaining workspace"
    );
}

#[test]
fn search_names_collide_within_the_list_and_with_the_workspace() {
    let mut state = make_state();
    let existing = make_project_at("api", "/elsewhere/api");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![existing],
            ..Workspace::new("Main")
        }],
        0,
    );

    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("src");
    // Collides with the workspace's own "api".
    make_git_project_dir(&root.join("team-a/api"));
    // Collides with the row above, within this same search.
    make_git_project_dir(&root.join("team-b/api"));

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectPathChanged(
            root.display().to_string(),
        )),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectNextStep),
    );
    let generation = current_search_generation(&state);
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let result = knotra_vcs::scan::scan_for_projects(
        &root,
        knotra_vcs::scan::ScanLimits::default(),
        &cancelled,
        |_| {},
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchCompleted(
            generation, result,
        )),
    );

    let dialog = state.add_project_dialog.as_ref().expect("dialog open");
    let AddProjectStep::Search(search) = &dialog.step else {
        panic!("expected Search step");
    };
    let crate::state::add_project_search::SearchPhase::Done(outcome) = &search.phase else {
        panic!("expected Done");
    };
    let mut found_names: Vec<&str> = outcome.found.iter().map(|r| r.name.as_str()).collect();
    found_names.sort_unstable();
    assert_eq!(found_names, vec!["api (team-a)", "api (team-b)"]);

    // The existing workspace project's own name is untouched.
    assert_eq!(
        state.workspace.as_ref().unwrap().projects[0].name,
        "api",
        "an existing name never changes"
    );
}

#[test]
fn stop_during_a_search_sets_the_cancellation_flag() {
    let mut state = make_state();
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("src");
    std::fs::create_dir_all(&root).unwrap();

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectPathChanged(
            root.display().to_string(),
        )),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectNextStep),
    );

    let cancelled = {
        let dialog = state.add_project_dialog.as_ref().expect("dialog open");
        let AddProjectStep::Search(search) = &dialog.step else {
            panic!("expected Search step");
        };
        search.cancelled.clone()
    };
    assert!(!cancelled.load(std::sync::atomic::Ordering::Relaxed));

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchStopRequested),
    );
    assert!(cancelled.load(std::sync::atomic::Ordering::Relaxed));
}

#[test]
fn a_result_that_arrives_after_the_dialog_closed_is_dropped() {
    let mut state = make_state();
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("src");
    std::fs::create_dir_all(&root).unwrap();

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectPathChanged(
            root.display().to_string(),
        )),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectNextStep),
    );
    let generation = current_search_generation(&state);

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectCancelled),
    );
    assert!(state.add_project_dialog.is_none());

    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let result = knotra_vcs::scan::scan_for_projects(
        &root,
        knotra_vcs::scan::ScanLimits::default(),
        &cancelled,
        |_| {},
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchCompleted(
            generation, result,
        )),
    );

    assert!(
        state.add_project_dialog.is_none(),
        "a stale result must not reopen or repopulate the dialog"
    );
}

#[test]
fn a_second_search_supersedes_the_first_a_stale_result_is_dropped() {
    let mut state = make_state();
    let tmp = tempfile::tempdir().expect("tempdir");
    let root_a = tmp.path().join("src-a");
    let root_b = tmp.path().join("src-b");
    std::fs::create_dir_all(&root_a).unwrap();
    make_git_project_dir(&root_b.join("only-in-b"));

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectPathChanged(
            root_a.display().to_string(),
        )),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectNextStep),
    );
    let generation_a = current_search_generation(&state);

    // Back to Step 1, then a second, different search.
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchBack),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectPathChanged(
            root_b.display().to_string(),
        )),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectNextStep),
    );
    let generation_b = current_search_generation(&state);
    assert_ne!(generation_a, generation_b);

    // The first search's own (stale) result arrives late — dropped.
    let cancelled_a = std::sync::atomic::AtomicBool::new(false);
    let result_a = knotra_vcs::scan::scan_for_projects(
        &root_a,
        knotra_vcs::scan::ScanLimits::default(),
        &cancelled_a,
        |_| {},
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchCompleted(
            generation_a,
            result_a,
        )),
    );
    {
        let dialog = state.add_project_dialog.as_ref().expect("dialog open");
        let AddProjectStep::Search(search) = &dialog.step else {
            panic!("expected Search step");
        };
        assert_eq!(search.generation, generation_b);
        assert!(
            matches!(
                search.phase,
                crate::state::add_project_search::SearchPhase::Running { .. }
            ),
            "the stale result from search A must not have completed search B"
        );
    }

    // The second search's own result applies.
    let cancelled_b = std::sync::atomic::AtomicBool::new(false);
    let result_b = knotra_vcs::scan::scan_for_projects(
        &root_b,
        knotra_vcs::scan::ScanLimits::default(),
        &cancelled_b,
        |_| {},
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchCompleted(
            generation_b,
            result_b,
        )),
    );
    let dialog = state.add_project_dialog.as_ref().expect("dialog open");
    let AddProjectStep::Search(search) = &dialog.step else {
        panic!("expected Search step");
    };
    let crate::state::add_project_search::SearchPhase::Done(outcome) = &search.phase else {
        panic!("expected search B to be Done");
    };
    assert_eq!(outcome.found.len(), 1);
    assert_eq!(outcome.found[0].name, "only-in-b");
}

#[test]
fn nothing_found_is_distinct_from_already_added_rows() {
    let mut state = make_state();
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("src");
    std::fs::create_dir_all(&root).unwrap();

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectPathChanged(
            root.display().to_string(),
        )),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectNextStep),
    );
    let generation = current_search_generation(&state);
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let result = knotra_vcs::scan::scan_for_projects(
        &root,
        knotra_vcs::scan::ScanLimits::default(),
        &cancelled,
        |_| {},
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchCompleted(
            generation, result,
        )),
    );

    let dialog = state.add_project_dialog.as_ref().expect("dialog open");
    let AddProjectStep::Search(search) = &dialog.step else {
        panic!("expected Search step");
    };
    let crate::state::add_project_search::SearchPhase::Done(outcome) = &search.phase else {
        panic!("expected Done");
    };
    assert!(outcome.is_empty());
    assert_eq!(
        crate::view::add_project_modal::entry_id(&state),
        Some(crate::view::ids::add_project::back()),
        "entry focus goes to Back when nothing at all was found"
    );
}

#[test]
fn entry_focus_follows_the_searchs_own_phase() {
    let mut state = make_state();
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("src");
    make_git_project_dir(&root.join("a"));

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectPathChanged(
            root.display().to_string(),
        )),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectNextStep),
    );
    assert_eq!(
        crate::view::add_project_modal::entry_id(&state),
        Some(crate::view::ids::add_project::stop()),
        "while searching, entry goes to Stop"
    );

    let generation = current_search_generation(&state);
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let result = knotra_vcs::scan::scan_for_projects(
        &root,
        knotra_vcs::scan::ScanLimits::default(),
        &cancelled,
        |_| {},
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectSearchCompleted(
            generation, result,
        )),
    );
    assert_eq!(
        crate::view::add_project_modal::entry_id(&state),
        Some(crate::view::ids::add_project::all()),
        "once the list is shown, entry goes to All"
    );
}

#[test]
fn escape_during_a_search_stops_it_and_closes_the_dialog() {
    let mut state = make_state();
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("src");
    std::fs::create_dir_all(&root).unwrap();

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectPathChanged(
            root.display().to_string(),
        )),
    );
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectNextStep),
    );
    let cancelled = {
        let dialog = state.add_project_dialog.as_ref().expect("dialog open");
        let AddProjectStep::Search(search) = &dialog.step else {
            panic!("expected Search step");
        };
        search.cancelled.clone()
    };

    // Escape, through the real shortcut path, closes the topmost layer —
    // the add-project dialog here — exactly as `AddProjectCancelled`
    // does directly.
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectCancelled),
    );

    assert!(state.add_project_dialog.is_none());
    assert!(
        cancelled.load(std::sync::atomic::Ordering::Relaxed),
        "the running search must be told to stop even though the dialog is already gone"
    );
}

#[test]
fn palette_create_workspace_opens_dialog() {
    let mut state = make_state();
    state.palette.query = "create new workspace".to_owned();
    crate::state::palette::update_results(&mut state);
    let index = state
        .palette
        .results
        .iter()
        .position(|entry| entry.payload == "action.workspace_create")
        .expect("workspace create action visible");

    let message = crate::state::palette::dispatch_entry(&state, index);
    assert!(matches!(
        message,
        crate::state::palette::PaletteDispatch::Dispatched(Message::Workspace(
            WorkspaceMessage::CreateWorkspaceDialogOpened
        ))
    ));
}

/// RFC-066 D4/D5: there is no `highlighted` cursor any more — the index a
/// click or a keyboard activation dispatches is carried in the message
/// itself. Tests find that index by payload instead of setting a field.
fn palette_payload_index(state: &mut AppState, query: &str, payload: &str) -> usize {
    state.palette.query = query.to_owned();
    crate::state::palette::update_results(state);
    state
        .palette
        .results
        .iter()
        .position(|entry| entry.payload == payload)
        .unwrap_or_else(|| panic!("palette payload {payload} visible for query {query:?}"))
}

#[test]
fn palette_visible_action_rows_do_not_noop() {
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

    for action_id in crate::state::palette::visible_action_ids(&state) {
        let index = palette_payload_index(&mut state, action_id, action_id);
        assert!(
            !matches!(
                crate::state::palette::dispatch_entry(&state, index),
                crate::state::palette::PaletteDispatch::Noop
            ),
            "visible palette action {action_id} must dispatch or be disabled"
        );
    }
}

#[test]
fn palette_changelog_action_is_disabled_until_projects_are_selected() {
    let mut state = make_state();

    state.palette.query = "changelog".to_owned();
    crate::state::palette::update_results(&mut state);
    let entry = state
        .palette
        .results
        .iter()
        .find(|entry| entry.payload == "action.changelog_selected")
        .expect("changelog palette action is listed");
    assert_eq!(entry.disabled_reason_key, Some("plain.disabled.choose_one"));
}

/// Task 119 — the owner's exact path: switch to a workspace where every
/// project sits in the closed "All set" group, then open the command
/// palette. Debug-only in effect (the suite runs debug, where `Catalog::t`'s
/// `debug_assert!` is live) — this is a regression test for a bug that, on
/// the pre-fix code, failed here: `AppState::visible_projects_unavailable_reason_key`
/// (then named without the `_key` suffix) called `self.t(...)` itself and
/// handed the command palette's "Enter selection" row already-translated
/// text instead of a key, which `view/command_palette.rs` then fed to
/// `state.t()` a second time — `missing i18n key: Open a group to choose
/// its projects.`
#[test]
fn switching_to_a_workspace_with_every_project_in_a_closed_group_gives_the_palette_a_real_key() {
    let mut state = make_state();
    let second_project = make_project("Gamma");
    let second_project_id = second_project.id.clone();
    let mut second_workspace = Workspace::new("Second");
    second_workspace.projects = vec![second_project];
    let second_workspace_id = second_workspace.id;
    install_workspaces(
        &mut state,
        vec![Workspace::new("Main"), second_workspace],
        0,
    );

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::WorkspaceSwitched(second_workspace_id)),
    );
    // `WorkspaceSwitched` clears `workspace_status` and starts the real
    // refresh as a `Task` a unit test never runs; stand in for that refresh
    // completing with one clean project, so the dashboard's only tier is
    // "All set" — collapsed by default (`AppConfig::default()`), the
    // owner's exact "every project sits in the closed 'All set' group".
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![make_project_status(second_project_id, None)],
        last_refresh: Some(Timestamp::now()),
    });
    state.load_phase = crate::state::LoadPhase::Ready;

    dispatch(&mut state, Message::Palette(PaletteMessage::Opened));

    for entry in &state.palette.results {
        if let Some(key) = entry.disabled_reason_key {
            assert!(
                state.catalog.contains_key(key),
                "palette entry {:?} carries {key:?} as its disabled_reason_key, \
                 which is not a catalog key — Task 119: that field must hold \
                 a key the view translates itself, never already-translated text",
                entry.payload
            );
        }
    }
}

/// Task 119 §3's sweep — every state the palette's own availability
/// functions distinguish, in both locales: no workspace, no projects
/// registered, every project in a closed group, a filter matching nothing,
/// and no project selected (the selection-dependent actions). A `Disabled`
/// reason that is accidentally already-translated text (as
/// `visible_projects_unavailable_reason_key` used to hand back) is missing
/// from one or both catalogs — `Catalog::contains_key` is the same check
/// `Catalog::t`'s `debug_assert!` makes, without the panic.
#[test]
fn every_palette_disabled_reason_is_a_real_key_in_both_catalogs() {
    type Scenario = (&'static str, fn() -> AppState);
    let scenarios: Vec<Scenario> = vec![
        ("no workspace registered", || make_state()),
        ("a workspace with no projects", || {
            let mut state = make_state();
            install_workspaces(&mut state, vec![Workspace::new("Empty")], 0);
            state.load_phase = crate::state::LoadPhase::Ready;
            state
        }),
        ("every project in a closed group", || {
            let mut state = make_state();
            let project = make_project("Gamma");
            let project_id = project.id.clone();
            let mut workspace = Workspace::new("Main");
            workspace.projects = vec![project];
            install_workspaces(&mut state, vec![workspace], 0);
            state.workspace_status = Some(WorkspaceStatus {
                projects: vec![make_project_status(project_id, None)],
                last_refresh: Some(Timestamp::now()),
            });
            state.load_phase = crate::state::LoadPhase::Ready;
            state
        }),
        ("a filter matching nothing", || {
            let mut state = make_state();
            let (_, _, _) = install_dashboard_projects(&mut state);
            state.filter.search_text = "no-such-project".to_owned();
            state
        }),
        ("nothing selected", || {
            let mut state = make_state();
            let _ = install_dashboard_projects(&mut state);
            state
        }),
    ];

    for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        for (name, build) in &scenarios {
            let mut state = build();
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            crate::state::palette::update_results(&mut state);

            for entry in &state.palette.results {
                if let Some(key) = entry.disabled_reason_key {
                    assert!(
                        state.catalog.contains_key(key),
                        "scenario {name:?}, locale {locale:?}: palette entry \
                         {:?} carries {key:?}, missing from this locale's catalog",
                        entry.payload
                    );
                }
            }
        }
    }
}

#[test]
fn palette_changelog_action_dispatches_selected_project_modal() {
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
    state.selection_mode = true;
    state.selection.selected_ids.insert(project.id.clone());
    let index = palette_payload_index(&mut state, "changelog", "action.changelog_selected");

    assert!(matches!(
        crate::state::palette::dispatch_entry(&state, index),
        crate::state::palette::PaletteDispatch::Dispatched(Message::Changelog(
            ChangelogMessage::BulkOpenRequested
        ))
    ));
}

#[test]
fn palette_project_row_opens_detail_panel() {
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
    let index = palette_payload_index(&mut state, "svc", &project.id.to_string());

    let message = crate::state::palette::dispatch_entry(&state, index);

    assert!(matches!(
        message,
        crate::state::palette::PaletteDispatch::Dispatched(Message::DetailPanel(
            DetailPanelMessage::Opened(id)
        )) if id == project.id
    ));
}

#[test]
fn palette_active_workspace_row_is_disabled() {
    let mut state = make_state();
    let workspace = Workspace::new("Main");
    let workspace_id = workspace.id;
    install_workspaces(&mut state, vec![workspace], 0);
    let index = palette_payload_index(&mut state, "Main", &workspace_id.to_string());

    assert!(matches!(
        crate::state::palette::dispatch_entry(&state, index),
        crate::state::palette::PaletteDispatch::Disabled("palette.disabled.already_open")
    ));
}

#[test]
fn palette_fetch_all_uses_active_workspace_projects() {
    let mut state = make_state();
    let available = make_project("available");
    let missing = make_project("missing");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![available.clone(), missing.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.missing_projects.insert(missing.id.clone());
    state.selection.selected_ids.insert(missing.id.clone());
    state
        .sync
        .project_selection
        .insert(missing.id.clone(), true);

    dispatch(
        &mut state,
        Message::Sync(SyncMessage::BulkFetchAllRequested),
    );

    assert!(state.sync.selected_project_ids.contains(&available.id));
    assert!(!state.sync.selected_project_ids.contains(&missing.id));
    assert_eq!(state.sync.project_selection.get(&available.id), Some(&true));
    assert_eq!(state.sync.project_selection.get(&missing.id), Some(&false));
    let SyncPhase::FetchRunning {
        total,
        done,
        completed,
        ..
    } = &state.sync.phase
    else {
        panic!("expected active workspace fetch to start");
    };
    assert_eq!((*total, *done), (2, 1));
    assert_eq!(completed.len(), 1);
    assert_eq!(completed[0].outcome, ProjectOperationOutcome::Skipped);
}

#[test]
fn palette_remove_project_requires_exactly_one_selected_project() {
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

    let index = palette_payload_index(&mut state, "remove selected", "action.remove_project");
    assert!(matches!(
        crate::state::palette::dispatch_entry(&state, index),
        crate::state::palette::PaletteDispatch::Disabled("plain.disabled.choose_one")
    ));

    state.selection.selected_ids.insert(project.id.clone());
    let index = palette_payload_index(&mut state, "remove selected", "action.remove_project");
    assert!(matches!(
        crate::state::palette::dispatch_entry(&state, index),
        crate::state::palette::PaletteDispatch::Dispatched(Message::Workspace(
            WorkspaceMessage::RemoveProjectRequested(id)
        )) if id == project.id
    ));
}

#[test]
fn palette_next_workspace_switches_in_tab_order() {
    let mut state = make_state();
    let first = Workspace::new("Main");
    let second = Workspace::new("Lab");
    let second_id = second.id;
    install_workspaces(&mut state, vec![first, second], 0);
    let index = palette_payload_index(&mut state, "next workspace", "action.workspace_next");

    assert!(matches!(
        crate::state::palette::dispatch_entry(&state, index),
        crate::state::palette::PaletteDispatch::Dispatched(Message::Workspace(
            WorkspaceMessage::WorkspaceSwitched(id)
        )) if id == second_id
    ));
}

#[test]
fn selection_mode_enter_shows_empty_selection_state() {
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

    dispatch(
        &mut state,
        Message::Selection(SelectionMessage::ModeEntered),
    );

    assert!(state.selection_mode);
    assert_eq!(state.selection.selected_ids.len(), 0);
    assert!(state.selection.anchor_id.is_none());
    assert_eq!(state.selection_summary().selected_count, 0);
}

#[test]
fn selection_mode_entry_label_is_not_select_visible_action() {
    let state = make_state();

    assert_ne!(
        state.t("plain.selection.enter"),
        state.t("plain.select_visible_projects")
    );
}

#[test]
fn selection_last_deselect_keeps_empty_mode_and_clears_anchor() {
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

    dispatch(
        &mut state,
        Message::Selection(SelectionMessage::Toggled(project.id.clone())),
    );
    dispatch(
        &mut state,
        Message::Selection(SelectionMessage::Toggled(project.id.clone())),
    );

    assert!(state.selection_mode);
    assert_eq!(state.selection.selected_ids.len(), 0);
    assert!(state.selection.anchor_id.is_none());
}

#[test]
fn selection_toggle_rejects_project_outside_active_workspace() {
    let mut state = make_state();
    let project = make_project("svc");
    let stale = ProjectId::new();
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project],
            ..Workspace::new("Main")
        }],
        0,
    );

    dispatch(
        &mut state,
        Message::Selection(SelectionMessage::Toggled(stale)),
    );

    assert!(!state.selection_mode);
    assert_eq!(state.selection.selected_ids.len(), 0);
}

#[test]
fn selection_select_all_uses_visible_project_set() {
    let mut state = make_state();
    let visible = make_project("visible");
    let hidden = make_project("hidden");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![visible.clone(), hidden.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.apply_filter(FilterMessage::SearchChanged("visible".to_owned()));

    dispatch(&mut state, Message::Selection(SelectionMessage::SelectAll));

    assert!(state.selection_mode);
    assert!(state.selection.contains(&visible.id));
    assert!(!state.selection.contains(&hidden.id));
}

#[test]
fn workspace_switch_clears_selection_mode() {
    let mut state = make_state();
    let project = make_project("svc");
    let first = Workspace {
        projects: vec![project.clone()],
        ..Workspace::new("Main")
    };
    let second = Workspace::new("Lab");
    let second_id = second.id;
    install_workspaces(&mut state, vec![first, second], 0);
    state.selection_mode = true;
    state.selection.selected_ids.insert(project.id);

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::WorkspaceSwitched(second_id)),
    );

    assert!(!state.selection_mode);
    assert_eq!(state.selection.selected_ids.len(), 0);
}

#[test]
fn project_removal_prunes_selection_and_exits_empty_mode() {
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
    state.selection_mode = true;
    state.selection.selected_ids.insert(project.id.clone());
    state.selection.anchor_id = Some(project.id.clone());

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::RemoveProjectConfirmed(project.id)),
    );

    assert!(!state.selection_mode);
    assert_eq!(state.selection.selected_ids.len(), 0);
    assert!(state.selection.anchor_id.is_none());
}

#[test]
fn bulk_fetch_uses_dashboard_selection_exactly() {
    let mut state = make_state();
    let selected = make_project("selected");
    let other = make_project("other");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![selected.clone(), other.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.selection_mode = true;
    state.selection.selected_ids.insert(selected.id.clone());
    state.sync.project_selection.insert(other.id.clone(), true);

    dispatch(&mut state, Message::Sync(SyncMessage::BulkFetchRequested));

    assert!(state.sync.selected_project_ids.contains(&selected.id));
    assert!(!state.sync.selected_project_ids.contains(&other.id));
    assert_eq!(state.sync.project_selection.get(&selected.id), Some(&true));
    assert_eq!(state.sync.project_selection.get(&other.id), Some(&false));
    let SyncPhase::FetchRunning { total, done, .. } = &state.sync.phase else {
        panic!("expected selected-project fetch to start");
    };
    assert_eq!((*total, *done), (1, 0));
}

#[test]
fn bulk_fetch_empty_dashboard_selection_does_not_start() {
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
    state.selection_mode = true;

    dispatch(&mut state, Message::Sync(SyncMessage::BulkFetchRequested));

    assert!(matches!(state.sync.phase, SyncPhase::Idle));
}

// ---------------------------------------------------------------------------
// RFC-074 Amendment A1 (D6): a tick stays until the user removes it
// ---------------------------------------------------------------------------

/// Handoff §4 row 1, through the real message path: tick three, collapse
/// the group holding two (the bar: "1 selected", then hidden count 2),
/// then expand it again (3 selected, hidden count 0).
#[test]
fn hidden_ticks_survive_collapse_and_summary_counts_both() {
    let mut state = make_state();
    state.config.dashboard_all_set_collapsed = false;
    let shown = make_project("needs-help-co");
    let hidden_a = make_project("all-set-co-a");
    let hidden_b = make_project("all-set-co-b");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![shown.clone(), hidden_a.clone(), hidden_b.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    let mut shown_status = make_project_status(shown.id.clone(), None);
    shown_status.conflict = ConflictStatus {
        has_conflict: true,
        conflict_count: Some(1),
        detection_unavailable: false,
    };
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![
            shown_status,
            make_project_status(hidden_a.id.clone(), None),
            make_project_status(hidden_b.id.clone(), None),
        ],
        last_refresh: None,
    });
    state.selection_mode = true;
    state.selection.toggle(shown.id.clone());
    state.selection.toggle(hidden_a.id.clone());
    state.selection.toggle(hidden_b.id.clone());
    assert_eq!(
        state.selection_summary().selected_count,
        3,
        "sanity: all shown"
    );

    dispatch(
        &mut state,
        Message::Dashboard(DashboardMessage::TierToggled(
            crate::state::dashboard::DashboardTier::AllSet,
        )),
    );
    let summary = state.selection_summary();
    assert_eq!(summary.selected_count, 1);
    assert_eq!(state.selection.selected_ids.len(), 3, "no tick was removed");
    let hidden_count = state.selection.selected_ids.len() - summary.selected_count;
    assert_eq!(hidden_count, 2);

    dispatch(
        &mut state,
        Message::Dashboard(DashboardMessage::TierToggled(
            crate::state::dashboard::DashboardTier::AllSet,
        )),
    );
    let summary = state.selection_summary();
    assert_eq!(summary.selected_count, 3);
    assert_eq!(state.selection.selected_ids.len(), 3);
}

/// Handoff §4 row 2: a background refresh moves a ticked project into the
/// collapsed "All set" tier — it stays ticked, and the summary now counts
/// it as hidden rather than selected.
#[test]
fn background_refresh_never_touches_the_selection() {
    let mut state = make_state();
    state.config.dashboard_all_set_collapsed = true;
    // `WorkspaceStatusRefreshed`'s own handler also checks `repo_exists`
    // against each project's real path — `make_project`'s own stand-in
    // `/tmp` has no `.git`, which would mark it missing (always shown)
    // and mask the collapse this test is about. A real `.git` marker
    // keeps that check out of the way.
    let tmp = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(tmp.path().join(".git")).expect("git marker");
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    // Starts needing help — shown even with "All set" collapsed.
    let mut status = make_project_status(project.id.clone(), None);
    status.conflict = ConflictStatus {
        has_conflict: true,
        conflict_count: Some(1),
        detection_unavailable: false,
    };
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![status],
        last_refresh: None,
    });
    state.selection_mode = true;
    state.selection.toggle(project.id.clone());
    assert_eq!(state.selection_summary().selected_count, 1, "sanity: shown");

    // The refresh resolves the conflict — the project now lands in the
    // collapsed "All set" tier.
    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::WorkspaceStatusRefreshed(
            WorkspaceStatus {
                projects: vec![make_project_status(project.id.clone(), None)],
                last_refresh: Some(Timestamp::now()),
            },
        )),
    );

    assert!(
        state.selection.contains(&project.id),
        "the refresh must not untick it"
    );
    assert_eq!(state.selection_summary().selected_count, 0, "now hidden");
}

/// Handoff §4 row 3: a filter, then a search, hiding a ticked project —
/// the tick survives both, same as a collapse.
#[test]
fn filter_then_search_keep_a_hidden_tick() {
    let mut state = make_state();
    state.config.dashboard_all_set_collapsed = false;
    let needs_help = make_project("needs-help-co");
    let clean = make_project("clean-co");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![needs_help.clone(), clean.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    let mut needs_help_status = make_project_status(needs_help.id.clone(), None);
    needs_help_status.conflict = ConflictStatus {
        has_conflict: true,
        conflict_count: Some(1),
        detection_unavailable: false,
    };
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![
            needs_help_status,
            make_project_status(clean.id.clone(), None),
        ],
        last_refresh: None,
    });
    state.selection_mode = true;
    state.selection.toggle(clean.id.clone());

    dispatch(
        &mut state,
        Message::Filter(FilterMessage::StatusFilterToggled(StatusFilter::NeedsHelp)),
    );
    assert!(
        state.selection.contains(&clean.id),
        "filter must not untick it"
    );
    assert_eq!(state.selection_summary().selected_count, 0);

    dispatch(
        &mut state,
        Message::Filter(FilterMessage::SearchChanged("needs-help".to_owned())),
    );
    assert!(
        state.selection.contains(&clean.id),
        "search must not untick it either"
    );
    assert_eq!(state.selection_summary().selected_count, 0);
}

/// Handoff §4 row 4: Check for updates acts only on the ticked project
/// that is shown, never the hidden one.
#[test]
fn bulk_fetch_ignores_a_hidden_tick() {
    let mut state = make_state();
    state.config.dashboard_all_set_collapsed = false;
    let shown = make_project("needs-help-co");
    let hidden = make_project("all-set-co");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![shown.clone(), hidden.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    let mut shown_status = make_project_status(shown.id.clone(), None);
    shown_status.conflict = ConflictStatus {
        has_conflict: true,
        conflict_count: Some(1),
        detection_unavailable: false,
    };
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![shown_status, make_project_status(hidden.id.clone(), None)],
        last_refresh: None,
    });
    state.selection_mode = true;
    state.selection.toggle(shown.id.clone());
    state.selection.toggle(hidden.id.clone());
    state.config.dashboard_all_set_collapsed = true;
    assert_eq!(
        state.selection_summary().selected_count,
        1,
        "sanity: one shown"
    );

    dispatch(&mut state, Message::Sync(SyncMessage::BulkFetchRequested));

    assert!(state.sync.selected_project_ids.contains(&shown.id));
    assert!(!state.sync.selected_project_ids.contains(&hidden.id));
}

/// Handoff §4 row 4: Get latest safely's own bar/palette action pre-fills
/// the plan with the shown tick only.
#[test]
fn smart_pull_bulk_open_ignores_a_hidden_tick() {
    let mut state = make_state();
    state.config.dashboard_all_set_collapsed = false;
    let shown = make_project("needs-help-co");
    let hidden = make_project("all-set-co");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![shown.clone(), hidden.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    let mut shown_status = make_project_status(shown.id.clone(), Some("origin/main"));
    shown_status.conflict = ConflictStatus {
        has_conflict: true,
        conflict_count: Some(1),
        detection_unavailable: false,
    };
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![
            shown_status,
            make_project_status(hidden.id.clone(), Some("origin/main")),
        ],
        last_refresh: Some(Timestamp::now()),
    });
    state.selection_mode = true;
    state.selection.toggle(shown.id.clone());
    state.selection.toggle(hidden.id.clone());
    state.config.dashboard_all_set_collapsed = true;

    dispatch(&mut state, Message::Sync(SyncMessage::BulkPullRequested));
    dispatch(
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );

    let SyncPhase::AwaitingConfirm(plan) = &state.sync.phase else {
        panic!("expected a reviewed plan");
    };
    assert_eq!(plan.entries.len(), 1, "only the shown tick");
    assert_eq!(plan.entries[0].project_id, shown.id);
}

/// Handoff §4 row 4: Save release point pre-populates from the shown
/// tick only.
#[test]
fn freezer_bulk_open_ignores_a_hidden_tick() {
    let mut state = make_state();
    state.config.dashboard_all_set_collapsed = false;
    let shown = make_project("needs-help-co");
    let hidden = make_project("all-set-co");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![shown.clone(), hidden.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    let mut shown_status = make_project_status(shown.id.clone(), None);
    shown_status.conflict = ConflictStatus {
        has_conflict: true,
        conflict_count: Some(1),
        detection_unavailable: false,
    };
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![shown_status, make_project_status(hidden.id.clone(), None)],
        last_refresh: None,
    });
    state.selection_mode = true;
    state.selection.toggle(shown.id.clone());
    state.selection.toggle(hidden.id.clone());
    state.config.dashboard_all_set_collapsed = true;

    dispatch(
        &mut state,
        Message::Freezer(FreezerMessage::BulkOpenRequested),
    );

    assert_eq!(state.freezer.project_selection.get(&shown.id), Some(&true));
    assert!(!state.freezer.project_selection.contains_key(&hidden.id));
}

/// Handoff §4 row 4: Generate notes pre-populates from the shown tick
/// only.
#[test]
fn changelog_bulk_open_ignores_a_hidden_tick() {
    let mut state = make_state();
    state.config.dashboard_all_set_collapsed = false;
    let shown = make_project("needs-help-co");
    let hidden = make_project("all-set-co");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![shown.clone(), hidden.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    let mut shown_status = make_project_status(shown.id.clone(), None);
    shown_status.conflict = ConflictStatus {
        has_conflict: true,
        conflict_count: Some(1),
        detection_unavailable: false,
    };
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![shown_status, make_project_status(hidden.id.clone(), None)],
        last_refresh: None,
    });
    state.selection_mode = true;
    state.selection.toggle(shown.id.clone());
    state.selection.toggle(hidden.id.clone());
    state.config.dashboard_all_set_collapsed = true;

    dispatch(
        &mut state,
        Message::Changelog(ChangelogMessage::BulkOpenRequested),
    );

    assert_eq!(
        state.changelog.project_selection.get(&shown.id),
        Some(&true)
    );
    assert!(!state.changelog.project_selection.contains_key(&hidden.id));
}

/// Handoff §4 row 4: Change work area treats a hidden extra tick as not
/// selected at all — exactly one shown tick still opens the switcher for
/// it, where two raw ticks (one hidden) would otherwise read as "more
/// than one, choose one work area".
#[test]
fn context_bulk_open_ignores_a_hidden_tick() {
    let mut state = make_state();
    state.config.dashboard_all_set_collapsed = false;
    let shown = make_project("needs-help-co");
    let hidden = make_project("all-set-co");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![shown.clone(), hidden.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    let mut shown_status = make_project_status(shown.id.clone(), None);
    shown_status.conflict = ConflictStatus {
        has_conflict: true,
        conflict_count: Some(1),
        detection_unavailable: false,
    };
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![shown_status, make_project_status(hidden.id.clone(), None)],
        last_refresh: None,
    });
    state.selection_mode = true;
    state.selection.toggle(shown.id.clone());
    state.selection.toggle(hidden.id.clone());
    state.config.dashboard_all_set_collapsed = true;

    dispatch(
        &mut state,
        Message::Context(ContextMessage::BulkOpenRequested),
    );

    assert!(matches!(state.active_modal, ActiveModal::Switch));
    assert!(matches!(
        state.context_ops.phase,
        crate::state::context::ContextPhase::LoadingList(ref id) if *id == shown.id
    ));
}

/// Handoff §4 row 5: in selection mode, with only a hidden tick, the
/// palette's "Get latest safely" is unavailable with "Choose at least one
/// project" — it must not fall back to every project just because the
/// raw selection is non-empty.
#[test]
fn palette_get_latest_hidden_tick_only_is_unavailable() {
    let mut state = make_state();
    state.config.dashboard_all_set_collapsed = true;
    let hidden = make_project("all-set-co");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![hidden.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![make_project_status(hidden.id.clone(), Some("origin/main"))],
        last_refresh: Some(Timestamp::now()),
    });
    state.selection_mode = true;
    state.selection.toggle(hidden.id.clone());
    assert_eq!(
        state.selection_summary().selected_count,
        0,
        "sanity: hidden"
    );

    let index = palette_payload_index(&mut state, "get latest safely", "action.pull_selected");
    let dispatched = crate::state::palette::dispatch_entry(&state, index);
    assert!(
        matches!(
            dispatched,
            crate::state::palette::PaletteDispatch::Disabled("plain.disabled.choose_one")
        ),
        "expected Disabled(choose_one), got {dispatched:?}"
    );
}

/// Handoff §4 row 6: removing one ticked project removes only that one
/// tick — a second, untouched ticked project stays ticked.
#[test]
fn project_removal_prunes_only_that_one_tick() {
    let mut state = make_state();
    let removed = make_project("removed-co");
    let kept = make_project("kept-co");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![removed.clone(), kept.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.selection_mode = true;
    state.selection.toggle(removed.id.clone());
    state.selection.toggle(kept.id.clone());

    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::RemoveProjectConfirmed(removed.id.clone())),
    );

    assert!(!state.selection.contains(&removed.id));
    assert!(state.selection.contains(&kept.id));
    assert!(state.selection_mode, "a tick remains");
}

/// Handoff §4 row 8: Escape on the dashboard, and "Exit selection", clear
/// a hidden tick exactly as they clear a shown one.
#[test]
fn escape_and_exit_selection_clear_a_hidden_tick_too() {
    let mut state = make_state();
    state.config.dashboard_all_set_collapsed = true;
    let hidden = make_project("all-set-co");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![hidden.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    // A project with no recorded status reads as "status unknown" —
    // always shown, never collapsed. Give it a clean, all-set one so
    // this test's own "hidden" premise actually holds.
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![make_project_status(hidden.id.clone(), None)],
        last_refresh: None,
    });
    state.selection_mode = true;
    state.selection.toggle(hidden.id.clone());
    assert_eq!(
        state.selection_summary().selected_count,
        0,
        "sanity: hidden"
    );

    state.screen = Screen::Dashboard;
    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));
    assert!(!state.selection_mode);
    assert_eq!(state.selection.selected_ids.len(), 0);

    state.selection_mode = true;
    state.selection.toggle(hidden.id.clone());
    dispatch(&mut state, Message::Selection(SelectionMessage::ModeExited));
    assert!(!state.selection_mode);
    assert_eq!(state.selection.selected_ids.len(), 0);
}

#[test]
fn context_bulk_open_uses_exactly_one_selected_project() {
    let mut state = make_state();
    let selected = make_project("selected");
    let other = make_project("other");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![selected.clone(), other],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.selection_mode = true;
    state.selection.selected_ids.insert(selected.id.clone());

    dispatch(
        &mut state,
        Message::Context(ContextMessage::BulkOpenRequested),
    );

    assert!(matches!(state.active_modal, ActiveModal::Switch));
    assert!(matches!(
        &state.context_ops.phase,
        ContextPhase::LoadingList(project_id) if project_id == &selected.id
    ));
}

#[test]
fn context_bulk_open_rejects_multiple_selected_projects() {
    let mut state = make_state();
    let first = make_project("first");
    let second = make_project("second");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![first.clone(), second.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.selection_mode = true;
    state.selection.selected_ids.insert(first.id);
    state.selection.selected_ids.insert(second.id);

    dispatch(
        &mut state,
        Message::Context(ContextMessage::BulkOpenRequested),
    );

    assert!(matches!(state.active_modal, ActiveModal::None));
    assert!(matches!(state.context_ops.phase, ContextPhase::Idle));
}

#[test]
fn context_target_choice_preserves_typed_target_and_blocks_dirty_project() {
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
    let mut status = make_project_status(project.id.clone(), Some("origin/main"));
    status.working_tree.uncommitted_count = 1;
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![status],
        last_refresh: Some(Timestamp::now()),
    });
    let target = ContextTarget::GitLocalBranch {
        name: "feature/foo".to_owned(),
    };

    dispatch(
        &mut state,
        Message::Context(ContextMessage::SwitchTargetChosen(
            project.id.clone(),
            target.clone(),
            "feature/foo".to_owned(),
        )),
    );

    assert!(matches!(
        &state.context_ops.phase,
        ContextPhase::ConfirmSwitch {
            target: actual,
            disabled_reason_key: Some("plain.switch.reason_dirty"),
            ..
        } if actual == &target
    ));
}

#[test]
fn context_switch_confirm_does_not_execute_disabled_confirmation() {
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
    let mut status = make_project_status(project.id.clone(), Some("origin/main"));
    status.conflict.has_conflict = true;
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![status],
        last_refresh: Some(Timestamp::now()),
    });

    dispatch(
        &mut state,
        Message::Context(ContextMessage::SwitchTargetChosen(
            project.id,
            ContextTarget::GitLocalBranch {
                name: "main".to_owned(),
            },
            "main".to_owned(),
        )),
    );
    dispatch(
        &mut state,
        Message::Context(ContextMessage::SwitchConfirmed),
    );

    assert!(matches!(
        &state.context_ops.phase,
        ContextPhase::ConfirmSwitch {
            disabled_reason_key: Some("plain.switch.reason_conflict"),
            ..
        }
    ));
}

#[test]
fn smart_pull_bulk_open_enters_planning_for_dashboard_selection() {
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
    state.selection.selected_ids.insert(project.id.clone());

    dispatch(&mut state, Message::Sync(SyncMessage::BulkPullRequested));

    assert!(matches!(state.active_modal, ActiveModal::Pull));
    assert!(matches!(state.sync.phase, SyncPhase::Planning));
    assert!(state.sync.selected_project_ids.contains(&project.id));
}

#[test]
fn smart_pull_plan_keeps_mixed_no_upstream_project_skipped() {
    let mut state = make_state();
    let with_upstream = make_project("with-upstream");
    let no_upstream = make_project("no-upstream");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![with_upstream.clone(), no_upstream.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![
            make_project_status(with_upstream.id.clone(), Some("origin/main")),
            make_project_status(no_upstream.id.clone(), None),
        ],
        last_refresh: Some(Timestamp::now()),
    });
    state
        .selection
        .selected_ids
        .insert(with_upstream.id.clone());
    state.selection.selected_ids.insert(no_upstream.id.clone());

    dispatch(&mut state, Message::Sync(SyncMessage::BulkPullRequested));
    dispatch(
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );

    let SyncPhase::AwaitingConfirm(plan) = &state.sync.phase else {
        panic!("expected reviewed plan");
    };
    assert_eq!(plan.entries.len(), 2);
    assert_eq!(plan.pull_count(), 1);
    assert_eq!(plan.excluded_count(), 1);
    let skipped = plan
        .entries
        .iter()
        .find(|entry| entry.project_id == no_upstream.id)
        .expect("no-upstream row");
    assert_eq!(skipped.disposition, SmartPullDisposition::Excluded);
    assert_eq!(skipped.skip_reason, Some(SmartPullSkipReason::NoUpstream));
}

/// RFC-074 Stage 2 handoff §4 row 1: the palette's own "Get latest
/// safely", with nothing selected, opens a plan for every project in the
/// workspace — the real message path (the palette's `dispatch_entry`,
/// not a hand-built `BulkPullRequested`).
#[test]
fn palette_get_latest_with_no_selection_opens_the_plan_for_every_project() {
    let mut state = make_state();
    let a = make_project("api-gateway");
    let b = make_project("billing-service");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![a.clone(), b.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![
            make_project_status(a.id.clone(), Some("origin/main")),
            make_project_status(b.id.clone(), Some("origin/main")),
        ],
        last_refresh: Some(Timestamp::now()),
    });
    assert_eq!(
        state.selection.selected_ids.len(),
        0,
        "sanity: nothing selected"
    );

    let index = palette_payload_index(&mut state, "get latest safely", "action.pull_selected");
    let dispatched = crate::state::palette::dispatch_entry(&state, index);
    let crate::state::palette::PaletteDispatch::Dispatched(msg) = dispatched else {
        panic!("expected a dispatched message, got {dispatched:?}");
    };
    dispatch(&mut state, msg);
    dispatch(
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );

    let SyncPhase::AwaitingConfirm(plan) = &state.sync.phase else {
        panic!("expected a reviewed plan");
    };
    assert_eq!(
        plan.entries.len(),
        2,
        "the plan must cover every project in the workspace"
    );
    let plan_ids: std::collections::HashSet<_> =
        plan.entries.iter().map(|e| e.project_id.clone()).collect();
    assert!(plan_ids.contains(&a.id));
    assert!(plan_ids.contains(&b.id));
    // Not merely present as an *entry* — each must actually be treated as
    // selected (`Pull`, since both are clean with an upstream), never
    // `Excluded`/`Deselected`. Caught a real bug exactly here: `build_plan`
    // reads its own `project_selection` map, separate from the entries
    // list itself, and an earlier version of `BulkPullRequested` populated
    // that map from the (empty) real selection — marking every project
    // "not selected for this run" even though the plan's own row list
    // correctly named all of them.
    for entry in &plan.entries {
        assert_eq!(
            entry.disposition,
            SmartPullDisposition::Pull,
            "project {} must be treated as selected, not skipped",
            entry.project_name
        );
        assert_eq!(entry.skip_reason, None);
    }
}

/// Handoff §4 row 2: with a selection, the palette's "Get latest safely"
/// still acts on the selection only — D1's own "with a selection, it acts
/// on the selection, as today" is unchanged by this stage.
#[test]
fn palette_get_latest_with_a_selection_still_acts_on_the_selection_only() {
    let mut state = make_state();
    // Both projects are otherwise clean, so they would land in the
    // "All set" tier, collapsed by default — hidden, not merely
    // unselected. RFC-074 Amendment A1 (D6): the ticked project must be
    // *shown* for this test's own premise ("the selection, not everyone")
    // to hold at all.
    state.config.dashboard_all_set_collapsed = false;
    let selected = make_project("api-gateway");
    let not_selected = make_project("billing-service");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![selected.clone(), not_selected.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![
            make_project_status(selected.id.clone(), Some("origin/main")),
            make_project_status(not_selected.id.clone(), Some("origin/main")),
        ],
        last_refresh: Some(Timestamp::now()),
    });
    state.selection_mode = true;
    state.selection.selected_ids.insert(selected.id.clone());

    let index = palette_payload_index(&mut state, "get latest safely", "action.pull_selected");
    let dispatched = crate::state::palette::dispatch_entry(&state, index);
    let crate::state::palette::PaletteDispatch::Dispatched(msg) = dispatched else {
        panic!("expected a dispatched message, got {dispatched:?}");
    };
    dispatch(&mut state, msg);
    dispatch(
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );

    let SyncPhase::AwaitingConfirm(plan) = &state.sync.phase else {
        panic!("expected a reviewed plan");
    };
    assert_eq!(
        plan.entries.len(),
        1,
        "only the selected project, not the whole workspace"
    );
    assert_eq!(plan.entries[0].project_id, selected.id);
}

/// Handoff §1: with no selection, available whenever any project in the
/// workspace has a shared source — true even when the projects *with* an
/// upstream are not the ones a hypothetical selection would have named,
/// since there is no selection to narrow it by here at all.
#[test]
fn palette_get_latest_with_no_selection_and_no_upstream_anywhere_is_disabled() {
    let mut state = make_state();
    let a = make_project("api-gateway");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![a.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![make_project_status(a.id.clone(), None)],
        last_refresh: Some(Timestamp::now()),
    });

    state.palette.query = "get latest safely".to_owned();
    crate::state::palette::update_results(&mut state);
    let entry = state
        .palette
        .results
        .iter()
        .find(|entry| entry.payload == "action.pull_selected")
        .expect("\"Get latest safely\" is listed even when disabled");
    assert_eq!(
        entry.disabled_reason_key,
        Some("plain.disabled.no_upstream")
    );
}

/// RFC-074 Stage 3 handoff §2 row 3: the real message path — one row's
/// own "Get latest safely" opens a plan for that project alone, with its
/// own row reading "Get latest" and the summary "Get latest: 1", even
/// though a second, unrelated project also exists in the workspace.
#[test]
fn row_pull_requested_opens_a_plan_for_that_one_project_only() {
    let mut state = make_state();
    let target = make_project("api-gateway");
    let other = make_project("billing-service");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![target.clone(), other.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    // RFC-074 Amendment A2 D7: `target` has updates known (`behind` > 0),
    // so its row and the summary read "Get latest" rather than "Check,
    // then get anything new".
    let target_status =
        make_project_status_detailed(target.id.clone(), Some("origin/main"), 1, 0, false);
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![
            target_status,
            make_project_status(other.id.clone(), Some("origin/main")),
        ],
        last_refresh: Some(Timestamp::now()),
    });

    dispatch(
        &mut state,
        Message::Sync(SyncMessage::RowPullRequested(target.id.clone())),
    );
    dispatch(
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );

    let SyncPhase::AwaitingConfirm(plan) = &state.sync.phase else {
        panic!("expected a reviewed plan");
    };
    assert_eq!(
        plan.entries.len(),
        1,
        "the plan must cover that one project only, not the whole workspace"
    );
    assert_eq!(plan.entries[0].project_id, target.id);
    assert_eq!(plan.entries[0].disposition, SmartPullDisposition::Pull);

    let segments = crate::view::overlays::plan_summary_segments(&state, plan);
    assert_eq!(segments, vec!["Get latest: 1"]);
}

/// RFC-074 Amendment A2 D7's own demo mix, through the real message
/// path: one project behind, three clean with upstream and none behind,
/// one dirty, one conflicted — in both languages.
#[test]
fn smart_pull_plan_counts_updates_known_apart_in_both_languages() {
    let cases = [
        (
            knotra_ui::i18n::Locale::En,
            vec![
                "Get latest: 1",
                "Check, then get anything new: 3",
                "Only check for updates: 1",
                "Skip: 1",
            ],
        ),
        (
            knotra_ui::i18n::Locale::Ja,
            vec![
                "最新を取得: 1",
                "確認して、新しいものがあれば取得: 3",
                "更新の確認のみ: 1",
                "スキップ: 1",
            ],
        ),
    ];

    for (locale, expected) in cases {
        let mut state = make_state();
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);

        let behind = make_project("behind");
        let clean_a = make_project("clean-a");
        let clean_b = make_project("clean-b");
        let clean_c = make_project("clean-c");
        let dirty = make_project("dirty");
        let conflicted = make_project("conflicted");
        install_workspaces(
            &mut state,
            vec![Workspace {
                projects: vec![
                    behind.clone(),
                    clean_a.clone(),
                    clean_b.clone(),
                    clean_c.clone(),
                    dirty.clone(),
                    conflicted.clone(),
                ],
                ..Workspace::new("Main")
            }],
            0,
        );
        state.workspace_status = Some(WorkspaceStatus {
            projects: vec![
                make_project_status_detailed(behind.id.clone(), Some("origin/main"), 1, 0, false),
                make_project_status_detailed(clean_a.id.clone(), Some("origin/main"), 0, 0, false),
                make_project_status_detailed(clean_b.id.clone(), Some("origin/main"), 0, 0, false),
                make_project_status_detailed(clean_c.id.clone(), Some("origin/main"), 0, 0, false),
                make_project_status_detailed(dirty.id.clone(), Some("origin/main"), 0, 2, false),
                make_project_status_detailed(
                    conflicted.id.clone(),
                    Some("origin/main"),
                    0,
                    0,
                    true,
                ),
            ],
            last_refresh: Some(Timestamp::now()),
        });

        dispatch(&mut state, Message::Sync(SyncMessage::BulkPullRequested));
        dispatch(
            &mut state,
            Message::Sync(SyncMessage::SmartPullPlanRequested),
        );

        let SyncPhase::AwaitingConfirm(plan) = &state.sync.phase else {
            panic!("locale {locale:?}: expected a reviewed plan");
        };
        assert_eq!(plan.entries.len(), 6, "locale {locale:?}");

        let segments = crate::view::overlays::plan_summary_segments(&state, plan);
        assert_eq!(segments, expected, "locale {locale:?}");
    }
}

/// RFC-074 Amendment A2 D7: a background refresh that arrives while a
/// plan is awaiting confirmation must not change that plan's rows or its
/// summary line — `updates_known` was frozen when the plan was built,
/// and only building a new plan can change it.
#[test]
fn smart_pull_plan_summary_unchanged_by_a_background_refresh_during_planning() {
    let mut state = make_state();
    let p = make_project("svc");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![p.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![make_project_status_detailed(
            p.id.clone(),
            Some("origin/main"),
            0,
            0,
            false,
        )],
        last_refresh: Some(Timestamp::now()),
    });

    dispatch(&mut state, Message::Sync(SyncMessage::BulkPullRequested));
    dispatch(
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );

    let segments_before = {
        let SyncPhase::AwaitingConfirm(plan) = &state.sync.phase else {
            panic!("expected a reviewed plan");
        };
        crate::view::overlays::plan_summary_segments(&state, plan)
    };
    assert_eq!(segments_before, vec!["Check, then get anything new: 1"]);

    // The background refresh reports updates for the same project now —
    // the plan already shown must read exactly as it did before.
    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::WorkspaceStatusRefreshed(
            WorkspaceStatus {
                projects: vec![make_project_status_detailed(
                    p.id.clone(),
                    Some("origin/main"),
                    3,
                    0,
                    false,
                )],
                last_refresh: Some(Timestamp::now()),
            },
        )),
    );

    let SyncPhase::AwaitingConfirm(plan_after) = &state.sync.phase else {
        panic!("expected the plan to remain awaiting confirmation");
    };
    assert_eq!(plan_after.entries.len(), 1);
    let segments_after = crate::view::overlays::plan_summary_segments(&state, plan_after);
    assert_eq!(
        segments_after, segments_before,
        "the frozen plan's own text must not change under the user"
    );
}

#[test]
fn smart_pull_skipped_completion_persists_without_success_or_failure_count() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    let mut state = make_state_with_paths(paths.clone());
    let project = make_project("svc");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );

    let plan = SmartPullPlan {
        id: OperationId::new(),
        entries: vec![SmartPullPlanEntry {
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            is_dirty: false,
            has_conflict: false,
            skip_reason: Some(SmartPullSkipReason::NoUpstream),
            disposition: SmartPullDisposition::Excluded,
        }],
    };
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::SmartPullExecution)
        .expect("acquire smart-pull lease");
    state.sync.phase = SyncPhase::PullRunning {
        plan,
        lease_id,
        started_at: Timestamp::now(),
        completed: Vec::new(),
    };

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::SmartPullProjectCompleted {
            lease_id,
            progress: Box::new(SmartPullProgress {
                project_id: project.id.clone(),
                project_name: project.name.clone(),
                result: ProjectOperationResult {
                    project_id: project.id.clone(),
                    project_name: Some(project.name.clone()),
                    outcome: ProjectOperationOutcome::Skipped,
                    success: true,
                    skip_reason: Some("retry:not_in_active_workspace".to_owned()),
                    commands_executed: vec![],
                    stdout: "[excluded]".to_owned(),
                    stderr: String::new(),
                    exit_code: Some(0),
                    error_message: None,
                },
                recovery_hint: None,
            }),
        }),
    );

    let SyncPhase::Done(result) = &state.sync.phase else {
        panic!("expected result phase");
    };
    assert_eq!(result.success_count(), 0);
    assert_eq!(result.fail_count(), 0);
    assert_eq!(result.skipped_count(), 1);
    assert_eq!(state.operation_logs.len(), 1);
    assert_eq!(
        state.operation_logs[0].result.successful_projects().len(),
        0
    );
    assert_eq!(state.operation_logs[0].result.failed_projects().len(), 0);
    assert_eq!(state.operation_logs[0].result.skipped_projects().len(), 1);

    let loaded = crate::persistence::load_recent_logs(&paths, 10).logs;
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].result.skipped_projects().len(), 1);
    assert_eq!(
        loaded[0].result.per_project[0].skip_reason.as_deref(),
        Some("retry:not_in_active_workspace")
    );
}

fn install_running_smart_pull(state: &mut AppState) {
    let project = make_project("svc");
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::SmartPullExecution)
        .expect("acquire smart-pull lease");
    state.active_modal = ActiveModal::Pull;
    state.sync.phase = SyncPhase::PullRunning {
        plan: SmartPullPlan {
            id: OperationId::new(),
            entries: vec![SmartPullPlanEntry {
                project_id: project.id.clone(),
                project_name: project.name,
                is_dirty: false,
                has_conflict: false,
                skip_reason: None,
                disposition: SmartPullDisposition::Pull,
            }],
        },
        lease_id,
        started_at: Timestamp::now(),
        completed: Vec::new(),
    };
}

#[test]
fn smart_pull_running_modal_close_keeps_progress_visible() {
    let mut state = make_state();
    install_running_smart_pull(&mut state);

    dispatch(&mut state, Message::Sync(SyncMessage::ModalClosed));

    assert!(matches!(state.active_modal, ActiveModal::Pull));
    assert!(matches!(state.sync.phase, SyncPhase::PullRunning { .. }));
}

#[test]
fn smart_pull_running_escape_keeps_progress_visible() {
    let mut state = make_state();
    install_running_smart_pull(&mut state);

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));

    assert!(matches!(state.active_modal, ActiveModal::Pull));
    assert!(matches!(state.sync.phase, SyncPhase::PullRunning { .. }));
}

#[test]
fn shortcut_open_context_ops_does_nothing_while_a_window_is_open() {
    let mut state = make_state();
    install_running_smart_pull(&mut state);

    dispatch(
        &mut state,
        Message::Shortcut(ShortcutMessage::OpenContextOps),
    );

    assert!(matches!(state.active_modal, ActiveModal::Pull));
    assert!(matches!(state.sync.phase, SyncPhase::PullRunning { .. }));
}

#[test]
fn freezer_bulk_open_initializes_dashboard_selection() {
    let mut state = make_state();
    let selected = make_project("selected");
    let other = make_project("other");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![selected.clone(), other.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.selection.selected_ids.insert(selected.id.clone());

    dispatch(
        &mut state,
        Message::Freezer(FreezerMessage::BulkOpenRequested),
    );

    assert!(matches!(state.active_modal, ActiveModal::Tag));
    assert!(matches!(state.freezer.phase, FreezerPhase::Idle));
    assert_eq!(state.freezer.project_selection.len(), 1);
    assert_eq!(
        state.freezer.project_selection.get(&selected.id),
        Some(&true)
    );
    assert!(!state.freezer.project_selection.contains_key(&other.id));
}

#[test]
fn changelog_bulk_open_initializes_dashboard_selection() {
    let mut state = make_state();
    let selected = make_project("selected");
    let other = make_project("other");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![selected.clone(), other.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.selection.selected_ids.insert(selected.id.clone());

    dispatch(
        &mut state,
        Message::Changelog(ChangelogMessage::BulkOpenRequested),
    );

    assert!(matches!(state.active_modal, ActiveModal::Changelog));
    assert!(matches!(state.changelog.phase, ChangelogPhase::Idle));
    assert_eq!(state.changelog.project_selection.len(), 1);
    assert_eq!(
        state.changelog.project_selection.get(&selected.id),
        Some(&true)
    );
    assert!(!state.changelog.project_selection.contains_key(&other.id));
}

#[test]
fn changelog_bulk_open_rejects_empty_selection() {
    let mut state = make_state();
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![make_project("svc")],
            ..Workspace::new("Main")
        }],
        0,
    );

    dispatch(
        &mut state,
        Message::Changelog(ChangelogMessage::BulkOpenRequested),
    );

    assert!(matches!(state.active_modal, ActiveModal::None));
    assert!(state.changelog.project_selection.is_empty());
}

#[test]
fn changelog_late_background_result_is_ignored_after_close() {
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
    state
        .changelog
        .project_selection
        .insert(project.id.clone(), true);
    state.changelog.since_ref = "v1.1.0".to_owned();
    let request_id = state.changelog.begin_collection();

    dispatch(
        &mut state,
        Message::Changelog(ChangelogMessage::ModalClosed),
    );
    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::ChangelogDraftReady {
            request_id,
            draft: make_changelog_draft(&project, vec![make_commit("abcdef123456", "Add notes")]),
        }),
    );

    assert!(matches!(state.active_modal, ActiveModal::None));
    assert!(!matches!(state.changelog.phase, ChangelogPhase::Ready(_)));
}

#[test]
fn changelog_since_edit_during_collection_returns_to_idle_and_ignores_late_result() {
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
    state
        .changelog
        .project_selection
        .insert(project.id.clone(), true);
    state.changelog.since_ref = "v1.1.0".to_owned();
    let request_id = state.changelog.begin_collection();

    dispatch(
        &mut state,
        Message::Changelog(ChangelogMessage::SinceRefChanged("v1.2.0".to_owned())),
    );
    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::ChangelogDraftReady {
            request_id,
            draft: make_changelog_draft(&project, vec![make_commit("abcdef123456", "Add notes")]),
        }),
    );

    assert_eq!(state.changelog.since_ref, "v1.2.0");
    assert!(matches!(state.changelog.phase, ChangelogPhase::Idle));
    assert_eq!(state.changelog.active_request_id, None);
}

#[test]
fn changelog_background_result_sets_ready_for_active_request() {
    let mut state = make_state();
    let project = make_project("svc");
    let request_id = state.changelog.begin_collection();

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::ChangelogDraftReady {
            request_id,
            draft: make_changelog_draft(&project, vec![make_commit("abcdef123456", "Add notes")]),
        }),
    );

    assert!(matches!(state.changelog.phase, ChangelogPhase::Ready(_)));
    assert_eq!(state.changelog.active_request_id, None);
}

#[test]
fn changelog_copy_requested_uses_localized_status_feedback() {
    let mut state = make_state();
    let project = make_project("svc");
    state.changelog.phase = ChangelogPhase::Ready(make_changelog_draft(
        &project,
        vec![make_commit("abcdef123456", "Add notes")],
    ));

    dispatch(
        &mut state,
        Message::Changelog(ChangelogMessage::CopyRequested),
    );

    let status = state.status_bar.as_deref().unwrap_or_default();
    assert!(status.starts_with(state.t("plain.changelog.copied_prefix")));
    assert!(status.ends_with(state.t("plain.changelog.copied_suffix")));
}

#[test]
fn changelog_preview_uses_markdown_not_debug_output() {
    let project = make_project("svc");
    let draft = make_changelog_draft(&project, vec![make_commit("abcdef123456", "Add notes")]);

    let preview = crate::view::bulk_modals::changelog_markdown_preview(&draft);

    assert!(preview.contains("# Changelog"));
    assert!(preview.contains("## svc"));
    assert!(preview.contains("Add notes"));
    assert!(!preview.contains("ChangelogDraft"));
    assert!(!preview.contains("ProjectCommits"));
}

#[test]
fn changelog_result_counts_include_no_change_and_error_projects() {
    let ok_project = make_project("ok");
    let empty_project = make_project("empty");
    let failed_project = make_project("failed");
    let draft = ChangelogDraft {
        release_name: "v1.2.0".to_owned(),
        generated_at: Timestamp::now(),
        projects: vec![
            ProjectCommits {
                project_id: ok_project.id,
                project_name: ok_project.name,
                since_ref: "v1.1.0".to_owned(),
                entries: vec![make_commit("abcdef123456", "Add notes")],
                error: None,
            },
            ProjectCommits {
                project_id: empty_project.id,
                project_name: empty_project.name,
                since_ref: "v1.1.0".to_owned(),
                entries: Vec::new(),
                error: None,
            },
            ProjectCommits {
                project_id: failed_project.id,
                project_name: failed_project.name,
                since_ref: "v1.1.0".to_owned(),
                entries: Vec::new(),
                error: Some("bad ref".to_owned()),
            },
        ],
    };

    let counts = crate::view::bulk_modals::changelog_result_counts(&draft);

    assert_eq!(counts.total_commits, 1);
    assert_eq!(counts.projects_with_commits, 1);
    assert_eq!(counts.projects_without_changes, 1);
    assert_eq!(counts.projects_with_errors, 1);
}

#[test]
fn freezer_execute_confirmed_enters_executing_from_ready_validation() {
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
    state.freezer.phase =
        FreezerPhase::ValidationReady(ready_freeze_validation(&project, "v1.0.0"));

    dispatch(
        &mut state,
        Message::Freezer(FreezerMessage::ExecuteConfirmed),
    );

    assert!(matches!(state.freezer.phase, FreezerPhase::Executing));
    assert!(state.freezer.execution_started_at.is_some());
}

#[test]
fn freezer_execute_requires_at_least_one_ready_project() {
    let mut state = make_state();
    state.freezer.phase = FreezerPhase::ValidationReady(FreezeValidation {
        freeze_name: "v1.0.0".to_owned(),
        entries: Vec::new(),
    });

    dispatch(
        &mut state,
        Message::Freezer(FreezerMessage::ExecuteConfirmed),
    );

    assert!(matches!(
        state.freezer.phase,
        FreezerPhase::ValidationReady(_)
    ));
    assert!(state.freezer.execution_started_at.is_none());
}

fn install_running_freezer(state: &mut AppState) {
    state.active_modal = ActiveModal::Tag;
    state.freezer.phase = FreezerPhase::Executing;
    state.freezer.execution_started_at = Some(Timestamp::now());
}

#[test]
fn freezer_running_modal_close_keeps_progress_visible() {
    let mut state = make_state();
    install_running_freezer(&mut state);

    dispatch(
        &mut state,
        Message::Freezer(FreezerMessage::BulkModalClosed),
    );

    assert!(matches!(state.active_modal, ActiveModal::Tag));
    assert!(matches!(state.freezer.phase, FreezerPhase::Executing));
}

#[test]
fn freezer_running_escape_keeps_progress_visible() {
    let mut state = make_state();
    install_running_freezer(&mut state);

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));

    assert!(matches!(state.active_modal, ActiveModal::Tag));
    assert!(matches!(state.freezer.phase, FreezerPhase::Executing));
}

#[test]
fn shortcut_open_freezer_does_nothing_while_a_window_is_open() {
    let mut state = make_state();
    install_running_freezer(&mut state);
    let started_at = state.freezer.execution_started_at;

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::OpenFreezer));

    assert!(matches!(state.freezer.phase, FreezerPhase::Executing));
    assert!(matches!(state.active_modal, ActiveModal::Tag));
    assert_eq!(state.freezer.execution_started_at, started_at);
}

#[test]
fn shortcut_focus_search_does_nothing_while_a_window_is_open() {
    let mut state = make_state();
    install_running_freezer(&mut state);
    state.screen = Screen::History;

    dispatch(
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusSearchBare),
    );
    assert_eq!(state.screen, Screen::History);

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::FocusSearch));
    assert_eq!(state.screen, Screen::History);
}

#[test]
fn shortcut_refresh_does_nothing_while_a_window_is_open() {
    let mut state = make_state();
    install_running_freezer(&mut state);
    state.is_refreshing = false;

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Refresh));

    assert!(!state.is_refreshing);
}

/// RFC-071 D11: zoom "work[s] only when no window is open" — unlike
/// `Refresh`/`OpenContextOps`/`OpenFreezer` (Task 095's exemption, which
/// let those act on the screen behind an open window), zoom has none, so
/// all three shortcuts must leave `zoom_percent` untouched while a window
/// is open.
#[test]
fn zoom_shortcuts_do_nothing_while_a_window_is_open() {
    let mut state = make_state();
    install_running_freezer(&mut state);
    let before = state.config.zoom_percent;

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::ZoomIn));
    assert_eq!(state.config.zoom_percent, before);

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::ZoomOut));
    assert_eq!(state.config.zoom_percent, before);

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::ZoomReset));
    assert_eq!(state.config.zoom_percent, before);
}

/// RFC-066 D7: `Ctrl+R` now sends the exact message the "Check now" button
/// sends (`WorkspaceMessage::RefreshRequested`), not `handle_tick` directly
/// — the two were not quite identical: only `RefreshRequested` sets
/// `status_bar`, so Ctrl+R used to refresh silently where the button did
/// not.
#[test]
fn shortcut_refresh_sets_the_status_bar_like_the_check_now_button() {
    let mut state = make_state();
    state.is_refreshing = false;
    state.status_bar = None;

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Refresh));

    assert!(state.is_refreshing);
    assert!(state.status_bar.is_some());
}

#[test]
fn changelog_escape_clears_stale_collection_like_close_does() {
    let mut state = make_state();
    state.active_modal = ActiveModal::Changelog;
    state.changelog.phase = ChangelogPhase::Collecting;
    state.changelog.active_request_id = Some(7);

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));

    assert!(matches!(state.active_modal, ActiveModal::None));
    assert_eq!(state.changelog.active_request_id, None);
}

#[test]
fn smart_pull_escape_clears_retry_exclusions_like_close_does() {
    let mut state = make_state();
    state.active_modal = ActiveModal::Pull;
    state.sync.phase = SyncPhase::AwaitingConfirm(SmartPullPlan {
        id: OperationId::new(),
        entries: Vec::new(),
    });
    state.sync.retry_exclusions = vec![RetryExclusion {
        project_id: ProjectId::new(),
        reason: RetryExclusionReason::StatusUnavailable,
    }];

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));

    assert!(matches!(state.active_modal, ActiveModal::None));
    assert!(state.sync.retry_exclusions.is_empty());
}

#[test]
fn freezer_completion_persists_log_and_offers_git_push() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    let mut state = make_state_with_paths(paths.clone());
    let project = make_project("svc");
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![make_project_status_with_kind(
            project.id.clone(),
            VcsKind::Git,
        )],
        last_refresh: Some(Timestamp::now()),
    });
    state.freezer.execution_started_at = Some(Timestamp::now());
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::FreezeExecution)
        .expect("acquire freezer lease");

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::FreezeExecutionDone {
            lease_id,
            result: FreezeResult {
                freeze_name: "v1.0.0".to_owned(),
                project_results: vec![FreezeProjectResult {
                    project_id: project.id.clone(),
                    project_name: project.name.clone(),
                    success: true,
                    commands_executed: vec!["git tag v1.0.0".to_owned()],
                    stdout: String::new(),
                    stderr: String::new(),
                    rollback_attempted: false,
                    rollback_succeeded: None,
                    recovery_hint: None,
                }],
                outcome: FreezeOutcome::Success,
            },
        }),
    );

    assert!(matches!(state.freezer.phase, FreezerPhase::Done(_)));
    assert_eq!(state.operation_logs.len(), 1);
    assert_eq!(state.operation_logs[0].result.kind, OperationKind::Freeze);
    let pending = state.pending_tag_push.as_ref().expect("pending push offer");
    assert_eq!(pending.freeze_name, "v1.0.0");
    assert_eq!(pending.project_ids, vec![project.id.clone()]);

    let loaded = crate::persistence::load_recent_logs(&paths, 10).logs;
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].result.kind, OperationKind::Freeze);
}

#[test]
fn freezer_completion_does_not_offer_jj_push() {
    let mut state = make_state();
    let project = make_project("svc");
    install_pending_push(&mut state, "v1.0.0", ProjectId::new());
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![make_project_status_with_kind(
            project.id.clone(),
            VcsKind::Jujutsu,
        )],
        last_refresh: Some(Timestamp::now()),
    });
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::FreezeExecution)
        .expect("acquire freezer lease");

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::FreezeExecutionDone {
            lease_id,
            result: FreezeResult {
                freeze_name: "v1.0.0".to_owned(),
                project_results: vec![FreezeProjectResult {
                    project_id: project.id.clone(),
                    project_name: project.name,
                    success: true,
                    commands_executed: vec!["jj bookmark create v1.0.0 -r @".to_owned()],
                    stdout: String::new(),
                    stderr: String::new(),
                    rollback_attempted: false,
                    rollback_succeeded: None,
                    recovery_hint: None,
                }],
                outcome: FreezeOutcome::Success,
            },
        }),
    );

    assert!(state.pending_tag_push.is_none());
}

#[test]
fn freezer_non_success_result_clears_stale_push_offer() {
    let mut state = make_state();
    let project = make_project("svc");
    install_pending_push(&mut state, "v1.0.0", ProjectId::new());
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![make_project_status_with_kind(
            project.id.clone(),
            VcsKind::Git,
        )],
        last_refresh: Some(Timestamp::now()),
    });
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::FreezeExecution)
        .expect("acquire freezer lease");

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::FreezeExecutionDone {
            lease_id,
            result: FreezeResult {
                freeze_name: "v1.0.0".to_owned(),
                project_results: vec![FreezeProjectResult {
                    project_id: project.id.clone(),
                    project_name: project.name,
                    success: false,
                    commands_executed: vec!["git tag v1.0.0".to_owned()],
                    stdout: String::new(),
                    stderr: "failed".to_owned(),
                    rollback_attempted: false,
                    rollback_succeeded: None,
                    recovery_hint: None,
                }],
                outcome: FreezeOutcome::RolledBack,
            },
        }),
    );

    assert!(state.pending_tag_push.is_none());
}

#[test]
fn freezer_start_execution_clears_stale_push_offer() {
    let mut state = make_state();
    let project = make_project("svc");
    install_pending_push(&mut state, "v0.9.0", project.id.clone());
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    state.freezer.phase =
        FreezerPhase::ValidationReady(ready_freeze_validation(&project, "v1.0.0"));

    dispatch(
        &mut state,
        Message::Freezer(FreezerMessage::ExecuteConfirmed),
    );

    assert!(state.pending_tag_push.is_none());
    assert!(matches!(state.freezer.phase, FreezerPhase::Executing));
}

#[test]
fn tag_push_decline_clears_pending_offer() {
    let mut state = make_state();
    let project = make_project("svc");
    install_pending_push(&mut state, "v1.0.0", project.id);

    dispatch(&mut state, Message::TagPush(TagPushMessage::PushDeclined));

    assert!(state.pending_tag_push.is_none());
}

#[test]
fn conflict_mark_resolved_request_enters_operating_for_git_project() {
    let tmp = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(tmp.path().join(".git")).expect("git marker");
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());
    let mut state = make_state();
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );

    dispatch(
        &mut state,
        Message::ConflictOps(ConflictOpsMessage::MarkResolvedRequested {
            project_id: project.id.clone(),
            file_path: "src/lib.rs".to_owned(),
        }),
    );

    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Operating { .. }
    ));
}

#[test]
fn conflict_mark_resolved_request_rejects_jj_project() {
    let tmp = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(tmp.path().join(".jj")).expect("jj marker");
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());
    let mut state = make_state();
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );

    dispatch(
        &mut state,
        Message::ConflictOps(ConflictOpsMessage::MarkResolvedRequested {
            project_id: project.id.clone(),
            file_path: "src/lib.rs".to_owned(),
        }),
    );

    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Done { success: false, .. }
    ));
}

#[test]
fn conflict_abort_request_requires_git_merge_state() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let git_dir = tmp.path().join(".git");
    std::fs::create_dir(&git_dir).expect("git marker");
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());
    let mut state = make_state();
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );

    dispatch(
        &mut state,
        Message::ConflictOps(ConflictOpsMessage::AbortMergeRequested(project.id.clone())),
    );
    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Done { success: false, .. }
    ));

    std::fs::write(git_dir.join("MERGE_HEAD"), "merge").expect("merge marker");
    dispatch(
        &mut state,
        Message::ConflictOps(ConflictOpsMessage::AbortMergeRequested(project.id.clone())),
    );
    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Operating { .. }
    ));
}

#[test]
fn conflict_stop_requested_enters_confirm_stop_without_running_a_command() {
    let project = make_project("svc");
    let mut state = make_state();
    let detail = ProjectConflictDetail {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        conflicted_files: Vec::new(),
        read_error: None,
    };
    state.active_modal = ActiveModal::Resolve(project.id.clone());
    state.conflict_ops.phase = ConflictPhase::Browsing {
        project_id: project.id.clone(),
        detail: detail.clone(),
    };

    dispatch(
        &mut state,
        Message::ConflictOps(ConflictOpsMessage::StopRequested(project.id.clone())),
    );

    match &state.conflict_ops.phase {
        ConflictPhase::ConfirmStop {
            project_id,
            detail: carried,
        } => {
            assert_eq!(*project_id, project.id);
            assert_eq!(carried.project_id, detail.project_id);
            assert_eq!(
                carried.conflicted_files.len(),
                detail.conflicted_files.len()
            );
        }
        other => panic!("expected ConfirmStop, got {other:?}"),
    }
    // No operation lease was acquired — the lock is free for a real
    // operation to take, unlike `AbortMergeRequested`'s own baseline
    // behaviour from the same starting state (seen to fail: dispatching
    // `AbortMergeRequested` directly from `Browsing` — the pre-RFC-067
    // button's message — enters `Operating` at once, with no confirmation;
    // confirmed via a temporary scratch test before this one was written,
    // output recorded in the review request).
    assert!(!state.operation_interlock.is_busy());
}

fn confirm_stop_state(project: &Project, detail: ProjectConflictDetail) -> AppState {
    let mut state = make_state();
    state.active_modal = ActiveModal::Resolve(project.id.clone());
    state.conflict_ops.phase = ConflictPhase::ConfirmStop {
        project_id: project.id.clone(),
        detail,
    };
    state
}

#[test]
fn conflict_stop_cancelled_returns_to_browsing_with_the_same_detail() {
    let project = make_project("svc");
    let detail = ProjectConflictDetail {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        conflicted_files: Vec::new(),
        read_error: None,
    };
    let mut state = confirm_stop_state(&project, detail.clone());

    dispatch(
        &mut state,
        Message::ConflictOps(ConflictOpsMessage::StopCancelled),
    );

    assert!(matches!(state.active_modal, ActiveModal::Resolve(_)));
    match &state.conflict_ops.phase {
        ConflictPhase::Browsing {
            project_id,
            detail: carried,
        } => {
            assert_eq!(*project_id, project.id);
            assert_eq!(carried.project_id, detail.project_id);
        }
        other => panic!("expected Browsing, got {other:?}"),
    }
}

#[test]
fn conflict_confirm_stop_escape_cancels_like_keep_fixing_does() {
    let project = make_project("svc");
    let detail = ProjectConflictDetail {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        conflicted_files: Vec::new(),
        read_error: None,
    };
    let mut state = confirm_stop_state(&project, detail);

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));

    // The panel stays open — Escape from `ConfirmStop` must not close it,
    // only cancel the confirmation, the same as "Keep fixing".
    assert!(matches!(state.active_modal, ActiveModal::Resolve(_)));
    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Browsing { .. }
    ));
}

#[test]
fn conflict_stray_stop_messages_change_nothing() {
    let project = make_project("svc");

    // StopRequested while Loading: not Browsing, so nothing happens.
    let mut state = make_state();
    state.conflict_ops.phase = ConflictPhase::Loading(project.id.clone());
    dispatch(
        &mut state,
        Message::ConflictOps(ConflictOpsMessage::StopRequested(project.id.clone())),
    );
    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Loading(_)
    ));

    // StopCancelled while Browsing: not ConfirmStop, so nothing happens.
    let detail = ProjectConflictDetail {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        conflicted_files: Vec::new(),
        read_error: None,
    };
    let mut state = make_state();
    state.conflict_ops.phase = ConflictPhase::Browsing {
        project_id: project.id.clone(),
        detail: detail.clone(),
    };
    dispatch(
        &mut state,
        Message::ConflictOps(ConflictOpsMessage::StopCancelled),
    );
    match &state.conflict_ops.phase {
        ConflictPhase::Browsing { project_id, .. } => assert_eq!(*project_id, project.id),
        other => panic!("expected Browsing, got {other:?}"),
    }
}

#[test]
fn conflict_running_escape_keeps_panel_visible() {
    let mut state = make_state();
    let project = make_project("svc");
    state.active_modal = ActiveModal::Resolve(project.id.clone());
    state.conflict_ops.phase = ConflictPhase::Operating {
        project_id: project.id,
        action: "Working".to_owned(),
    };

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));

    assert!(matches!(state.active_modal, ActiveModal::Resolve(_)));
    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Operating { .. }
    ));
}

#[test]
fn conflict_operation_completion_success_refreshes_browsing_detail() {
    let mut state = make_state();
    let project = make_project("svc");
    let detail = ProjectConflictDetail {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        conflicted_files: Vec::new(),
        read_error: None,
    };
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::ConflictMutation)
        .expect("acquire conflict lease");

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::ConflictOperationCompleted {
            lease_id,
            result: Box::new(ProjectOperationResult {
                project_id: project.id.clone(),
                project_name: Some(project.name.clone()),
                outcome: ProjectOperationOutcome::Succeeded,
                success: true,
                skip_reason: None,
                commands_executed: vec!["git add src/lib.rs".to_owned()],
                stdout: String::new(),
                stderr: String::new(),
                exit_code: Some(0),
                error_message: None,
            }),
            detail,
        }),
    );

    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Browsing { .. }
    ));
    assert!(state.conflict_ops.cached.contains_key(&project.id));
}

#[test]
fn conflict_operation_completion_failure_keeps_panel_error_visible() {
    let mut state = make_state();
    let project = make_project("svc");
    let detail = ProjectConflictDetail {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        conflicted_files: vec![ConflictedFile {
            path: "src/lib.rs".to_owned(),
            marker: ConflictMarker::BothModified,
        }],
        read_error: None,
    };
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::ConflictMutation)
        .expect("acquire conflict lease");

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::ConflictOperationCompleted {
            lease_id,
            result: Box::new(ProjectOperationResult {
                project_id: project.id.clone(),
                project_name: Some(project.name.clone()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec!["git add src/lib.rs".to_owned()],
                stdout: String::new(),
                stderr: "failed".to_owned(),
                exit_code: Some(1),
                error_message: Some("failed".to_owned()),
            }),
            detail,
        }),
    );

    let ConflictPhase::Done {
        success,
        message,
        result,
        ..
    } = &state.conflict_ops.phase
    else {
        panic!("expected conflict error state");
    };
    assert!(!success);
    assert_eq!(message, "We could not finish that action.");
    let result = result.as_ref().expect("operation result details");
    assert_eq!(
        result.commands_executed,
        vec!["git add src/lib.rs".to_owned()]
    );
    assert_eq!(result.stderr, "failed");
    assert_eq!(result.error_message.as_deref(), Some("failed"));
    assert!(state.conflict_ops.cached.contains_key(&project.id));
}

#[test]
fn operation_interlock_rejects_overlap_and_stale_release() {
    let owners = [
        OperationOwner::SingleFetch,
        OperationOwner::BulkFetch,
        OperationOwner::SmartPullPreparation,
        OperationOwner::SmartPullExecution,
        OperationOwner::ContextSwitch,
        OperationOwner::FreezeValidation,
        OperationOwner::FreezeExecution,
        OperationOwner::ConflictMutation,
        OperationOwner::TagPush,
        OperationOwner::ActivitySmartPullPreparation,
    ];
    for owner in owners {
        let mut state = make_state();
        let retry = state
            .operation_interlock
            .try_acquire(OperationOwner::ActivityFetchRetry)
            .expect("retry lease");
        assert!(state.operation_interlock.try_acquire(owner).is_none());
        assert!(state.operation_interlock.release_if_matches(retry));

        let ordinary = state
            .operation_interlock
            .try_acquire(owner)
            .expect("ordinary lease");
        assert!(
            state
                .operation_interlock
                .try_acquire(OperationOwner::ActivityFetchRetry)
                .is_none()
        );
        assert!(state.operation_interlock.release_if_matches(ordinary));
    }

    let mut state = make_state();
    let first = state
        .operation_interlock
        .try_acquire(OperationOwner::ActivityFetchRetry)
        .expect("first lease");
    assert!(state.operation_interlock.release_if_matches(first));
    let second = state
        .operation_interlock
        .try_acquire(OperationOwner::SingleFetch)
        .expect("second lease");
    assert!(!state.operation_interlock.release_if_matches(first));
    assert!(state.operation_interlock.is_busy());
    assert!(state.operation_interlock.release_if_matches(second));
}

#[test]
fn ordinary_fetch_is_rejected_while_activity_retry_owns_interlock() {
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
    state
        .operation_interlock
        .try_acquire(OperationOwner::ActivityFetchRetry)
        .expect("activity retry lease");

    dispatch(
        &mut state,
        Message::Project(crate::message::ProjectMessage::FetchRequested(
            project.id.clone(),
        )),
    );

    assert!(!state.fetching_projects.contains(&project.id));
    assert_eq!(
        state.status_bar.as_deref(),
        Some("Wait for the current operation to finish.")
    );
}

#[test]
fn palette_mutating_actions_show_busy_reason_during_activity_retry() {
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
    state
        .operation_interlock
        .try_acquire(OperationOwner::ActivityFetchRetry)
        .expect("activity retry lease");

    crate::state::palette::update_results(&mut state);

    let fetch = state
        .palette
        .results
        .iter()
        .find(|entry| entry.payload == "action.fetch_all")
        .expect("fetch action");
    assert_eq!(fetch.disabled_reason_key, Some("plain.activity.busy"));
}

#[test]
fn legacy_failed_result_enables_typed_fetch_retry() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut state = make_state_with_paths(AppPaths::under(tmp.path().to_path_buf()));
    let project_id = ProjectId::new();
    let mut legacy = make_operation_result(project_id.clone(), ProjectOperationOutcome::Succeeded);
    legacy.success = false;
    let log = make_operation_log(OperationKind::Fetch, vec![legacy]);
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::SingleFetch)
        .expect("single fetch lease");

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::SingleFetchCompleted { lease_id, log }),
    );

    let LatestOpState::Completed {
        retry: RetryAvailability::Available(ActivityRetryAction::FetchFailed { project_ids, .. }),
        ..
    } = &state.activity.latest
    else {
        panic!("expected typed fetch retry");
    };
    assert_eq!(project_ids, &vec![project_id]);
}

#[test]
fn activity_details_opens_and_expands_source_history_entry() {
    let mut state = make_state();
    let operation_id = OperationId::new();

    dispatch(
        &mut state,
        Message::Activity(ActivityMessage::DetailsRequested { operation_id }),
    );

    assert_eq!(state.screen, Screen::History);
    assert!(state.history_expanded.contains(&operation_id));
}

#[test]
fn fetch_retry_records_ineligible_source_target_as_skipped() {
    let tmp = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(tmp.path().join(".git")).expect("git marker");
    let paths = AppPaths::under(tmp.path().join("state"));
    let mut state = make_state_with_paths(paths);
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());
    let removed_id = ProjectId::new();
    install_workspaces(
        &mut state,
        vec![Workspace {
            projects: vec![project.clone()],
            ..Workspace::new("Main")
        }],
        0,
    );
    let source = make_operation_log(
        OperationKind::Fetch,
        vec![
            make_operation_result(project.id.clone(), ProjectOperationOutcome::Failed),
            make_operation_result(removed_id.clone(), ProjectOperationOutcome::Failed),
        ],
    );
    let source_id = source.result.operation_id;
    state.activity.latest = LatestOpState::Completed {
        log: source,
        retry: RetryAvailability::Available(ActivityRetryAction::FetchFailed {
            source_operation_id: source_id,
            project_ids: vec![project.id.clone(), removed_id.clone()],
        }),
    };

    dispatch(
        &mut state,
        Message::Activity(ActivityMessage::RetryRequested {
            source_operation_id: source_id,
        }),
    );
    let run = state.activity.fetch_retry.clone().expect("fetch retry run");
    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::ActivityFetchRetryProjectCompleted {
            lease_id: run.lease_id,
            operation_id: run.operation_id,
            result: Box::new(make_operation_result(
                project.id,
                ProjectOperationOutcome::Succeeded,
            )),
        }),
    );

    assert_eq!(state.operation_logs.len(), 1);
    let result = &state.operation_logs[0].result;
    assert_eq!(result.successful_projects().len(), 1);
    assert_eq!(result.failed_projects().len(), 0);
    assert_eq!(result.skipped_projects().len(), 1);
    let skipped = result.skipped_projects()[0];
    assert_eq!(skipped.project_id, removed_id);
    assert_eq!(
        skipped
            .skip_reason
            .as_deref()
            .and_then(RetryExclusionReason::from_code),
        Some(RetryExclusionReason::NotInActiveWorkspace)
    );
}

#[test]
fn closing_smart_pull_retry_ignores_late_status_result_and_releases_lease() {
    let tmp = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(tmp.path().join(".git")).expect("git marker");
    let mut state = make_state();
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());
    let workspace = Workspace {
        projects: vec![project.clone()],
        ..Workspace::new("Main")
    };
    let workspace_id = workspace.id;
    install_workspaces(&mut state, vec![workspace], 0);
    let source = make_operation_log(
        OperationKind::SmartPull,
        vec![make_operation_result(
            project.id.clone(),
            ProjectOperationOutcome::Failed,
        )],
    );
    let source_id = source.result.operation_id;
    state.activity.latest = LatestOpState::Completed {
        log: source,
        retry: RetryAvailability::Available(ActivityRetryAction::ReviewSmartPull {
            source_operation_id: source_id,
            project_ids: vec![project.id.clone()],
        }),
    };

    dispatch(
        &mut state,
        Message::Activity(ActivityMessage::RetryRequested {
            source_operation_id: source_id,
        }),
    );
    let preparation = state
        .sync
        .retry_preparation
        .clone()
        .expect("retry preparation");
    assert!(state.operation_interlock.is_busy());

    dispatch(&mut state, Message::Sync(SyncMessage::ModalClosed));
    assert!(!state.operation_interlock.is_busy());
    assert_eq!(state.active_modal, ActiveModal::None);
    assert!(matches!(state.sync.phase, SyncPhase::Idle));

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::SmartPullRetryStatusReady {
            request_id: preparation.id,
            workspace_id,
            lease_id: preparation.lease_id,
            statuses: vec![make_project_status(project.id.clone(), Some("origin/main"))],
        }),
    );
    assert!(matches!(state.sync.phase, SyncPhase::Idle));
    assert!(state.sync.retry_preparation.is_none());

    dispatch(
        &mut state,
        Message::Activity(ActivityMessage::RetryRequested {
            source_operation_id: source_id,
        }),
    );
    let superseded = state
        .sync
        .retry_preparation
        .clone()
        .expect("superseded preparation");
    dispatch(
        &mut state,
        Message::Activity(ActivityMessage::RetryRequested {
            source_operation_id: source_id,
        }),
    );
    let current = state
        .sync
        .retry_preparation
        .clone()
        .expect("current preparation");
    assert_ne!(superseded.id, current.id);
    assert_ne!(superseded.lease_id, current.lease_id);

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::SmartPullRetryStatusReady {
            request_id: superseded.id,
            workspace_id,
            lease_id: superseded.lease_id,
            statuses: vec![make_project_status(project.id.clone(), Some("origin/main"))],
        }),
    );
    assert_eq!(
        state.sync.retry_preparation.as_ref().map(|prep| prep.id),
        Some(current.id)
    );
    assert!(matches!(state.sync.phase, SyncPhase::RetryPreparing));

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::SmartPullRetryStatusReady {
            request_id: current.id,
            workspace_id,
            lease_id: current.lease_id,
            statuses: vec![make_project_status(project.id, Some("origin/main"))],
        }),
    );
    assert!(matches!(state.sync.phase, SyncPhase::AwaitingConfirm(_)));
    assert!(!state.operation_interlock.is_busy());
}

#[test]
fn resolve_project_file_path_accepts_spaces_and_metacharacters_as_path() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let nested = tmp.path().join("a dir");
    std::fs::create_dir(&nested).expect("nested dir");
    let file = nested.join("name; still-file.txt");
    std::fs::write(&file, "content").expect("file");
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());

    let resolved = crate::app::resolve_project_file_path(&project, "a dir/name; still-file.txt")
        .expect("resolved");

    assert_eq!(resolved, std::fs::canonicalize(file).expect("canonical"));
}

#[test]
fn resolve_project_file_path_rejects_parent_traversal_and_outside_absolute() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let outside = tempfile::NamedTempFile::new().expect("outside file");
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());

    assert_eq!(
        crate::app::resolve_project_file_path(&project, "../outside").unwrap_err(),
        "plain.resolve.file_outside_project"
    );
    assert_eq!(
        crate::app::resolve_project_file_path(&project, outside.path().to_str().unwrap())
            .unwrap_err(),
        "plain.resolve.file_outside_project"
    );
}

#[test]
fn resolve_project_file_path_rejects_symlink_escape() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let outside_dir = tempfile::tempdir().expect("outside dir");
    let outside_file = outside_dir.path().join("outside.txt");
    std::fs::write(&outside_file, "outside").expect("outside file");
    let link = tmp.path().join("link.txt");
    // RFC-060 D3/Stage 2 R7: this test guards a security property (a
    // project file path must not escape the project through a symlink),
    // so it is ported to Windows rather than gated to Unix-only, the one
    // platform where path handling differs most.
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside_file, &link).expect("symlink");
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(&outside_file, &link).expect("symlink");
    let project = make_project_at("svc", tmp.path().to_string_lossy().into_owned());

    assert_eq!(
        crate::app::resolve_project_file_path(&project, "link.txt").unwrap_err(),
        "plain.resolve.file_outside_project"
    );
}

#[test]
fn zero_eligible_fetch_retry_becomes_unavailable_without_task_or_log() {
    let mut state = make_state();
    install_workspaces(&mut state, vec![Workspace::new("Main")], 0);
    let missing_id = ProjectId::new();
    let source = make_operation_log(
        OperationKind::Fetch,
        vec![make_operation_result(
            missing_id.clone(),
            ProjectOperationOutcome::Failed,
        )],
    );
    let source_id = source.result.operation_id;
    state.activity.latest = LatestOpState::Completed {
        log: source,
        retry: RetryAvailability::Available(ActivityRetryAction::FetchFailed {
            source_operation_id: source_id,
            project_ids: vec![missing_id],
        }),
    };

    dispatch(
        &mut state,
        Message::Activity(ActivityMessage::RetryRequested {
            source_operation_id: source_id,
        }),
    );

    assert!(!state.operation_interlock.is_busy());
    assert!(state.activity.fetch_retry.is_none());
    assert!(state.operation_logs.is_empty());
    assert!(matches!(
        state.activity.latest,
        LatestOpState::Completed {
            retry: RetryAvailability::Unavailable(RetryUnavailableReason::NoEligibleTargets),
            ..
        }
    ));
    assert_eq!(
        state.status_bar.as_deref(),
        Some(state.t("plain.activity.none_available"))
    );
}

#[test]
fn zero_eligible_smart_pull_retry_becomes_unavailable_without_task_or_log() {
    let mut state = make_state();
    install_workspaces(&mut state, vec![Workspace::new("Main")], 0);
    let missing_id = ProjectId::new();
    let source = make_operation_log(
        OperationKind::SmartPull,
        vec![make_operation_result(
            missing_id.clone(),
            ProjectOperationOutcome::Failed,
        )],
    );
    let source_id = source.result.operation_id;
    state.activity.latest = LatestOpState::Completed {
        log: source,
        retry: RetryAvailability::Available(ActivityRetryAction::ReviewSmartPull {
            source_operation_id: source_id,
            project_ids: vec![missing_id],
        }),
    };

    dispatch(
        &mut state,
        Message::Activity(ActivityMessage::RetryRequested {
            source_operation_id: source_id,
        }),
    );

    assert!(!state.operation_interlock.is_busy());
    assert!(state.sync.retry_preparation.is_none());
    assert!(state.operation_logs.is_empty());
    assert!(matches!(
        state.activity.latest,
        LatestOpState::Completed {
            retry: RetryAvailability::Unavailable(RetryUnavailableReason::NoEligibleTargets),
            ..
        }
    ));
    assert_eq!(state.active_modal, ActiveModal::None);
}

fn install_validating_freezer(state: &mut AppState) -> crate::state::OperationLeaseId {
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::FreezeValidation)
        .expect("acquire validation lease");
    state.active_modal = ActiveModal::Tag;
    state.freezer.phase = FreezerPhase::Validating { lease_id };
    lease_id
}

#[test]
fn freezer_validation_close_cancel_and_escape_release_the_lease() {
    let mut closed = make_state();
    install_validating_freezer(&mut closed);
    dispatch(
        &mut closed,
        Message::Freezer(FreezerMessage::BulkModalClosed),
    );
    assert!(!closed.operation_interlock.is_busy());
    assert_eq!(closed.active_modal, ActiveModal::None);
    assert!(matches!(closed.freezer.phase, FreezerPhase::Idle));

    let mut escaped = make_state();
    install_validating_freezer(&mut escaped);
    dispatch(&mut escaped, Message::Shortcut(ShortcutMessage::Close));
    assert!(!escaped.operation_interlock.is_busy());
    assert_eq!(escaped.active_modal, ActiveModal::None);
    assert!(matches!(escaped.freezer.phase, FreezerPhase::Idle));
}

#[test]
fn freezer_validation_parameter_changes_release_the_lease() {
    let mut renamed = make_state();
    install_validating_freezer(&mut renamed);
    dispatch(
        &mut renamed,
        Message::Freezer(FreezerMessage::NameChanged("v2.0.0".to_owned())),
    );
    assert!(!renamed.operation_interlock.is_busy());
    assert!(matches!(renamed.freezer.phase, FreezerPhase::Idle));
}

#[test]
fn cancelled_freezer_validation_ignores_late_completion() {
    let mut state = make_state();
    let project = make_project("svc");
    let lease_id = install_validating_freezer(&mut state);
    dispatch(
        &mut state,
        Message::Freezer(FreezerMessage::BulkModalClosed),
    );

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::FreezeValidationDone {
            lease_id,
            validation: ready_freeze_validation(&project, "v1.0.0"),
        }),
    );

    assert!(matches!(state.freezer.phase, FreezerPhase::Idle));
    assert!(!state.operation_interlock.is_busy());
}

fn install_switching_context(state: &mut AppState) {
    state
        .operation_interlock
        .try_acquire(OperationOwner::ContextSwitch)
        .expect("acquire context lease");
    state.active_modal = ActiveModal::Switch;
    state.context_ops.phase = ContextPhase::Switching {
        target_label: "feature/foo".to_owned(),
    };
}

#[test]
fn context_switch_close_cancel_and_escape_keep_progress_visible() {
    for message in [
        Message::Context(ContextMessage::BulkModalClosed),
        Message::Shortcut(ShortcutMessage::Close),
    ] {
        let mut state = make_state();
        install_switching_context(&mut state);
        dispatch(&mut state, message);
        assert!(state.operation_interlock.is_busy());
        assert_eq!(state.active_modal, ActiveModal::Switch);
        assert!(matches!(
            state.context_ops.phase,
            ContextPhase::Switching { .. }
        ));
    }
}

fn install_running_tag_push(state: &mut AppState) {
    state
        .operation_interlock
        .try_acquire(OperationOwner::TagPush)
        .expect("acquire tag-push lease");
    state.active_modal = ActiveModal::Tag;
    state.pending_tag_push = Some(crate::state::PendingTagPush {
        freeze_name: "v1.0.0".to_owned(),
        project_ids: vec![ProjectId::new()],
        is_pushing: true,
    });
}

#[test]
fn tag_push_close_decline_and_escape_keep_progress_visible() {
    for message in [
        Message::Freezer(FreezerMessage::BulkModalClosed),
        Message::TagPush(TagPushMessage::PushDeclined),
        Message::Shortcut(ShortcutMessage::Close),
    ] {
        let mut state = make_state();
        install_running_tag_push(&mut state);
        dispatch(&mut state, message);
        assert!(state.operation_interlock.is_busy());
        assert_eq!(state.active_modal, ActiveModal::Tag);
        assert!(
            state
                .pending_tag_push
                .as_ref()
                .is_some_and(|push| push.is_pushing)
        );
    }
}

fn install_correlated_smart_pull_preparation(
    state: &mut AppState,
) -> (SmartPullRetryPreparation, Project, Project) {
    let first = make_project("first");
    let second = make_project("second");
    let workspace = Workspace {
        projects: vec![first.clone(), second.clone()],
        ..Workspace::new("Main")
    };
    let workspace_id = workspace.id;
    install_workspaces(state, vec![workspace], 0);
    let source = make_operation_log(
        OperationKind::SmartPull,
        vec![
            make_operation_result(first.id.clone(), ProjectOperationOutcome::Failed),
            make_operation_result(second.id.clone(), ProjectOperationOutcome::Failed),
        ],
    );
    let source_operation_id = source.result.operation_id;
    state.activity.latest = LatestOpState::Completed {
        log: source,
        retry: RetryAvailability::Available(ActivityRetryAction::ReviewSmartPull {
            source_operation_id,
            project_ids: vec![first.id.clone(), second.id.clone()],
        }),
    };
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::ActivitySmartPullPreparation)
        .expect("acquire preparation lease");
    let preparation = SmartPullRetryPreparation {
        id: RetryPreparationId(1),
        workspace_id,
        source_operation_id,
        lease_id,
        eligible_ids: vec![first.id.clone(), second.id.clone()],
        exclusions: Vec::new(),
    };
    state.sync.retry_preparation = Some(preparation.clone());
    state.sync.phase = SyncPhase::RetryPreparing;
    state.active_modal = ActiveModal::Pull;
    (preparation, first, second)
}

fn complete_smart_pull_preparation(
    state: &mut AppState,
    preparation: &SmartPullRetryPreparation,
    statuses: Vec<knotra_vcs::ProjectStatus>,
) {
    dispatch(
        state,
        Message::Background(BackgroundMessage::SmartPullRetryStatusReady {
            request_id: preparation.id,
            workspace_id: preparation.workspace_id,
            lease_id: preparation.lease_id,
            statuses,
        }),
    );
}

#[test]
fn smart_pull_retry_rejects_duplicate_missing_and_unexpected_status_ids() {
    for case in ["duplicate", "missing", "unexpected"] {
        let mut state = make_state();
        let (preparation, first, second) = install_correlated_smart_pull_preparation(&mut state);
        let statuses = match case {
            "duplicate" => vec![
                make_project_status(first.id.clone(), Some("origin/main")),
                make_project_status(first.id.clone(), Some("origin/main")),
            ],
            "missing" => vec![make_project_status(first.id.clone(), Some("origin/main"))],
            "unexpected" => vec![
                make_project_status(first.id.clone(), Some("origin/main")),
                make_project_status(ProjectId::new(), Some("origin/main")),
            ],
            _ => unreachable!(),
        };
        complete_smart_pull_preparation(&mut state, &preparation, statuses);
        assert!(matches!(
            state.sync.phase,
            SyncPhase::RetryPreparationFailed
        ));
        assert!(state.sync.retry_preparation.is_none());
        assert!(!state.operation_interlock.is_busy());
        assert_ne!(first.id, second.id);
    }
}

#[test]
fn smart_pull_retry_accepts_a_reordered_complete_unique_status_set() {
    let mut state = make_state();
    let (preparation, first, second) = install_correlated_smart_pull_preparation(&mut state);
    complete_smart_pull_preparation(
        &mut state,
        &preparation,
        vec![
            make_project_status(second.id, Some("origin/main")),
            make_project_status(first.id, Some("origin/main")),
        ],
    );

    assert!(matches!(state.sync.phase, SyncPhase::AwaitingConfirm(_)));
    assert!(state.sync.retry_preparation.is_none());
    assert!(!state.operation_interlock.is_busy());
}

#[test]
fn smart_pull_retry_escape_releases_lease_and_ignores_late_completion() {
    let mut state = make_state();
    let (preparation, first, second) = install_correlated_smart_pull_preparation(&mut state);

    dispatch(&mut state, Message::Shortcut(ShortcutMessage::Close));
    assert_eq!(state.active_modal, ActiveModal::None);
    assert!(matches!(state.sync.phase, SyncPhase::Idle));
    assert!(!state.operation_interlock.is_busy());

    complete_smart_pull_preparation(
        &mut state,
        &preparation,
        vec![
            make_project_status(first.id, Some("origin/main")),
            make_project_status(second.id, Some("origin/main")),
        ],
    );
    assert!(matches!(state.sync.phase, SyncPhase::Idle));
    assert_eq!(state.active_modal, ActiveModal::None);
}

/// RFC-068 D4/D5: `main.rs`'s `APP_ID` (the Wayland app ID / X11 class set
/// on Linux) and `packaging/linux/<APP_ID>.desktop`'s own basename are one
/// constant used in two places — proven here by reading the real file from
/// disk, not by repeating the same literal twice.
#[test]
fn app_id_matches_the_desktop_file_name() {
    let desktop_file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packaging/linux")
        .join(format!("{}.desktop", crate::APP_ID));
    assert!(
        desktop_file.is_file(),
        "expected {} to exist, named after APP_ID",
        desktop_file.display()
    );
}

// -----------------------------------------------------------------------
// RFC-073 Amendment A5 §2: "Operation log size" takes effect at once.
// -----------------------------------------------------------------------

/// A minimal `OperationLog` at an explicit second — `make_operation_log`'s
/// own `Timestamp::now()` cannot give these tests the distinct, orderable
/// instants a newest-first merge needs to prove anything.
fn make_operation_log_at(seconds: i64) -> OperationLog {
    let ts = Timestamp::from_second(seconds).unwrap();
    OperationLog {
        result: OperationResult {
            operation_id: OperationId::new(),
            kind: OperationKind::Fetch,
            started_at: ts,
            finished_at: ts,
            per_project: Vec::new(),
            rollback_attempted: false,
            rollback_succeeded: None,
        },
        recovery_hints: Vec::new(),
    }
}

/// Lowering truncates `operation_logs` at once — no new operation needs to
/// complete first — and drops the truncated-away ids from
/// `history_expanded`, the one place in `knotra-app` that refers to an
/// entry by id outside the list itself.
#[test]
fn lowering_max_log_entries_truncates_at_once_and_drops_expanded_ids() {
    let mut state = make_state();
    let logs: Vec<OperationLog> = (0..5).map(|i| make_operation_log_at(1000 + i)).collect();
    let kept_id = logs[0].result.operation_id;
    let dropped_id = logs[4].result.operation_id;
    state.history_expanded.insert(kept_id);
    state.history_expanded.insert(dropped_id);
    state.operation_logs = logs;

    dispatch(
        &mut state,
        Message::Settings(SettingsMessage::MaxLogEntriesChanged(2)),
    );

    assert_eq!(state.operation_logs.len(), 2);
    assert!(
        state.history_expanded.contains(&kept_id),
        "an id still present in the list must stay expanded"
    );
    assert!(
        !state.history_expanded.contains(&dropped_id),
        "a truncated-away id must not linger in history_expanded"
    );
}

/// Raising re-reads from disk (`BackgroundMessage::HistoryLogsReloaded`,
/// driven directly — this is the merge logic's own test, not a test of
/// `tokio::task::spawn_blocking` plumbing the code itself already shows is
/// a plain, trusted wrapper around `load_recent_logs`) and merges the
/// result with whatever is already in memory, newest first, by
/// `operation_id`, truncated to the new limit. An operation that finishes
/// while the read is running — modelled here as an entry already in
/// `state.operation_logs` that the simulated disk read does not carry —
/// must not be lost, and must not be duplicated if the disk read also
/// names its id.
#[test]
fn raising_max_log_entries_merges_disk_and_in_memory_losing_nothing() {
    let mut state = make_state();
    state.config.max_log_entries = 5;

    let older_on_disk_only = make_operation_log_at(1000);
    let shared_both_copies_in_memory = make_operation_log_at(2000);
    let shared_both_copies_on_disk = {
        // The disk's own copy of the same operation — same id, so the
        // merge must keep exactly one, not both.
        let mut log = shared_both_copies_in_memory.clone();
        log.result.started_at = Timestamp::from_second(1999).unwrap();
        log
    };
    let finished_during_the_read = make_operation_log_at(3000);

    // In memory: only the entry that finished *during* the simulated read,
    // plus the one copy the two share — the state the previous, smaller
    // `max_log_entries` would have left it in.
    state.operation_logs = vec![
        finished_during_the_read.clone(),
        shared_both_copies_in_memory.clone(),
    ];

    let loaded = crate::persistence::LoadedLogs {
        logs: vec![shared_both_copies_on_disk, older_on_disk_only.clone()],
        unreadable: 0,
        directory_unreadable: false,
    };

    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::HistoryLogsReloaded(loaded)),
    );

    let ids: Vec<_> = state
        .operation_logs
        .iter()
        .map(|l| l.result.operation_id)
        .collect();
    assert_eq!(state.operation_logs.len(), 3, "{ids:?}");
    assert_eq!(
        ids,
        vec![
            finished_during_the_read.result.operation_id,
            shared_both_copies_in_memory.result.operation_id,
            older_on_disk_only.result.operation_id,
        ],
        "newest first; the in-memory copy of the shared id wins, no duplicate"
    );
    // The surviving copy of the shared id is the in-memory one (started_at
    // 2000), not the disk one (1999) the read raced against.
    assert_eq!(
        state.operation_logs[1].result.started_at,
        shared_both_copies_in_memory.result.started_at
    );
}

// -----------------------------------------------------------------------
// RFC-072 stage 1 §5 (D5, R4): once the write gate is closed, every save
// site writes nothing -- through the real message path, one test per
// call site the handoff names (`app/misc.rs:481`; `app/workspace.rs:31,
// 37, 774, 853, 907`; `app/background/mod.rs:62`). `AddProjectConfirmed`
// covers workspace.rs's own :31 and :37 together -- both calls happen in
// that one handler, so proving neither wrote anything is one test, not
// two.
//
// Review 340 F7: each test's own fixture is built twice, by the same
// function -- once with the gate left open, as a control proving the
// exact same dispatch really does write the file this site is supposed
// to write; and once with the gate closed, which is the fact this whole
// stage exists to guarantee. Without the control, a message that never
// reached its save at all (a typo in a message variant, a handler that
// silently stopped early) would pass these tests for the wrong reason.
// -----------------------------------------------------------------------

/// RFC-076 stage 1 §4's own safety check, duplicated here rather than
/// shared — this project's established precedent for a small guard every
/// fixture-writing test module carries independently.
fn assert_safe_root(root: &std::path::Path) {
    assert!(
        root.is_absolute(),
        "test root must be absolute: {}",
        root.display()
    );
    let workspace_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("knotra's workspace root must resolve");
    let root_resolved = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    assert!(
        !root_resolved.starts_with(&workspace_root),
        "test root {} must not be inside knotra's own workspace {}",
        root.display(),
        workspace_root.display()
    );
}

/// Every regular file under `root`, recursively, with its own bytes. Same
/// shape `data_removal.rs`'s own `snapshot_tree` uses, duplicated here per
/// this project's established per-module precedent rather than shared.
fn snapshot_tree(
    root: &std::path::Path,
) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    fn walk(
        dir: &std::path::Path,
        out: &mut std::collections::BTreeMap<std::path::PathBuf, Vec<u8>>,
    ) {
        let Ok(read) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in read.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if let Ok(bytes) = std::fs::read(&path) {
                out.insert(path, bytes);
            }
        }
    }
    walk(root, &mut out);
    out
}

fn assert_nothing_written_under(
    root: &std::path::Path,
    before: &std::collections::BTreeMap<std::path::PathBuf, Vec<u8>>,
) {
    let after = snapshot_tree(root);
    assert_eq!(
        &after,
        before,
        "nothing under {} may change once the write gate is closed",
        root.display()
    );
}

/// `app/misc.rs:481` — `persist_config`, from a Settings change.
#[test]
fn settings_locale_changed_writes_with_the_gate_open_and_nothing_once_closed() {
    fn fixture() -> (tempfile::TempDir, AppPaths, AppState) {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        let mut state = make_state_with_paths(paths.clone());
        install_workspaces(&mut state, vec![Workspace::new("Main")], 0);
        (tmp, paths, state)
    }
    let locale_changed =
        || Message::Settings(SettingsMessage::LocaleChanged(knotra_ui::i18n::Locale::Ja));

    // Control: the gate open, this dispatch does write config.toml.
    let (_tmp, paths, mut state) = fixture();
    dispatch(&mut state, locale_changed());
    assert!(
        paths.config_file.exists(),
        "sanity: with the gate open, this dispatch must write config.toml"
    );

    // The gate closed: nothing written.
    let (tmp, paths, mut state) = fixture();
    paths.close_write_gate();
    let before = snapshot_tree(tmp.path());
    dispatch(&mut state, locale_changed());
    assert_nothing_written_under(tmp.path(), &before);
    assert!(!paths.config_file.parent().unwrap().exists());
}

/// `app/workspace.rs:31` and `:37` — `persist_workspace`/`persist_config`,
/// both from the single add's own confirm.
#[test]
fn add_project_confirmed_writes_with_the_gate_open_and_nothing_once_closed() {
    fn fixture() -> (tempfile::TempDir, tempfile::TempDir, AppPaths, AppState) {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        let mut state = make_state_with_paths(paths.clone());
        install_workspaces(&mut state, vec![Workspace::new("Main")], 0);

        let project_tmp = tempfile::tempdir().expect("project tempdir");
        assert_safe_root(project_tmp.path());
        let project_dir = project_tmp.path().join("my-project");
        make_git_project_dir(&project_dir);

        dispatch(
            &mut state,
            Message::Workspace(WorkspaceMessage::AddProjectDialogOpened),
        );
        dispatch(
            &mut state,
            Message::Workspace(WorkspaceMessage::AddProjectPathChanged(
                project_dir.display().to_string(),
            )),
        );
        dispatch(
            &mut state,
            Message::Workspace(WorkspaceMessage::AddProjectNextStep),
        );
        dispatch(
            &mut state,
            Message::Workspace(WorkspaceMessage::AddProjectNameChanged(
                "My Project".to_owned(),
            )),
        );
        (tmp, project_tmp, paths, state)
    }

    // Control: the gate open, this dispatch does write config.toml (the
    // workspace it is added to).
    let (_tmp, _project_tmp, paths, mut state) = fixture();
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectConfirmed),
    );
    assert!(
        paths.config_file.exists(),
        "sanity: with the gate open, this dispatch must write config.toml"
    );

    // The gate closed: nothing written.
    let (tmp, _project_tmp, paths, mut state) = fixture();
    paths.close_write_gate();
    let before = snapshot_tree(tmp.path());
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::AddProjectConfirmed),
    );
    assert_nothing_written_under(tmp.path(), &before);
    assert!(!paths.config_file.parent().unwrap().exists());
}

/// `app/workspace.rs:774` — `CreateWorkspaceConfirmed`.
#[test]
fn create_workspace_confirmed_writes_with_the_gate_open_and_nothing_once_closed() {
    fn fixture() -> (tempfile::TempDir, AppPaths, AppState) {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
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
        (tmp, paths, state)
    }

    // Control: the gate open, this dispatch does write the new
    // workspace's own file.
    let (_tmp, paths, mut state) = fixture();
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::CreateWorkspaceConfirmed),
    );
    let (loaded, errors) = load_workspaces(&paths);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        loaded.len(),
        1,
        "sanity: with the gate open, this dispatch must write the new workspace"
    );

    // The gate closed: nothing written.
    let (tmp, paths, mut state) = fixture();
    paths.close_write_gate();
    let before = snapshot_tree(tmp.path());
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::CreateWorkspaceConfirmed),
    );
    assert_nothing_written_under(tmp.path(), &before);
    assert!(!paths.config_file.parent().unwrap().exists());
}

/// `app/workspace.rs:853` — `RenameWorkspaceConfirmed`.
#[test]
fn rename_workspace_confirmed_writes_with_the_gate_open_and_nothing_once_closed() {
    fn fixture() -> (tempfile::TempDir, AppPaths, AppState) {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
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
        (tmp, paths, state)
    }

    // Control: the gate open, this dispatch does rewrite the workspace
    // file with its new name.
    let (_tmp, paths, mut state) = fixture();
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::RenameWorkspaceConfirmed),
    );
    let (loaded, errors) = load_workspaces(&paths);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        loaded.first().map(|ws| ws.name.as_str()),
        Some("Renamed"),
        "sanity: with the gate open, this dispatch must rewrite the workspace file"
    );

    // The gate closed: nothing written.
    let (tmp, paths, mut state) = fixture();
    paths.close_write_gate();
    let before = snapshot_tree(tmp.path());
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::RenameWorkspaceConfirmed),
    );
    assert_nothing_written_under(tmp.path(), &before);
}

/// `app/workspace.rs:907` — `DeleteWorkspaceConfirmed`.
#[test]
fn delete_workspace_confirmed_writes_with_the_gate_open_and_nothing_once_closed() {
    fn fixture() -> (tempfile::TempDir, AppPaths, AppState) {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        let mut state = make_state_with_paths(paths.clone());
        let first = Workspace::new("Main");
        let second = Workspace::new("Lab");
        save_workspace(&first, &paths).expect("save first");
        save_workspace(&second, &paths).expect("save second");
        install_workspaces(&mut state, vec![first, second], 1);
        dispatch(
            &mut state,
            Message::Workspace(WorkspaceMessage::DeleteWorkspaceRequested),
        );
        (tmp, paths, state)
    }

    // Control: the gate open, this dispatch does delete the workspace
    // file.
    let (_tmp, paths, mut state) = fixture();
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::DeleteWorkspaceConfirmed),
    );
    let (loaded, errors) = load_workspaces(&paths);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        loaded.len(),
        1,
        "sanity: with the gate open, this dispatch must delete the chosen workspace's own file"
    );

    // The gate closed: nothing written (and nothing removed either).
    let (tmp, paths, mut state) = fixture();
    paths.close_write_gate();
    let before = snapshot_tree(tmp.path());
    dispatch(
        &mut state,
        Message::Workspace(WorkspaceMessage::DeleteWorkspaceConfirmed),
    );
    assert_nothing_written_under(tmp.path(), &before);
}

/// `app/background/mod.rs:62` — `persist_log`, from a single fetch's own
/// completion.
#[test]
fn single_fetch_completed_writes_with_the_gate_open_and_nothing_once_closed() {
    fn fixture() -> (
        tempfile::TempDir,
        AppPaths,
        AppState,
        crate::state::OperationLeaseId,
        OperationLog,
    ) {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        let mut state = make_state_with_paths(paths.clone());
        install_workspaces(&mut state, vec![Workspace::new("Main")], 0);
        let lease_id = state
            .operation_interlock
            .try_acquire(OperationOwner::SingleFetch)
            .expect("single fetch lease");
        let result = make_operation_result(ProjectId::new(), ProjectOperationOutcome::Succeeded);
        let log = make_operation_log(OperationKind::Fetch, vec![result]);
        (tmp, paths, state, lease_id, log)
    }

    // Control: the gate open, this dispatch does write a history file.
    let (_tmp, paths, mut state, lease_id, log) = fixture();
    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::SingleFetchCompleted { lease_id, log }),
    );
    assert!(
        paths.history_dir.exists()
            && std::fs::read_dir(&paths.history_dir)
                .map(|mut d| d.next().is_some())
                .unwrap_or(false),
        "sanity: with the gate open, this dispatch must write a history file"
    );

    // The gate closed: nothing written.
    let (tmp, paths, mut state, lease_id, log) = fixture();
    paths.close_write_gate();
    let before = snapshot_tree(tmp.path());
    dispatch(
        &mut state,
        Message::Background(BackgroundMessage::SingleFetchCompleted { lease_id, log }),
    );
    assert_nothing_written_under(tmp.path(), &before);
    assert!(!paths.history_dir.exists());
}

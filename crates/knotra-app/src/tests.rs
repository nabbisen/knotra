//! Integration-level tests for knotra-app.

mod button_height_guard;
mod button_label_guard;
mod button_style_guard;
mod catalog_sentence_guard;
mod danger_control_ids_guard;
mod dependencies_licences_guard;
mod dialog_footer_guard;
mod dialog_footer_order_guard;
mod docs_ui_names_guard;
mod escape_verification;
mod glossary_guard;
pub(crate) mod headless;
mod headless_backend_guard;
mod headless_probe;
mod icon_variant_guard;
mod keyboard_acceptance;
mod label_overflow_guard;
mod pick_list_height_guard;
mod process_command_guard;
mod reason_or_hidden_guard;
mod record_reference_guard;
mod recovery_hint_guard;
mod screen_catalogue;
mod selection_raw_read_guard;
pub(crate) mod source_files;
mod squeeze_guard;
mod suppressions_guard;
mod system_appearance;
mod tab_stop_guard;
mod tab_verification;
mod test_layout_guard;
mod text_input_height_guard;
mod text_outside_catalog_guard;
mod text_size_guard;
mod text_weight_guard;
mod time_format_guard;
mod typed_sign_and_indent_guard;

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

thread_local! {
    /// RFC-084 Amendment A1: the locale a state is built under, read by
    /// [`make_state`] (and, through it, every fixture that calls it,
    /// including the reused `squeeze_guard`/`dialog_footer_guard` ones).
    /// Defaults to English, unchanged for every caller that never sets
    /// it. [`with_test_locale`] is the only way to change it, and always
    /// restores the previous value afterward.
    static TEST_LOCALE: std::cell::Cell<knotra_ui::i18n::Locale> =
        const { std::cell::Cell::new(knotra_ui::i18n::Locale::En) };
}

fn current_test_locale() -> knotra_ui::i18n::Locale {
    TEST_LOCALE.with(std::cell::Cell::get)
}

/// Runs `f` with this thread's test locale set to `locale` for its
/// duration, so a state built inside `f` -- directly or through any
/// fixture that calls [`make_state`] -- takes that locale from the
/// moment it is constructed, not only from whatever is set on it
/// afterward. A fixture that writes a sentence by hand (`state.t(key)`
/// into a field, rather than keeping the key for the view to translate
/// later) takes that sentence from the catalog this sets, instead of
/// always from English. Restores the previous locale even if `f` panics.
pub(crate) fn with_test_locale<R>(locale: knotra_ui::i18n::Locale, f: impl FnOnce() -> R) -> R {
    struct Restore(knotra_ui::i18n::Locale);
    impl Drop for Restore {
        fn drop(&mut self) {
            TEST_LOCALE.with(|c| c.set(self.0));
        }
    }
    let _restore = Restore(TEST_LOCALE.with(|c| c.replace(locale)));
    f()
}

fn make_state() -> AppState {
    AppState::new(AppConfig {
        locale: current_test_locale(),
        ..AppConfig::default()
    })
}

fn make_state_with_paths(paths: AppPaths) -> AppState {
    AppState::new_with_paths(AppConfig::default(), paths)
}

fn blocked_workspace_paths(tmp: &tempfile::TempDir) -> AppPaths {
    let workspaces_dir = tmp.path().join("not-a-directory");
    std::fs::write(&workspaces_dir, "file").expect("create blocking file");
    AppPaths {
        config_file: tmp.path().join("config.toml"),
        workspaces_dir,
        history_dir: tmp.path().join("history"),
    }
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
        // This generic fixture is shared by tests that are not
        // about project naming at all — `None` (not an empty string)
        // honestly says "this synthetic result never recorded one", the
        // same shape a genuinely older log carries.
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

mod add_project_dialog;
mod add_project_search_and_palette;
mod bulk_selection_and_hidden_ticks;
mod dashboard_and_workspace_settings;
mod freezer_and_conflict_operations;
pub(crate) mod retry_lease_and_misc;
mod smart_pull_and_changelog;

//! The workspace domain: `handle_workspace` and `persist_workspace`, its only
//! caller's helper (RFC-040 Stage 4).
//!
//! Depends on `shared`, the intended layering (D7). RFC-066 D3 moved focus
//! entry/return into one post-update step (`focus_ops::settle_layer_focus`,
//! called from `app.rs`), so this module no longer calls `focus_ops` itself.
//! Depended on by `misc.rs` (`handle_dashboard`'s error-retry path) - a
//! one-directional edge; this module must not depend on `misc.rs`.

use iced::Task;
use knotra_vcs::model::{
    project::Project,
    workspace::{Workspace, WorkspaceId},
};

use super::shared;
use crate::{
    config::{AppPaths, save_config},
    message::{Message, WorkspaceMessage},
    persistence::{delete_workspace_file, save_workspace},
    state::{
        AddProjectDialog, AppState, ConfirmRemoveDialog, LoadPhase,
        workspace_mgr::{
            CreateWorkspaceDialog, DeleteWorkspaceDialog, RenameWorkspaceDialog,
            next_active_index_after_delete, validate_workspace_name,
        },
    },
};

fn persist_workspace(paths: &AppPaths, ws: &Workspace) {
    if let Err(e) = save_workspace(ws, paths) {
        tracing::warn!("failed to save workspace: {e}");
    }
}

fn persist_config(state: &AppState) {
    if let Err(e) = save_config(&state.config, &state.paths) {
        tracing::warn!("failed to save config: {e}");
    }
}

/// RFC-073 D4: shared by `RenameWorkspaceDialogOpened` (always the active
/// workspace, from the header switcher or the palette) and
/// `RenameWorkspaceDialogOpenedFor` (any workspace, from Settings'
/// "Workspaces" section) — the dialog itself is unchanged either way.
fn open_rename_dialog(state: &mut AppState, workspace_id: WorkspaceId) {
    state.workspace_mgr.switcher_open = false;
    let current_name = state
        .all_workspaces
        .iter()
        .find(|ws| ws.id == workspace_id)
        .map(|ws| ws.name.clone())
        .unwrap_or_default();
    state.workspace_mgr.rename_dialog = Some(RenameWorkspaceDialog {
        workspace_id,
        new_name: current_name,
        error: None,
    });
}

/// RFC-073 D4: the delete-confirmation counterpart of
/// [`open_rename_dialog`] — same dialog, any workspace.
fn open_delete_dialog(state: &mut AppState, workspace_id: WorkspaceId) {
    state.workspace_mgr.switcher_open = false;
    let Some(ws) = state.all_workspaces.iter().find(|ws| ws.id == workspace_id) else {
        return;
    };
    let workspace_name = ws.name.clone();
    let project_count = ws.projects.len();
    let error = if state.all_workspaces.len() <= 1 {
        Some(state.t("workspace.delete.disabled_last").to_owned())
    } else {
        None
    };
    state.workspace_mgr.confirm_delete = Some(DeleteWorkspaceDialog {
        workspace_id,
        workspace_name,
        project_count,
        error,
    });
}

/// Task 102: the folder "Browse…" should start in — `None` if nothing is
/// remembered, or if what is remembered no longer exists as a directory.
/// Pure, so the three cases (none, gone, present) are each unit-tested
/// without touching disk from the decision itself; the existence check
/// happens at the call site, off the UI thread.
fn initial_browse_dir(
    remembered: Option<&std::path::Path>,
    exists: bool,
) -> Option<&std::path::Path> {
    match remembered {
        Some(p) if exists => Some(p),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// RFC-076 stage 2 — D1/D2/D3: a chosen folder that is not a project
// ---------------------------------------------------------------------------

/// D4: true when `path` names the same folder
/// (`knotra_vcs::scan::same_folder`) as any project already in the
/// workspace.
fn is_duplicate_of_workspace(state: &AppState, path: &std::path::Path) -> bool {
    state.workspace.as_ref().is_some_and(|ws| {
        ws.projects
            .iter()
            .any(|p| knotra_vcs::scan::same_folder(std::path::Path::new(&p.path), path))
    })
}

/// D1: once a folder is chosen (both call sites — a typed path with
/// "Next", or the native picker's own result — set `state.add_project_
/// dialog`'s `path` themselves first, since they differ slightly in
/// what else they set alongside it), decide what happens to it: a
/// project goes to the name step (D4's own duplicate check included); a
/// folder that is not a project goes to the search (D2).
fn proceed_from_chosen_folder(state: &mut AppState, path: String) -> Task<Message> {
    let path_buf = std::path::PathBuf::from(&path);
    if knotra_vcs::scan::project_kind_at(&path_buf).is_some() {
        let already_in_workspace = is_duplicate_of_workspace(state, &path_buf);
        if let Some(d) = &mut state.add_project_dialog {
            d.already_in_workspace = already_in_workspace;
            d.step = crate::state::AddProjectStep::NameProject;
        }
        Task::none()
    } else {
        start_search(state, path_buf)
    }
}

/// Sets the cancellation flag of whatever search is running, if any — so
/// a dialog that closes (or steps back) while a search is in flight
/// stops it rather than letting it run to a result nothing will read.
fn stop_any_running_search(state: &AppState) {
    if let Some(d) = &state.add_project_dialog
        && let crate::state::AddProjectStep::Search(search) = &d.step
    {
        search
            .cancelled
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// D2/D3: starts the search for `root`, tagged with the dialog's next
/// generation (so a progress tick or a result from an earlier search,
/// arriving after this one started, is told apart and dropped).
fn start_search(state: &mut AppState, root: std::path::PathBuf) -> Task<Message> {
    let Some(dialog) = &mut state.add_project_dialog else {
        return Task::none();
    };
    dialog.next_search_generation = dialog.next_search_generation.wrapping_add(1).max(1);
    let generation = dialog.next_search_generation;
    let search_state = crate::state::add_project_search::SearchState::new(root.clone(), generation);
    let cancelled = search_state.cancelled.clone();
    dialog.step = crate::state::AddProjectStep::Search(search_state);

    run_search_task(root, generation, cancelled)
}

/// Runs `scan_for_projects` on a blocking thread (D2: "off the interface
/// thread"), reporting progress through one `Task::run` stream and the
/// final result through a separate `Task::perform` — batched together,
/// since both read from the same scan but need different message
/// shapes.
///
/// **Progress is throttled to once every 100ms** (§2's own report
/// requirement): fast enough that "Projects found: n" still feels live,
/// but bounded regardless of how fast the search itself finds things —
/// a search that finds thousands of projects a second cannot flood
/// iced's update loop with one message per project. The very first tick
/// is always sent immediately, so a small folder's search is never left
/// showing "Projects found: 0" the whole time it runs.
fn run_search_task(
    root: std::path::PathBuf,
    generation: u64,
    cancelled: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Task<Message> {
    let (sender, receiver) = iced::futures::channel::mpsc::unbounded::<usize>();

    let progress_task = Task::run(receiver, move |found_so_far| {
        Message::Workspace(WorkspaceMessage::AddProjectSearchProgress(
            generation,
            found_so_far,
        ))
    });

    let completion_task = Task::perform(
        async move {
            let run = move || {
                let mut last_sent: Option<std::time::Instant> = None;
                knotra_vcs::scan::scan_for_projects(
                    &root,
                    knotra_vcs::scan::ScanLimits::default(),
                    &cancelled,
                    |found_so_far| {
                        let now = std::time::Instant::now();
                        let due = last_sent.is_none_or(|t| {
                            now.duration_since(t) >= std::time::Duration::from_millis(100)
                        });
                        if due {
                            last_sent = Some(now);
                            let _ = sender.unbounded_send(found_so_far);
                        }
                    },
                )
            };
            // D2: "off the interface thread" — the real app always runs
            // under iced's own Tokio-backed executor, so this is always
            // `Ok`. A headless test harness (`keyboard_acceptance.rs`'s
            // own `Rig`/`drive`, which polls a returned `Task` without
            // one) has none, and `spawn_blocking` panics outright rather
            // than erroring when that is so — checked directly, found by
            // this exact test failing first. Falling back to running the
            // scan in place keeps every such test deterministic and
            // panic-free without needing a runtime of its own; the
            // fixture folders those tests use are tiny, so the one
            // difference this makes (not literally off-thread there) is
            // never observable.
            match tokio::runtime::Handle::try_current() {
                Ok(handle) => handle
                    .spawn_blocking(run)
                    .await
                    .expect("blocking search task must not panic"),
                Err(_) => run(),
            }
        },
        move |result| {
            Message::Workspace(WorkspaceMessage::AddProjectSearchCompleted(
                generation, result,
            ))
        },
    );

    Task::batch([progress_task, completion_task])
}

/// D3/D4/D5: turns the search's raw `ScanResult` into what the list
/// shows — each found project split from each already-added one
/// (`knotra_vcs::scan::same_folder` against `existing`), paths made
/// relative to `root`, and names for the newly found rows computed by
/// [`crate::state::add_project_search::disambiguated_names`] against
/// both each other and every name already in `existing`.
fn build_search_outcome(
    result: knotra_vcs::scan::ScanResult,
    root: &std::path::Path,
    existing: &[(std::path::PathBuf, String)],
) -> crate::state::add_project_search::SearchOutcome {
    use crate::state::add_project_search::{
        AlreadyAddedRow, FoundRow, SearchOutcome, SearchStopReason, disambiguated_names,
    };

    let mut new_found: Vec<(std::path::PathBuf, knotra_vcs::VcsKind)> = Vec::new();
    let mut already_added: Vec<AlreadyAddedRow> = Vec::new();

    for project in result.projects {
        let relative = project
            .path
            .strip_prefix(root)
            .unwrap_or(&project.path)
            .to_path_buf();
        if let Some((_, name)) = existing
            .iter()
            .find(|(p, _)| knotra_vcs::scan::same_folder(p, &project.path))
        {
            already_added.push(AlreadyAddedRow {
                relative_path: relative,
                kind: project.kind,
                name: name.clone(),
            });
        } else {
            new_found.push((relative, project.kind));
        }
    }

    let existing_names: Vec<String> = existing.iter().map(|(_, name)| name.clone()).collect();
    let relative_paths: Vec<std::path::PathBuf> =
        new_found.iter().map(|(p, _)| p.clone()).collect();
    let names = disambiguated_names(&relative_paths, &existing_names);

    let found: Vec<FoundRow> = new_found
        .into_iter()
        .zip(names)
        .map(|((relative_path, kind), name)| FoundRow {
            relative_path,
            kind,
            name,
            ticked: true,
        })
        .collect();

    let unreadable: Vec<std::path::PathBuf> = result
        .unreadable
        .into_iter()
        .map(|p| p.strip_prefix(root).unwrap_or(&p).to_path_buf())
        .collect();

    let stopped = result.stopped.map(|reason| match reason {
        knotra_vcs::scan::ScanStopReason::Cancelled => SearchStopReason::User,
        knotra_vcs::scan::ScanStopReason::FolderLimit
        | knotra_vcs::scan::ScanStopReason::ProjectLimit => SearchStopReason::Limit,
    });

    SearchOutcome {
        found,
        already_added,
        unreadable,
        stopped,
    }
}

pub(super) fn handle_workspace(state: &mut AppState, msg: WorkspaceMessage) -> Task<Message> {
    match msg {
        WorkspaceMessage::RefreshRequested => {
            if !state.is_refreshing {
                state.is_refreshing = true;
                state.load_phase = LoadPhase::Refreshing;
                state.status_bar = Some(state.t("status.refreshing").to_owned());
                shared::refresh_workspace_task(state)
            } else {
                Task::none()
            }
        }

        WorkspaceMessage::AddProjectDialogOpened => {
            state.add_project_dialog = Some(AddProjectDialog::default());
            Task::none()
        }
        WorkspaceMessage::AddProjectNameChanged(s) => {
            if let Some(d) = &mut state.add_project_dialog {
                d.name = s;
                d.error = None;
            }
            Task::none()
        }
        WorkspaceMessage::AddProjectPathChanged(s) => {
            if let Some(d) = &mut state.add_project_dialog {
                d.path = s;
                d.error = None;
            }
            Task::none()
        }
        WorkspaceMessage::AddProjectNextStep => {
            let err_msg = state.t("plain.add_project.error_no_folder").to_owned();
            let path = match &mut state.add_project_dialog {
                Some(d) if !d.path.trim().is_empty() => {
                    d.error = None;
                    d.path.trim().to_owned()
                }
                Some(d) => {
                    d.error = Some(err_msg);
                    return Task::none();
                }
                None => return Task::none(),
            };
            proceed_from_chosen_folder(state, path)
        }
        WorkspaceMessage::AddProjectConfirmed => {
            let dialog = match state.add_project_dialog.take() {
                Some(d) => d,
                None => return Task::none(),
            };
            let name = dialog.name.trim().to_owned();
            let path = dialog.path.trim().to_owned();
            if name.is_empty() || path.is_empty() {
                state.add_project_dialog = Some(AddProjectDialog {
                    name: dialog.name,
                    path: dialog.path,
                    error: Some(state.t("dialog.add_project.error_empty").to_owned()),
                    ..Default::default()
                });
                return Task::none();
            }
            // RFC-076 D4: checked again here — the one place that adds a
            // single project — so no path can add a duplicate even if
            // the workspace changed while this dialog was open (another
            // window, or this same session's own search-and-add).
            if is_duplicate_of_workspace(state, std::path::Path::new(&path)) {
                state.add_project_dialog = Some(AddProjectDialog {
                    name: dialog.name,
                    path: dialog.path,
                    step: crate::state::AddProjectStep::NameProject,
                    already_in_workspace: true,
                    ..Default::default()
                });
                return Task::none();
            }
            // RFC-076 stage 3 §1: the single add sets no add-undo (D6 is
            // the list's own), and clears whatever was pending, as it
            // always has.
            state.recent_change = None;
            // Task 102: the parent of the folder just added, remembered only
            // on success — `path` is consumed by `Project::new` below, so
            // its parent is captured here, before that move.
            let parent = std::path::Path::new(&path)
                .parent()
                .map(|p| p.to_path_buf());
            let project = Project::new(name, path);
            let paths = state.paths.clone();
            if let Some(ws) = &mut state.workspace {
                ws.add_project(project);
                persist_workspace(&paths, ws);
                state.config.last_project_parent = parent;
                persist_config(state);
            }
            state.is_refreshing = true;
            state.load_phase = LoadPhase::Refreshing;
            Task::batch([
                shared::refresh_workspace_task(state),
                shared::scan_topology_task(state),
            ])
        }
        WorkspaceMessage::AddProjectCancelled => {
            stop_any_running_search(state);
            state.add_project_dialog = None;
            Task::none()
        }
        WorkspaceMessage::AddProjectBack => {
            if let Some(d) = &mut state.add_project_dialog {
                d.step = crate::state::AddProjectStep::ChooseFolder;
                d.error = None;
                d.already_in_workspace = false;
            }
            Task::none()
        }
        WorkspaceMessage::AddProjectSearchBack => {
            stop_any_running_search(state);
            if let Some(d) = &mut state.add_project_dialog {
                d.step = crate::state::AddProjectStep::ChooseFolder;
                d.error = None;
            }
            Task::none()
        }
        WorkspaceMessage::AddProjectSearchStopRequested => {
            if let Some(d) = &state.add_project_dialog
                && let crate::state::AddProjectStep::Search(search) = &d.step
            {
                search
                    .cancelled
                    .store(true, std::sync::atomic::Ordering::Relaxed);
            }
            Task::none()
        }
        WorkspaceMessage::AddProjectSearchProgress(generation, found_so_far) => {
            if let Some(d) = &mut state.add_project_dialog
                && let crate::state::AddProjectStep::Search(search) = &mut d.step
                && search.generation == generation
                && matches!(
                    search.phase,
                    crate::state::add_project_search::SearchPhase::Running { .. }
                )
            {
                search.phase =
                    crate::state::add_project_search::SearchPhase::Running { found_so_far };
            }
            Task::none()
        }
        WorkspaceMessage::AddProjectSearchCompleted(generation, result) => {
            let still_current = matches!(
                &state.add_project_dialog,
                Some(d) if matches!(
                    &d.step,
                    crate::state::AddProjectStep::Search(s) if s.generation == generation
                )
            );
            if !still_current {
                // A stale result: the dialog closed, or a newer search
                // has already started. Dropped.
                return Task::none();
            }
            let root = match &state.add_project_dialog {
                Some(d) => match &d.step {
                    crate::state::AddProjectStep::Search(s) => s.root.clone(),
                    _ => return Task::none(),
                },
                None => return Task::none(),
            };
            let existing: Vec<(std::path::PathBuf, String)> = state
                .workspace
                .as_ref()
                .map(|ws| {
                    ws.projects
                        .iter()
                        .map(|p| (std::path::PathBuf::from(&p.path), p.name.clone()))
                        .collect()
                })
                .unwrap_or_default();
            let outcome = build_search_outcome(result, &root, &existing);
            if let Some(d) = &mut state.add_project_dialog
                && let crate::state::AddProjectStep::Search(search) = &mut d.step
                && search.generation == generation
            {
                search.phase = crate::state::add_project_search::SearchPhase::Done(outcome);
            }
            Task::none()
        }
        WorkspaceMessage::AddProjectSearchTickToggled(relative_path) => {
            if let Some(d) = &mut state.add_project_dialog
                && let crate::state::AddProjectStep::Search(search) = &mut d.step
                && let crate::state::add_project_search::SearchPhase::Done(outcome) =
                    &mut search.phase
                && let Some(row) = outcome
                    .found
                    .iter_mut()
                    .find(|r| r.relative_path == relative_path)
            {
                row.ticked = !row.ticked;
            }
            Task::none()
        }
        WorkspaceMessage::AddProjectSearchAllToggled => {
            if let Some(d) = &mut state.add_project_dialog
                && let crate::state::AddProjectStep::Search(search) = &mut d.step
                && let crate::state::add_project_search::SearchPhase::Done(outcome) =
                    &mut search.phase
            {
                let make_ticked = !outcome.all_ticked();
                for row in &mut outcome.found {
                    row.ticked = make_ticked;
                }
            }
            Task::none()
        }
        WorkspaceMessage::AddProjectSearchConfirmed => {
            let Some(d) = &state.add_project_dialog else {
                return Task::none();
            };
            let crate::state::AddProjectStep::Search(search) = &d.step else {
                return Task::none();
            };
            let crate::state::add_project_search::SearchPhase::Done(outcome) = &search.phase else {
                return Task::none();
            };
            let root = search.root.clone();
            // RFC-076 D4: checked again here too, for the same reason
            // `AddProjectConfirmed` checks again above.
            let to_add: Vec<(String, String)> = outcome
                .found
                .iter()
                .filter(|r| r.ticked)
                .filter(|r| !is_duplicate_of_workspace(state, &root.join(&r.relative_path)))
                .map(|r| {
                    (
                        r.name.clone(),
                        root.join(&r.relative_path).to_string_lossy().into_owned(),
                    )
                })
                .collect();

            state.add_project_dialog = None;
            if to_add.is_empty() {
                return Task::none();
            }

            let count = to_add.len();
            let paths = state.paths.clone();
            let mut added_ids = Vec::with_capacity(count);
            if let Some(ws) = &mut state.workspace {
                for (name, path) in to_add {
                    let project = Project::new(name, path);
                    added_ids.push(project.id.clone());
                    ws.add_project(project);
                }
                persist_workspace(&paths, ws);
            }
            // RFC-076 stage 3 D6: the list's own add sets the one undo
            // slot — a single, later Undo removes exactly this batch.
            state.recent_change = Some(crate::state::UndoableChange::Added {
                ids: added_ids,
                count,
            });
            // RFC-076 §5: remembered as the chosen folder itself, since
            // the user will most likely look there again — unlike the
            // single add, which remembers a project's own *parent*, the
            // chosen folder here was never itself a project.
            state.config.last_project_parent = Some(root);
            persist_config(state);
            state.is_refreshing = true;
            state.load_phase = LoadPhase::Refreshing;
            Task::batch([
                shared::refresh_workspace_task(state),
                shared::scan_topology_task(state),
            ])
        }
        WorkspaceMessage::BrowsePathRequested => {
            let remembered = state.config.last_project_parent.clone();
            let title = state.t("plain.add_project.picker_title").to_owned();
            Task::future(async move {
                // Task 102: the existence check runs here, off the UI
                // thread — the decision itself (`initial_browse_dir`) stays
                // pure and is what's unit-tested.
                let exists = remembered
                    .as_deref()
                    .is_some_and(|p| std::fs::metadata(p).is_ok_and(|m| m.is_dir()));
                let start_dir = initial_browse_dir(remembered.as_deref(), exists);

                let mut dialog = rfd::AsyncFileDialog::new().set_title(title);
                if let Some(dir) = start_dir {
                    dialog = dialog.set_directory(dir);
                }
                let folder = dialog.pick_folder().await;
                let path = folder.map(|f| f.path().to_string_lossy().into_owned());
                Message::Workspace(crate::message::WorkspaceMessage::BrowsePathSelected(path))
            })
        }
        WorkspaceMessage::BrowsePathSelected(path_opt) => {
            let Some(path) = path_opt else {
                return Task::none();
            };
            let Some(d) = &mut state.add_project_dialog else {
                return Task::none();
            };
            // Auto-fill name from folder name if not already set.
            if d.name.is_empty()
                && let Some(name) = std::path::Path::new(&path)
                    .file_name()
                    .and_then(|n| n.to_str())
            {
                d.name = name.to_owned();
            }
            d.path = path.clone();
            d.error = None;
            // RFC-076 D1: a project advances to step 2, as before; a
            // folder that is not a project goes to the search instead of
            // auto-advancing there unconditionally.
            proceed_from_chosen_folder(state, path)
        }
        WorkspaceMessage::RemoveProjectRequested(id) => {
            let name = state
                .workspace
                .as_ref()
                .and_then(|ws| ws.projects.iter().find(|p| p.id == id))
                .map(|p| p.name.clone())
                .unwrap_or_default();
            state.confirm_remove_dialog = Some(ConfirmRemoveDialog {
                project_id: id,
                project_name: name,
            });
            Task::none()
        }
        WorkspaceMessage::RemoveProjectConfirmed(id) => {
            state.confirm_remove_dialog = None;
            // Capture snapshots before removing so undo can restore exactly.
            let removed_project = state
                .workspace
                .as_ref()
                .and_then(|ws| ws.projects.iter().find(|p| p.id == id).cloned());
            let removed_status = state
                .workspace_status
                .as_ref()
                .and_then(|ws| ws.projects.iter().find(|s| s.project_id == id).cloned());

            let paths = state.paths.clone();
            if let Some(ws) = &mut state.workspace {
                ws.remove_project(&id);
                persist_workspace(&paths, ws);
            }
            if let Some(ws_status) = &mut state.workspace_status {
                ws_status.projects.retain(|s| s.project_id != id);
            }
            state.fetching_projects.remove(&id);
            state.prune_selection_to_existing_projects();
            if state.selection.is_empty() {
                state.selection_mode = false;
            }

            // Store undo opportunity. Cleared by next user action or explicit dismiss.
            if let Some(project) = removed_project {
                state.recent_change = Some(crate::state::UndoableChange::Removed(Box::new(
                    crate::state::UndoableRemoval {
                        project,
                        status_snapshot: removed_status,
                    },
                )));
            }
            shared::scan_topology_task(state)
        }
        WorkspaceMessage::RemoveProjectCancelled => {
            state.confirm_remove_dialog = None;
            Task::none()
        }
        WorkspaceMessage::UndoRecentChange => {
            match state.recent_change.take() {
                Some(crate::state::UndoableChange::Removed(removal)) => {
                    let crate::state::UndoableRemoval {
                        project,
                        status_snapshot,
                    } = *removal;
                    let paths = state.paths.clone();
                    if let Some(ws) = &mut state.workspace {
                        ws.projects.push(project);
                        persist_workspace(&paths, ws);
                    }
                    if let Some(ws_status) = &mut state.workspace_status
                        && let Some(snap) = status_snapshot
                    {
                        ws_status.projects.push(snap);
                    }
                    shared::scan_topology_task(state)
                }
                // RFC-076 stage 3 §1: undoing an addition removes exactly
                // the projects still in the workspace — `retain` already
                // leaves alone any id that is not (or no longer) there,
                // so nothing extra is needed to honour that.
                Some(crate::state::UndoableChange::Added { ids, .. }) => {
                    let still_added: std::collections::HashSet<_> = ids.iter().collect();
                    let paths = state.paths.clone();
                    if let Some(ws) = &mut state.workspace {
                        ws.projects.retain(|p| !still_added.contains(&p.id));
                        persist_workspace(&paths, ws);
                    }
                    if let Some(ws_status) = &mut state.workspace_status {
                        ws_status
                            .projects
                            .retain(|s| !still_added.contains(&s.project_id));
                    }
                    for id in &ids {
                        state.fetching_projects.remove(id);
                    }
                    state.prune_selection_to_existing_projects();
                    if state.selection.is_empty() {
                        state.selection_mode = false;
                    }
                    let active_ids: Vec<knotra_vcs::ProjectId> = state
                        .workspace
                        .as_ref()
                        .map(|ws| ws.projects.iter().map(|p| p.id.clone()).collect())
                        .unwrap_or_default();
                    state.fs_poller.prune(&active_ids);
                    shared::scan_topology_task(state)
                }
                None => Task::none(),
            }
        }
        WorkspaceMessage::DismissUndoSnackbar => {
            state.recent_change = None;
            Task::none()
        }

        // --- Multi-workspace management ---
        WorkspaceMessage::CreateWorkspaceDialogOpened => {
            state.workspace_mgr.switcher_open = false;
            state.workspace_mgr.create_dialog = Some(CreateWorkspaceDialog::default());
            Task::none()
        }
        WorkspaceMessage::CreateWorkspaceNameChanged(s) => {
            if let Some(d) = &mut state.workspace_mgr.create_dialog {
                d.name = s;
                d.error = None;
            }
            Task::none()
        }
        WorkspaceMessage::CreateWorkspaceConfirmed => {
            let raw_name = state
                .workspace_mgr
                .create_dialog
                .as_ref()
                .map(|d| d.name.clone())
                .unwrap_or_default();

            let name = match validate_workspace_name(&raw_name, &state.all_workspaces, None) {
                Ok(name) => name,
                Err(err) => {
                    let msg = state.t(err.i18n_key()).to_owned();
                    if let Some(d) = &mut state.workspace_mgr.create_dialog {
                        d.error = Some(msg);
                    }
                    return Task::none();
                }
            };

            let ws = knotra_vcs::Workspace::new(name);
            if let Err(e) = save_workspace(&ws, &state.paths) {
                let msg = format!("{} {e}", state.t("workspace.error.save_failed"));
                if let Some(d) = &mut state.workspace_mgr.create_dialog {
                    d.error = Some(msg);
                }
                return Task::none();
            }

            state.all_workspaces.push(ws);
            state.active_workspace_idx = state.all_workspaces.len().saturating_sub(1);
            state.workspace = state.all_workspaces.last().cloned();
            state.clear_selection_mode();
            // RFC-076 stage 3 §2 (Review 333 §3): a workspace change ends
            // any pending Undo — it is never offered a chance to act on a
            // different workspace than the one it was about.
            state.recent_change = None;
            state.workspace_status = None;
            state.load_phase = LoadPhase::Refreshing;
            state.is_refreshing = true;
            state.workspace_mgr.create_dialog = None;
            Task::batch([
                shared::refresh_workspace_task(state),
                shared::scan_topology_task(state),
            ])
        }
        WorkspaceMessage::CreateWorkspaceCancelled => {
            state.workspace_mgr.create_dialog = None;
            Task::none()
        }

        WorkspaceMessage::RenameWorkspaceDialogOpened => {
            state.workspace_mgr.switcher_open = false;
            if let Some(id) = state.workspace.as_ref().map(|ws| ws.id) {
                open_rename_dialog(state, id);
            }
            Task::none()
        }
        // RFC-073 D4: Settings' "Workspaces" section opens the same
        // dialog for any listed workspace, not only the active one.
        WorkspaceMessage::RenameWorkspaceDialogOpenedFor(id) => {
            open_rename_dialog(state, id);
            Task::none()
        }
        WorkspaceMessage::RenameWorkspaceNameChanged(s) => {
            if let Some(d) = &mut state.workspace_mgr.rename_dialog {
                d.new_name = s;
                d.error = None;
            }
            Task::none()
        }
        WorkspaceMessage::RenameWorkspaceConfirmed => {
            let Some(dialog) = state.workspace_mgr.rename_dialog.clone() else {
                return Task::none();
            };

            let name = match validate_workspace_name(
                &dialog.new_name,
                &state.all_workspaces,
                Some(&dialog.workspace_id),
            ) {
                Ok(name) => name,
                Err(err) => {
                    let msg = state.t(err.i18n_key()).to_owned();
                    if let Some(d) = &mut state.workspace_mgr.rename_dialog {
                        d.error = Some(msg);
                    }
                    return Task::none();
                }
            };

            let Some(idx) = state
                .all_workspaces
                .iter()
                .position(|ws| ws.id == dialog.workspace_id)
            else {
                return Task::none();
            };
            let mut renamed = state.all_workspaces[idx].clone();
            renamed.name = name;
            if let Err(e) = save_workspace(&renamed, &state.paths) {
                let msg = format!("{} {e}", state.t("workspace.error.save_failed"));
                if let Some(d) = &mut state.workspace_mgr.rename_dialog {
                    d.error = Some(msg);
                }
                return Task::none();
            }

            if state.workspace.as_ref().map(|ws| &ws.id) == Some(&renamed.id) {
                state.workspace = Some(renamed.clone());
            }
            state.all_workspaces[idx] = renamed;
            state.workspace_mgr.rename_dialog = None;
            Task::none()
        }
        WorkspaceMessage::RenameWorkspaceCancelled => {
            state.workspace_mgr.rename_dialog = None;
            Task::none()
        }

        WorkspaceMessage::DeleteWorkspaceRequested => {
            if let Some(id) = state.workspace.as_ref().map(|ws| ws.id) {
                open_delete_dialog(state, id);
            }
            Task::none()
        }
        // RFC-073 D4: Settings' "Workspaces" section opens the same
        // confirmation for any listed workspace, not only the active one.
        WorkspaceMessage::DeleteWorkspaceRequestedFor(id) => {
            open_delete_dialog(state, id);
            Task::none()
        }
        WorkspaceMessage::DeleteWorkspaceConfirmed => {
            if state.all_workspaces.len() <= 1 {
                let msg = state.t("workspace.delete.disabled_last").to_owned();
                if let Some(d) = &mut state.workspace_mgr.confirm_delete {
                    d.error = Some(msg);
                }
                return Task::none();
            }

            let delete_id = state
                .workspace_mgr
                .confirm_delete
                .as_ref()
                .map(|d| d.workspace_id);
            let deleted_idx = delete_id
                .as_ref()
                .and_then(|id| state.all_workspaces.iter().position(|ws| &ws.id == id))
                .unwrap_or(state.active_workspace_idx);
            let Some(deleted_ws) = state.all_workspaces.get(deleted_idx).cloned() else {
                return Task::none();
            };

            if let Err(e) = delete_workspace_file(&deleted_ws, &state.paths) {
                let msg = format!("{} {e}", state.t("workspace.error.delete_failed"));
                if let Some(d) = &mut state.workspace_mgr.confirm_delete {
                    d.error = Some(msg);
                }
                return Task::none();
            }

            state.all_workspaces.remove(deleted_idx);
            state.active_workspace_idx =
                next_active_index_after_delete(deleted_idx, state.all_workspaces.len() + 1);
            state.workspace = state
                .all_workspaces
                .get(state.active_workspace_idx)
                .cloned();
            state.clear_selection_mode();
            state.workspace_status = None;
            let active_ids: Vec<knotra_vcs::ProjectId> = state
                .workspace
                .as_ref()
                .map(|ws| ws.projects.iter().map(|p| p.id.clone()).collect())
                .unwrap_or_default();
            state.fs_poller.prune(&active_ids);
            // RFC-076 stage 3 §2 (Review 333 §3): see `CreateWorkspaceConfirmed`'s
            // own comment — a workspace change ends any pending Undo.
            state.recent_change = None;
            state.load_phase = LoadPhase::Refreshing;
            state.is_refreshing = true;
            state.workspace_mgr.confirm_delete = None;
            Task::batch([
                shared::refresh_workspace_task(state),
                shared::scan_topology_task(state),
            ])
        }
        WorkspaceMessage::DeleteWorkspaceCancelled => {
            state.workspace_mgr.confirm_delete = None;
            Task::none()
        }

        WorkspaceMessage::SwitcherToggled => {
            state.workspace_mgr.switcher_open = !state.workspace_mgr.switcher_open;
            Task::none()
        }
        WorkspaceMessage::WorkspaceSwitched(id) => {
            state.workspace_mgr.switcher_open = false;
            if let Some(idx) = state.all_workspaces.iter().position(|ws| ws.id == id) {
                shared::clear_sync_retry_context(state);
                state.active_workspace_idx = idx;
                state.workspace = state.all_workspaces.get(idx).cloned();
                state.clear_selection_mode();
                // RFC-076 stage 3 §2 (Review 333 §3): see `CreateWorkspaceConfirmed`'s
                // own comment — a workspace change ends any pending Undo.
                state.recent_change = None;
                // Prune stale FsPoller snapshots from the previous workspace.
                let active_ids: Vec<knotra_vcs::ProjectId> = state
                    .workspace
                    .as_ref()
                    .map(|ws| ws.projects.iter().map(|p| p.id.clone()).collect())
                    .unwrap_or_default();
                state.fs_poller.prune(&active_ids);
                state.workspace_status = None;
                state.load_phase = LoadPhase::Refreshing;
                state.is_refreshing = true;
                return Task::batch([
                    shared::refresh_workspace_task(state),
                    shared::scan_topology_task(state),
                ]);
            }
            Task::none()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::initial_browse_dir;
    use std::path::Path;

    #[test]
    fn none_remembered_starts_nowhere() {
        assert_eq!(initial_browse_dir(None, false), None);
    }

    #[test]
    fn remembered_but_gone_starts_nowhere() {
        let p = Path::new("/tmp/knotra-demo-102/repos");
        assert_eq!(initial_browse_dir(Some(p), false), None);
    }

    #[test]
    fn remembered_and_present_starts_there() {
        let p = Path::new("/tmp/knotra-demo-102/repos");
        assert_eq!(initial_browse_dir(Some(p), true), Some(p));
    }
}

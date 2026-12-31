use super::*;
use knotra_vcs::model::operation::ProjectOperationOutcome;
use knotra_vcs::{ConflictedFile, Project, ProjectConflictDetail, Workspace};

use crate::state::OperationOwner;

fn state_with_project() -> (AppState, Project) {
    let project = Project::new("svc", "/tmp");
    let mut state = AppState::new(crate::config::AppConfig::default());
    let mut workspace = Workspace::new("Demo");
    workspace.projects.push(project.clone());
    state.all_workspaces = vec![workspace];
    state.active_workspace_idx = 0;
    state.workspace = state.all_workspaces.first().cloned();
    (state, project)
}

fn operation_result(project: &Project, success: bool) -> ProjectOperationResult {
    ProjectOperationResult {
        project_id: project.id.clone(),
        project_name: Some(project.name.clone()),
        outcome: if success {
            ProjectOperationOutcome::Succeeded
        } else {
            ProjectOperationOutcome::Failed
        },
        success,
        skip_reason: None,
        commands_executed: Vec::new(),
        stdout: String::new(),
        stderr: String::new(),
        exit_code: Some(if success { 0 } else { 1 }),
        error_message: None,
    }
}

fn detail_for(project: &Project) -> ProjectConflictDetail {
    ProjectConflictDetail {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        conflicted_files: Vec::<ConflictedFile>::new(),
        read_error: None,
    }
}

/// RFC-077 D1/D4: a successful Mark done (no stopped
/// operation) shows no banner — the phase moves straight to
/// `Browsing` — but still fires a real follow-up task (not
/// `Task::none()`) that re-reads this one project's status, so the
/// row updates itself with no Refresh.
#[test]
fn successful_mark_done_shows_no_banner_but_still_refreshes() {
    let (mut state, project) = state_with_project();
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::ConflictMutation)
        .expect("acquire conflict lease");

    let task = conflict_operation_completed(
        &mut state,
        lease_id,
        operation_result(&project, true),
        detail_for(&project),
        Vec::new(),
        None,
    );

    assert!(
        task.units() > 0,
        "a successful Mark done must dispatch a status-refresh task"
    );
    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Browsing { .. }
    ));
}

/// RFC-077 D4: a successful Stop shows the Stopped banner, naming the
/// operation it stopped — and, like Mark done, still refreshes the
/// row's own status.
#[test]
fn successful_stop_shows_the_stopped_outcome_and_still_refreshes() {
    let (mut state, project) = state_with_project();
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::ConflictMutation)
        .expect("acquire conflict lease");

    let task = conflict_operation_completed(
        &mut state,
        lease_id,
        operation_result(&project, true),
        detail_for(&project),
        Vec::new(),
        Some(GitOperation::Rebase),
    );

    assert!(
        task.units() > 0,
        "a successful Stop must also dispatch a status-refresh task"
    );
    match state.conflict_ops.phase {
        ConflictPhase::Done {
            outcome: crate::state::conflict_ops::ConflictOutcome::Stopped(op),
            ..
        } => assert_eq!(op, GitOperation::Rebase),
        other => panic!("expected Done{{Stopped(Rebase)}}, got {other:?}"),
    }
}

/// A failed operation leaves the row's stale status alone — the sheet
/// already shows the failure, and nothing changed on disk to re-read.
#[test]
fn failed_completion_fires_no_status_refresh() {
    let (mut state, project) = state_with_project();
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::ConflictMutation)
        .expect("acquire conflict lease");

    let task = conflict_operation_completed(
        &mut state,
        lease_id,
        operation_result(&project, false),
        detail_for(&project),
        Vec::new(),
        None,
    );

    assert_eq!(task.units(), 0);
    match state.conflict_ops.phase {
        ConflictPhase::Done {
            outcome: crate::state::conflict_ops::ConflictOutcome::Failed { .. },
            ..
        } => {}
        other => panic!("expected Done{{Failed{{..}}}}, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// RFC-089 Amendment A3 D10: "an answer may arrive late".
// ---------------------------------------------------------------------------

#[test]
fn a_current_read_while_loading_moves_to_browsing() {
    let (mut state, project) = state_with_project();
    state.conflict_ops.phase = ConflictPhase::Loading(project.id.clone());
    let read_id = state.conflict_ops.start_read(project.id.clone());

    let _ = conflict_files_loaded(&mut state, detail_for(&project), Vec::new(), read_id);

    assert!(matches!(
        state.conflict_ops.phase,
        ConflictPhase::Browsing { .. }
    ));
    assert!(state.conflict_ops.cached.contains_key(&project.id));
}

/// A read dispatched before a newer one for the same project must never
/// win if it answers after — the stale `read_id` is rejected, and the
/// phase/cache the newer read already left behind is untouched.
#[test]
fn a_stale_read_id_is_rejected_even_for_the_project_on_screen() {
    let (mut state, project) = state_with_project();
    state.conflict_ops.phase = ConflictPhase::Loading(project.id.clone());
    let old_read_id = state.conflict_ops.start_read(project.id.clone());
    // A second read starts for the same project — the first is now old.
    let new_read_id = state.conflict_ops.start_read(project.id.clone());
    assert_ne!(old_read_id, new_read_id);

    let _ = conflict_files_loaded(&mut state, detail_for(&project), Vec::new(), old_read_id);

    assert!(
        matches!(&state.conflict_ops.phase, ConflictPhase::Loading(id) if *id == project.id),
        "the stale answer must not move the phase at all, got: {:?}",
        state.conflict_ops.phase
    );
    assert!(
        !state.conflict_ops.cached.contains_key(&project.id),
        "the stale answer must not even be cached"
    );
}

/// The project on screen changed (Resolve navigated elsewhere, or closed)
/// since this read was dispatched — rejected even though its own
/// `read_id` is still the latest one ever issued for that project.
#[test]
fn a_current_read_id_is_rejected_when_the_project_is_no_longer_on_screen() {
    let (mut state, project) = state_with_project();
    let read_id = state.conflict_ops.start_read(project.id.clone());
    // Resolve moved on — nothing to do with this project is showing now.
    state.conflict_ops.phase = ConflictPhase::Idle;

    let _ = conflict_files_loaded(&mut state, detail_for(&project), Vec::new(), read_id);

    assert!(matches!(state.conflict_ops.phase, ConflictPhase::Idle));
    assert!(!state.conflict_ops.cached.contains_key(&project.id));
}

/// An action that is not itself a read (here: a mutation starting)
/// invalidates every read dispatched for the project before it — even
/// one whose `read_id` would otherwise still look current.
#[test]
fn invalidate_reads_makes_an_in_flight_read_id_stale() {
    let (mut state, project) = state_with_project();
    state.conflict_ops.phase = ConflictPhase::Loading(project.id.clone());
    let read_id = state.conflict_ops.start_read(project.id.clone());

    state.conflict_ops.invalidate_reads(&project.id);
    let _ = conflict_files_loaded(&mut state, detail_for(&project), Vec::new(), read_id);

    assert!(
        matches!(&state.conflict_ops.phase, ConflictPhase::Loading(id) if *id == project.id),
        "an invalidated read's answer must not move the phase, got: {:?}",
        state.conflict_ops.phase
    );
}

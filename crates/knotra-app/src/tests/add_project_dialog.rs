use super::*;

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

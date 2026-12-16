use super::*;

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

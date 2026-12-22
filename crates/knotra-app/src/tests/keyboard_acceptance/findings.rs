use super::{Rig, SIZE, drive, focused_id, key};
use crate::config::AppConfig;
use crate::message::{DashboardMessage, Message, SelectionMessage, ShortcutMessage};
use crate::state::AppState;
use crate::view::ids;
use iced::keyboard::key::Named;
use knotra_vcs::{Project, Workspace};

fn one_project_state() -> AppState {
    let mut state = AppState::new(AppConfig::default());
    let project = Project::new("Alpha", "/tmp");
    state.workspace = Some(Workspace {
        projects: vec![project],
        ..Workspace::new("Main")
    });
    state.load_phase = crate::state::LoadPhase::Ready;
    state
}

/// **Found while capturing stage 2's own GUI evidence (C1), and
/// fixed**: opening the Arrange panel from the keyboard used to lose
/// real focus entirely, rather than leaving it on "Arrange" — the
/// very next Tab wrapped all the way back to the page's first control
/// instead of continuing into Group/Sort, defeating the behaviour
/// RFC-075 exists to provide.
///
/// **The explicit fix (`1144026`) is gone** (Amendment A2 §2): this
/// test is unchanged, and passes with no explicit `operation::focus`
/// behind it at all — `knotra_ui::widget::focus_by_id_page`'s own one,
/// whole-page wrap keeps real focus on "Arrange" (it is still really
/// focused, nothing moved it away) through the same rebuild that
/// reveals the panel, the same way it keeps any other control focused
/// across any other reorder.
#[test]
fn opening_the_arrange_panel_keeps_focus_on_arrange() {
    let mut state = one_project_state();
    let mut rig = Rig::new(SIZE);

    // Shell (5, RFC-075 Amendment A2: neither nav tab disables) + chips (5) +
    // Arrange = 11 presses (Standard/Wide order: chips, Arrange,
    // search, Select — see `toolbar.rs`'s `view_standard_toolbar`).
    for _ in 0..11 {
        drive(
            &mut rig,
            &mut state,
            Message::Shortcut(ShortcutMessage::FocusNext),
        );
    }
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::arrange()),
        "sanity: Arrange must be real-focused before this finding's own check means anything"
    );

    key(&mut rig, &state, Named::Enter);
    assert!(
        matches!(
            rig.messages(),
            [Message::Dashboard(DashboardMessage::ArrangeToggled)]
        ),
        "Enter on Arrange must still press it once, same as any other control"
    );
    drive(
        &mut rig,
        &mut state,
        Message::Dashboard(DashboardMessage::ArrangeToggled),
    );
    assert!(state.dashboard_arrange_open, "the panel must now be open");

    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::arrange()),
        "Arrange must still be focused once its own panel is revealed, not lost to the \
         tree gaining a new sibling"
    );
}

/// RFC-033 Amendment A2 D4 overturns the finding this test once
/// guarded: Select is hidden, not merely disabled, while selection
/// mode is on (its own "stays, disabled, with pressing it a no-op" bug
/// is what D4 fixes), so focus can no longer stay on it — it is not in
/// the tree any more. Pressing it now moves focus to the next thing to
/// do, the first shown project's checkbox, which `handle_selection`'s
/// own `ModeEntered` arm sets explicitly.
#[test]
fn entering_selection_mode_moves_focus_to_the_first_checkbox() {
    let mut state = one_project_state();
    let project_id = state.workspace.as_ref().unwrap().projects[0].id.clone();
    let mut rig = Rig::new(SIZE);

    // Shell (5, RFC-075 Amendment A2: neither nav tab disables) + chips (5) +
    // Arrange + search = 12 presses; the 13th reaches Select.
    for _ in 0..13 {
        drive(
            &mut rig,
            &mut state,
            Message::Shortcut(ShortcutMessage::FocusNext),
        );
    }
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::select_mode())
    );

    key(&mut rig, &state, Named::Enter);
    assert!(matches!(
        rig.messages(),
        [Message::Selection(SelectionMessage::ModeEntered)]
    ));
    drive(
        &mut rig,
        &mut state,
        Message::Selection(SelectionMessage::ModeEntered),
    );
    assert!(state.selection_mode, "selection mode must now be on");
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::checkbox(&project_id)),
        "Select disappears once selection mode is on, so focus must move to the first \
         shown project's checkbox, not be left to land wherever the tree gaining new \
         siblings happens to put it"
    );
}

/// RFC-033 Amendment A2 D4, continued: "Leaving selection mode, by any
/// way, puts focus on Select." Exit selection first (the bar's own
/// control), then — selection mode entered again — `Esc`
/// (`ShortcutMessage::Close`, `close_topmost_layer`'s own `None` branch),
/// both landing on the same place.
#[test]
fn leaving_selection_mode_either_way_puts_focus_on_select() {
    let mut state = one_project_state();
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Selection(SelectionMessage::ModeEntered),
    );
    assert!(state.selection_mode, "selection mode must now be on");

    drive(
        &mut rig,
        &mut state,
        Message::Selection(SelectionMessage::ModeExited),
    );
    assert!(!state.selection_mode, "Exit selection must turn it off");
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::select_mode()),
        "Exit selection must put focus back on Select"
    );

    drive(
        &mut rig,
        &mut state,
        Message::Selection(SelectionMessage::ModeEntered),
    );
    assert!(state.selection_mode, "selection mode must be on again");

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::Close),
    );
    assert!(
        !state.selection_mode,
        "Esc, with nothing else open, must turn selection mode off too"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::select_mode()),
        "Esc must put focus back on Select as well"
    );
}

/// RFC-080 D3: the release window's own Copy, beside a shown recovery
/// command, is a real Tab stop — Tab, pressed repeatedly from the
/// window's own entry, reaches it within a bounded number of presses
/// (not "somewhere, eventually, unbounded" — a stray Tab stop that
/// only a very long press sequence ever reaches would still fail a
/// user tabbing through by hand).
#[test]
fn save_release_point_result_row_copy_is_reachable_by_tab() {
    use crate::state::ActiveModal;
    use crate::state::freezer::FreezerPhase;
    use knotra_vcs::model::operation::{
        FreezeOutcome, FreezeProjectResult, RecoveryHint, RecoverySituation,
    };
    use knotra_vcs::{FreezeResult, ProjectId};

    let mut state = AppState::new(AppConfig::default());
    state.active_modal = ActiveModal::Tag;
    state.show_op_details = true;
    let project_id = ProjectId::new();
    state.freezer.phase = FreezerPhase::Done(FreezeResult {
        freeze_name: "v1.0.0".to_owned(),
        project_results: vec![FreezeProjectResult {
            project_id: project_id.clone(),
            project_name: "svc".to_owned(),
            success: true,
            commands_executed: vec![],
            stdout: String::new(),
            stderr: String::new(),
            rollback_attempted: true,
            rollback_succeeded: Some(false),
            recovery_hint: Some(RecoveryHint {
                project_id: project_id.clone(),
                situation: "rollback failed".to_owned(),
                situation_kind: Some(RecoverySituation::ReleasePointNotRemoved),
                suggested_commands: vec!["git tag -d v1.0.0".to_owned()],
                see_also: None,
            }),
            error_message: None,
        }],
        outcome: FreezeOutcome::RollbackFailed,
    });

    let mut rig = Rig::new(SIZE);
    let want = ids::freezer::copy_command(&project_id, 0);
    let mut found = false;
    for _ in 0..30 {
        drive(
            &mut rig,
            &mut state,
            Message::Shortcut(ShortcutMessage::FocusNext),
        );
        if focused_id(&mut rig, &state) == Some(want.clone()) {
            found = true;
            break;
        }
    }
    assert!(
        found,
        "Tab never reached the release window's result-row Copy ({want:?}) within 30 \
         presses"
    );
}

/// RFC-033 Amendment A2's own Amendment A1 §1: `settle_selection_mode_focus`
/// must never focus Select when it is not drawn — six states where
/// selection mode ends, matched to the amendment's own case list. Each
/// asserts "some control is focused", and where Select is drawn, that it is
/// Select.
mod amendment_a1_focus_only_where_select_is {
    use super::*;
    use crate::message::{BackgroundMessage, FilterMessage, WorkspaceMessage};
    use crate::state::workspace_mgr::CreateWorkspaceDialog;
    use knotra_vcs::{WorkspaceId, WorkspaceStatus};

    fn one_project_state_with_paths(paths: crate::config::AppPaths) -> AppState {
        let mut state = AppState::new_with_paths(AppConfig::default(), paths);
        let project = Project::new("Alpha", "/tmp");
        state.all_workspaces = vec![Workspace {
            projects: vec![project],
            ..Workspace::new("Main")
        }];
        state.active_workspace_idx = 0;
        state.workspace = state.all_workspaces.first().cloned();
        state.load_phase = crate::state::LoadPhase::Ready;
        state
    }

    /// Both `CreateWorkspaceConfirmed` and `WorkspaceSwitched` start a real
    /// async refresh (`shared::refresh_workspace_task`/`scan_topology_task`)
    /// that this synchronous harness never runs on its own — driven here
    /// through the one real message that ends it in production
    /// (`BackgroundMessage::WorkspaceStatusRefreshed`,
    /// `app/background/status.rs`'s own `workspace_status_refreshed`, the
    /// only place `load_phase` is ever set back to `Ready`), the same
    /// precedent `focus_follows_its_id.rs` already uses — not a direct
    /// field write, which would skip whatever redraw a real completion
    /// triggers.
    fn drive_empty_refresh_completed(rig: &mut Rig, state: &mut AppState) {
        drive(
            rig,
            state,
            Message::Background(BackgroundMessage::WorkspaceStatusRefreshed(
                WorkspaceStatus {
                    projects: Vec::new(),
                    last_refresh: None,
                },
            )),
        );
    }

    /// Holds the rule: once a brand-new, empty workspace is showing with
    /// selection mode just ended, some control must still be focused, even
    /// though Select is not drawn. This passed against `35665f0` too, before
    /// this amendment's fix — `knotra_ui::widget::keyed::FollowsId::follow`
    /// finds nothing really focused after `settle_selection_mode_focus`'s
    /// old unconditional focus on `ids::toolbar::select_mode()` lands on a
    /// control not in the tree, and moves focus to a surviving neighbour of
    /// whatever it remembers, so no loss of focus was ever visible here.
    #[test]
    fn creating_an_empty_workspace_while_selecting_leaves_some_control_focused() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let paths = crate::config::AppPaths::under(tmp.path().to_path_buf());
        let mut state = one_project_state_with_paths(paths);
        let mut rig = Rig::new(SIZE);

        drive(
            &mut rig,
            &mut state,
            Message::Selection(SelectionMessage::ModeEntered),
        );
        assert!(state.selection_mode, "sanity: selection mode must be on");

        state.workspace_mgr.create_dialog = Some(CreateWorkspaceDialog {
            name: "Lab".to_owned(),
            error: None,
        });
        drive(
            &mut rig,
            &mut state,
            Message::Workspace(WorkspaceMessage::CreateWorkspaceConfirmed),
        );
        drive_empty_refresh_completed(&mut rig, &mut state);

        assert!(
            !state.selection_mode,
            "sanity: creating a workspace clears selection mode"
        );
        assert_eq!(
            state.workspace.as_ref().map(|ws| ws.projects.len()),
            Some(0),
            "sanity: the new workspace is empty, so Select is not drawn"
        );
        assert!(
            focused_id(&mut rig, &state).is_some(),
            "some control must be focused once the new, empty workspace is showing, even \
             though Select is gone"
        );
    }

    /// The same case as above, by switching workspace instead of creating
    /// one: holds the same rule, and passed against `35665f0` for the same
    /// reason — `FollowsId::follow`'s own neighbour fallback.
    #[test]
    fn switching_to_an_empty_workspace_while_selecting_leaves_some_control_focused() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let paths = crate::config::AppPaths::under(tmp.path().to_path_buf());
        let mut state = one_project_state_with_paths(paths);
        let empty_id: WorkspaceId = {
            let empty_ws = Workspace::new("Empty");
            let id = empty_ws.id;
            state.all_workspaces.push(empty_ws);
            id
        };
        let mut rig = Rig::new(SIZE);

        drive(
            &mut rig,
            &mut state,
            Message::Selection(SelectionMessage::ModeEntered),
        );
        assert!(state.selection_mode, "sanity: selection mode must be on");

        drive(
            &mut rig,
            &mut state,
            Message::Workspace(WorkspaceMessage::WorkspaceSwitched(empty_id)),
        );
        drive_empty_refresh_completed(&mut rig, &mut state);

        assert!(
            !state.selection_mode,
            "sanity: switching workspace clears selection mode"
        );
        assert_eq!(
            state.workspace.as_ref().map(|ws| ws.projects.len()),
            Some(0),
            "sanity: the workspace switched to is empty, so Select is not drawn"
        );
        assert!(
            focused_id(&mut rig, &state).is_some(),
            "some control must be focused once the empty workspace is showing, even though \
             Select is gone"
        );
    }

    /// Removing the one selected project leaves the workspace empty, so
    /// `RemoveProjectConfirmed`'s own `if state.selection.is_empty() {
    /// state.selection_mode = false; }` ends selection mode with no
    /// project, and so no Select, left to focus.
    #[test]
    fn removing_the_last_project_while_selecting_leaves_some_control_focused() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let paths = crate::config::AppPaths::under(tmp.path().to_path_buf());
        let mut state = one_project_state_with_paths(paths);
        let project_id = state.workspace.as_ref().unwrap().projects[0].id.clone();
        let mut rig = Rig::new(SIZE);

        drive(
            &mut rig,
            &mut state,
            Message::Selection(SelectionMessage::ModeEntered),
        );
        assert_eq!(
            focused_id(&mut rig, &state),
            Some(ids::row::checkbox(&project_id)),
            "sanity: pressing Select establishes real focus on the one row's checkbox, so \
             this test starts from a genuinely held focus, not from nothing"
        );
        drive(
            &mut rig,
            &mut state,
            Message::Selection(SelectionMessage::Toggled(project_id.clone())),
        );
        assert_eq!(state.selection.selected_ids.len(), 1);

        drive(
            &mut rig,
            &mut state,
            Message::Workspace(WorkspaceMessage::RemoveProjectConfirmed(project_id)),
        );

        assert!(
            !state.selection_mode,
            "sanity: removing the only selected project empties the selection and ends \
             selection mode"
        );
        assert_eq!(
            state.workspace.as_ref().map(|ws| ws.projects.len()),
            Some(0),
            "sanity: the workspace is now empty, so Select is not drawn"
        );
        assert!(
            focused_id(&mut rig, &state).is_some(),
            "some control must be focused once the project is gone, even though Select is \
             gone too"
        );
    }

    /// With the filter matching nothing, `select_button_visible` is false
    /// before *and* after "Exit selection" — Select is never in the tree
    /// here, before or after this amendment's fix, so the old code's
    /// unconditional focus on it always relied on `FollowsId::follow`'s own
    /// neighbour fallback, the same as every other case in this module.
    #[test]
    fn exit_selection_with_no_match_leaves_some_control_focused() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let paths = crate::config::AppPaths::under(tmp.path().to_path_buf());
        let mut state = one_project_state_with_paths(paths);
        let project_id = state.workspace.as_ref().unwrap().projects[0].id.clone();
        let mut rig = Rig::new(SIZE);

        drive(
            &mut rig,
            &mut state,
            Message::Selection(SelectionMessage::ModeEntered),
        );
        assert_eq!(
            focused_id(&mut rig, &state),
            Some(ids::row::checkbox(&project_id)),
            "sanity: pressing Select establishes real focus on the one row's checkbox"
        );

        drive(
            &mut rig,
            &mut state,
            Message::Filter(FilterMessage::SearchChanged("no such project".to_owned())),
        );
        assert!(
            state.dashboard_display().sections.is_empty(),
            "sanity: the filter must hide Alpha's own row"
        );

        drive(
            &mut rig,
            &mut state,
            Message::Selection(SelectionMessage::ModeExited),
        );
        assert!(
            !state.selection_mode,
            "sanity: Exit selection must turn it off"
        );
        assert!(
            focused_id(&mut rig, &state).is_some(),
            "some control must be focused once selection ends with the filter matching \
             nothing, even though Select is not drawn"
        );
    }

    /// The same state as above, left by `Esc` instead of "Exit selection"
    /// — `close_topmost_layer`'s own `None` branch.
    #[test]
    fn esc_with_no_match_leaves_some_control_focused() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let paths = crate::config::AppPaths::under(tmp.path().to_path_buf());
        let mut state = one_project_state_with_paths(paths);
        let project_id = state.workspace.as_ref().unwrap().projects[0].id.clone();
        let mut rig = Rig::new(SIZE);

        drive(
            &mut rig,
            &mut state,
            Message::Selection(SelectionMessage::ModeEntered),
        );
        assert_eq!(
            focused_id(&mut rig, &state),
            Some(ids::row::checkbox(&project_id)),
            "sanity: pressing Select establishes real focus on the one row's checkbox"
        );

        drive(
            &mut rig,
            &mut state,
            Message::Filter(FilterMessage::SearchChanged("no such project".to_owned())),
        );
        assert!(
            state.dashboard_display().sections.is_empty(),
            "sanity: the filter must hide Alpha's own row"
        );

        drive(
            &mut rig,
            &mut state,
            Message::Shortcut(ShortcutMessage::Close),
        );
        assert!(
            !state.selection_mode,
            "sanity: Esc, with nothing else open, must turn selection mode off too"
        );
        assert!(
            focused_id(&mut rig, &state).is_some(),
            "some control must be focused once Esc ends selection mode with the filter \
             matching nothing"
        );
    }

    /// Today's working case, kept exactly as it was: with the filter
    /// matching the one project, "Exit selection" still lands on Select —
    /// `select_button_visible` is true both before and after, so the new
    /// three-way check is not stricter than the old unconditional one
    /// here.
    #[test]
    fn exit_selection_with_a_match_still_focuses_select() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let paths = crate::config::AppPaths::under(tmp.path().to_path_buf());
        let mut state = one_project_state_with_paths(paths);
        let project_id = state.workspace.as_ref().unwrap().projects[0].id.clone();
        let mut rig = Rig::new(SIZE);

        drive(
            &mut rig,
            &mut state,
            Message::Selection(SelectionMessage::Toggled(project_id)),
        );
        assert!(
            state.selection_mode,
            "sanity: ticking enters selection mode"
        );
        assert!(
            !state.dashboard_display().sections.is_empty(),
            "sanity: the one project is still shown, unfiltered"
        );

        drive(
            &mut rig,
            &mut state,
            Message::Selection(SelectionMessage::ModeExited),
        );
        assert!(
            !state.selection_mode,
            "sanity: Exit selection must turn it off"
        );
        assert_eq!(
            focused_id(&mut rig, &state),
            Some(ids::toolbar::select_mode()),
            "with the filter matching a project, Select is drawn again and focus must land \
             on it, exactly as before this amendment"
        );
    }
}

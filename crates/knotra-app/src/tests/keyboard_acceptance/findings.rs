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

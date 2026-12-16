use super::{Rig, SIZE, drive, focused_id};
use crate::config::AppConfig;
use crate::message::{DetailPanelMessage, Message, ShortcutMessage};
use crate::state::{AppState, LoadPhase, UndoableChange, UndoableRemoval};
use crate::view::ids;
use knotra_vcs::{Project, Workspace};

fn tab_to(rig: &mut Rig, state: &mut AppState, target: &iced::widget::Id) -> bool {
    for _ in 0..30 {
        drive(rig, state, Message::Shortcut(ShortcutMessage::FocusNext));
        if focused_id(rig, state) == Some(target.clone()) {
            return true;
        }
    }
    false
}

#[test]
fn undo_snackbar_is_reachable_by_tab() {
    let mut state = AppState::new(AppConfig::default());
    state.workspace = Some(Workspace {
        projects: vec![Project::new("Alpha", "/tmp")],
        ..Workspace::new("Main")
    });
    state.load_phase = LoadPhase::Ready;
    state.recent_change = Some(UndoableChange::Removed(Box::new(UndoableRemoval {
        project: Project::new("Removed", "/tmp/removed"),
        status_snapshot: None,
    })));
    let mut rig = Rig::new(SIZE);

    assert!(
        tab_to(&mut rig, &mut state, &ids::activity_strip::undo()),
        "sanity: Tab must be able to reach the activity strip's own Undo"
    );
    assert!(
        tab_to(&mut rig, &mut state, &ids::activity_strip::dismiss()),
        "sanity: Tab must be able to reach the activity strip's own Dismiss"
    );
}

#[test]
fn detail_panel_controls_are_reachable_by_tab() {
    let project = Project::new("Alpha", "/tmp");
    let project_id = project.id.clone();
    let mut state = AppState::new(AppConfig::default());
    state.workspace = Some(Workspace {
        projects: vec![project],
        ..Workspace::new("Main")
    });
    state.load_phase = LoadPhase::Ready;
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::DetailPanel(DetailPanelMessage::Opened(project_id)),
    );
    assert!(
        tab_to(&mut rig, &mut state, &ids::detail_panel::close()),
        "sanity: Tab must be able to reach the detail panel's own Close"
    );
    assert!(
        tab_to(&mut rig, &mut state, &ids::detail_panel::refresh()),
        "sanity: Tab must be able to reach the detail panel's own Refresh"
    );
}

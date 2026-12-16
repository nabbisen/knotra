use super::*;
use crate::config::AppConfig;
use knotra_vcs::{Project, Workspace};

fn workspace_with_projects(names: &[&str]) -> Workspace {
    Workspace {
        projects: names.iter().map(|n| Project::new(*n, "/tmp")).collect(),
        ..Workspace::new("Test")
    }
}

fn is_noop(task: Task<Message>) -> bool {
    iced_test::runtime::task::into_stream(task).is_none()
}

#[test]
fn advance_card_focus_is_a_noop_off_the_dashboard_screen() {
    let mut state = AppState::new(AppConfig::default());
    state.workspace = Some(workspace_with_projects(&["alpha"]));
    state.screen = Screen::History;

    assert!(is_noop(advance_card_focus(&state, true)));
}

#[test]
fn advance_card_focus_is_a_noop_with_nothing_to_focus() {
    let state = AppState::new(AppConfig::default());
    assert!(is_noop(advance_card_focus(&state, true)));
}

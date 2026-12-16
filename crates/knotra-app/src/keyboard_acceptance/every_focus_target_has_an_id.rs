use super::{Rig, SIZE};
use crate::config::AppConfig;
use crate::state::AppState;
use iced::Rectangle;
use iced::advanced::widget::operation::Focusable;
use iced::advanced::widget::{Id, Operation};
use knotra_vcs::{Project, Workspace};

struct IdlessFocusables(Vec<()>);

impl Operation for IdlessFocusables {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, _state: &mut dyn Focusable) {
        if id.is_none() {
            self.0.push(());
        }
    }
}

/// Builds a real view and asserts that nothing `app_view` itself
/// draws registers as a focus target with no id at all —
/// `super::rebuild`/`Rig` are private to `keyboard_acceptance`'s own
/// module, visible here as one of its child modules, not a second
/// copy.
fn assert_every_focus_target_has_an_id(label: &str, state: &AppState) {
    let mut rig = Rig::new(SIZE);
    let mut ui = super::rebuild(&mut rig, state);
    let mut found = IdlessFocusables(Vec::new());
    ui.operate(&rig.renderer, &mut found);
    assert!(
        found.0.is_empty(),
        "{label}: {} focus target(s) with no id at all",
        found.0.len()
    );
}

fn base_state() -> AppState {
    let mut state = AppState::new(AppConfig::default());
    let alpha = Project::new("Alpha", "/tmp");
    let beta = Project::new("Beta", "/tmp");
    state.workspace = Some(Workspace {
        projects: vec![alpha, beta],
        ..Workspace::new("Main")
    });
    state.load_phase = crate::state::LoadPhase::Ready;
    state
}

#[test]
fn wide_and_compact() {
    for (label, width) in [("wide", 1400.0_f32), ("compact", 700.0_f32)] {
        let mut state = base_state();
        state.width_mode = crate::view::dashboard::WidthMode::from_width(width);
        assert_every_focus_target_has_an_id(label, &state);
    }
}

#[test]
fn selection_mode_on_and_off() {
    for (label, on) in [("selection mode on", true), ("selection mode off", false)] {
        let mut state = base_state();
        state.selection_mode = on;
        assert_every_focus_target_has_an_id(label, &state);
    }
}

#[test]
fn empty_workspace() {
    let mut state = AppState::new(AppConfig::default());
    state.workspace = Some(Workspace::new("Main"));
    state.load_phase = crate::state::LoadPhase::Ready;
    assert_every_focus_target_has_an_id("empty workspace", &state);
}

#[test]
fn no_matches() {
    let mut state = base_state();
    state.filter.search_text = "does-not-match-anything".to_owned();
    assert_every_focus_target_has_an_id("no matches", &state);
}

#[test]
fn arrange_panel_open() {
    let mut state = base_state();
    state.dashboard_arrange_open = true;
    assert_every_focus_target_has_an_id("Arrange panel open", &state);
}

#[test]
fn two_workspaces() {
    let mut state = base_state();
    state.all_workspaces = vec![
        knotra_vcs::Workspace::new("Main"),
        knotra_vcs::Workspace::new("Second"),
    ];
    assert_every_focus_target_has_an_id("two workspaces", &state);
}

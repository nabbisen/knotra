//! RFC-075 stage 3: new-window-focus acceptance tests.

use super::super::{Rig, SIZE, drive, focused_id, key};
use super::{last_message, tab_to};
use crate::config::AppConfig;
use crate::message::{Message, PaletteMessage, WorkspaceMessage};
use crate::state::AppState;
use crate::state::layer::{Layer, WindowFocusMode};
use crate::view::ids;
use iced::keyboard::key::Named;
use knotra_vcs::Workspace;

/// §4 row 5 (first of three new windows beyond what
/// `stage3_amendment_a1_return_on_close` already covers — `entry_id`
/// proven through a real key, not called directly): the command
/// palette, opened by Enter
/// on its own shell button.
#[test]
fn palette_opened_by_enter_focuses_its_own_query_field() {
    let mut state = AppState::new(AppConfig::default());
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(&mut rig, &mut state, &ids::shell::palette()));
    key(&mut rig, &state, Named::Enter);
    let opened = last_message(&rig);
    assert!(matches!(opened, Message::Palette(PaletteMessage::Opened)));
    drive(&mut rig, &mut state, opened);
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );

    assert_eq!(focused_id(&mut rig, &state), Some(ids::palette::query()));
}

/// §4 row 5, second window: Add project, from the empty-workspace
/// screen's own first-class button.
#[test]
fn add_project_opened_by_enter_focuses_the_path_field() {
    let mut state = AppState::new(AppConfig::default());
    state.workspace = Some(Workspace::new("Main"));
    state.load_phase = crate::state::LoadPhase::Ready;
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(
        &mut rig,
        &mut state,
        &ids::empty::add_first_project()
    ));
    key(&mut rig, &state, Named::Enter);
    let opened = last_message(&rig);
    assert!(matches!(
        opened,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened)
    ));
    drive(&mut rig, &mut state, opened);
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );

    assert_eq!(focused_id(&mut rig, &state), Some(ids::add_project::path()));
}

/// §4 row 5, third window: Rename workspace — a different `Layer`
/// from `stage3_amendment_a1_return_on_close`'s own `WorkspaceCreate`,
/// reached the same "replaces the menu, inherits its mode" way.
#[test]
fn rename_workspace_opened_from_the_keyboard_menu_focuses_the_name_field() {
    let mut state = AppState::new(AppConfig::default());
    state.all_workspaces = vec![Workspace::new("Main"), Workspace::new("Second")];
    state.active_workspace_idx = 0;
    state.workspace = state.all_workspaces.first().cloned();
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(
        &mut rig,
        &mut state,
        &ids::shell::workspace_switcher()
    ));
    key(&mut rig, &state, Named::Enter);
    let toggled = last_message(&rig);
    assert!(matches!(
        toggled,
        Message::Workspace(WorkspaceMessage::SwitcherToggled)
    ));
    drive(&mut rig, &mut state, toggled);
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );
    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::WorkspaceMenu)
    );

    assert!(tab_to(&mut rig, &mut state, &ids::switcher::rename()));
    key(&mut rig, &state, Named::Enter);
    let renamed = last_message(&rig);
    assert!(matches!(
        renamed,
        Message::Workspace(WorkspaceMessage::RenameWorkspaceDialogOpened)
    ));
    drive(&mut rig, &mut state, renamed);

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::WorkspaceRename)
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::workspace_manager::name())
    );
}

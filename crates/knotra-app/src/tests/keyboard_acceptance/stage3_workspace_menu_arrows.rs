use super::{Rig, SIZE, drive, focused_id};
use crate::config::AppConfig;
use crate::message::{Message, ShortcutMessage};
use crate::state::AppState;
use crate::view::ids;
use knotra_vcs::Workspace;

fn three_workspaces_menu_open() -> AppState {
    let mut state = AppState::new(AppConfig::default());
    let active = Workspace::new("Active");
    let b = Workspace::new("Beta");
    let c = Workspace::new("Gamma");
    state.all_workspaces = vec![active, b, c];
    state.active_workspace_idx = 0;
    state.workspace = state.all_workspaces.first().cloned();
    state.workspace_mgr.switcher_open = true;
    state
}

#[test]
fn down_and_up_move_real_focus_wrapping_and_skip_the_active_row() {
    let mut state = three_workspaces_menu_open();
    let mut rig = Rig::new(SIZE);

    let beta_row = ids::switcher::row(&state.all_workspaces[1].id);
    let gamma_row = ids::switcher::row(&state.all_workspaces[2].id);
    let add_workspace = ids::switcher::add_workspace();
    let rename = ids::switcher::rename();
    let delete = ids::switcher::delete();

    // The active workspace's own row is never in this list at all
    // (disabled, skipped) — confirmed structurally, not just by
    // never landing on it below.
    let ids_in_order = crate::view::shell::switcher_menu_ids(&state);
    assert_eq!(
        ids_in_order,
        vec![
            beta_row.clone(),
            gamma_row.clone(),
            add_workspace.clone(),
            rename.clone(),
            delete.clone(),
        ]
    );

    for want in [&beta_row, &gamma_row, &add_workspace, &rename, &delete] {
        drive(
            &mut rig,
            &mut state,
            Message::Shortcut(ShortcutMessage::ArrowDown),
        );
        assert_eq!(
            focused_id(&mut rig, &state),
            Some(want.clone()),
            "expected {want:?}"
        );
    }
    // Past the last, ↓ wraps to the first.
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::ArrowDown),
    );
    assert_eq!(focused_id(&mut rig, &state), Some(beta_row.clone()));

    // ↑ from the first wraps to the last.
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::ArrowUp),
    );
    assert_eq!(focused_id(&mut rig, &state), Some(delete.clone()));
}

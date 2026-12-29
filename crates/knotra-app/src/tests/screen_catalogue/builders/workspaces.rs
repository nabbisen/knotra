//! RFC-084 §3's Workspaces rows not already given by
//! `dialog_footer_guard::cases_for_squeeze_check()` (which gives the
//! create and delete dialogs with no error).

use crate::state::AppState;
use crate::state::workspace_mgr::{
    CreateWorkspaceDialog, RenameWorkspaceDialog, WorkspaceNameError,
};
use crate::tests::screen_catalogue::entry::Entry;
use knotra_vcs::Workspace;

fn two_workspaces(state: &mut AppState) {
    let main = Workspace::new("Main");
    let side = Workspace::new("Side");
    state.all_workspaces = vec![main, side];
    state.active_workspace_idx = 0;
}

fn workspace_menu() -> AppState {
    let mut state = crate::tests::make_state();
    two_workspaces(&mut state);
    state.workspace_mgr.switcher_open = true;
    state
}

fn workspace_create_with_error(error: WorkspaceNameError) -> AppState {
    let mut state = crate::tests::make_state();
    two_workspaces(&mut state);
    let message = state.t(error.i18n_key()).to_owned();
    state.workspace_mgr.create_dialog = Some(CreateWorkspaceDialog {
        name: "Side".to_owned(),
        error: Some(message),
    });
    state
}

fn workspace_rename() -> AppState {
    let mut state = crate::tests::make_state();
    two_workspaces(&mut state);
    let workspace_id = state.all_workspaces[0].id;
    state.workspace_mgr.rename_dialog = Some(RenameWorkspaceDialog {
        workspace_id,
        new_name: "Main renamed".to_owned(),
        error: None,
    });
    state
}

fn workspace_rename_with_error(error: WorkspaceNameError) -> AppState {
    let mut state = crate::tests::make_state();
    two_workspaces(&mut state);
    let workspace_id = state.all_workspaces[0].id;
    let message = state.t(error.i18n_key()).to_owned();
    state.workspace_mgr.rename_dialog = Some(RenameWorkspaceDialog {
        workspace_id,
        new_name: "Side".to_owned(),
        error: Some(message),
    });
    state
}

pub(in crate::tests::screen_catalogue) fn entries() -> Vec<Entry> {
    vec![
        Entry::new("workspace-menu", workspace_menu),
        Entry::new("workspace-create-error-empty", || {
            workspace_create_with_error(WorkspaceNameError::Empty)
        }),
        Entry::new("workspace-create-error-duplicate", || {
            workspace_create_with_error(WorkspaceNameError::Duplicate)
        }),
        Entry::new("workspace-rename", workspace_rename),
        Entry::new("workspace-rename-error-empty", || {
            workspace_rename_with_error(WorkspaceNameError::Empty)
        }),
        Entry::new("workspace-rename-error-duplicate", || {
            workspace_rename_with_error(WorkspaceNameError::Duplicate)
        }),
    ]
}

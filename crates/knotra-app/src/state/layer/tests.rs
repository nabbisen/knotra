use super::*;
use crate::config::AppConfig;

fn state() -> AppState {
    AppState::new(AppConfig::default())
}

#[test]
fn nothing_open_has_no_top_layer() {
    assert_eq!(top_layer(&state()), None);
}

#[test]
fn cheat_sheet_outranks_everything_below_it() {
    let mut s = state();
    s.keyboard.cheat_sheet_open = true;
    s.palette.open = true;
    s.active_modal = ActiveModal::Pull;
    assert_eq!(top_layer(&s), Some(Layer::ShortcutsSheet));
}

#[test]
fn palette_outranks_add_project_and_active_modal() {
    let mut s = state();
    s.palette.open = true;
    s.add_project_dialog = Some(crate::state::AddProjectDialog::default());
    s.active_modal = ActiveModal::Pull;
    assert_eq!(top_layer(&s), Some(Layer::Palette));
}

#[test]
fn add_project_outranks_workspace_dialogs_and_active_modal() {
    let mut s = state();
    s.add_project_dialog = Some(crate::state::AddProjectDialog::default());
    s.workspace_mgr.create_dialog = Some(Default::default());
    s.active_modal = ActiveModal::Pull;
    assert_eq!(top_layer(&s), Some(Layer::AddProject));
}

#[test]
fn workspace_create_outranks_active_modal() {
    let mut s = state();
    s.workspace_mgr.create_dialog = Some(Default::default());
    s.active_modal = ActiveModal::Tag;
    assert_eq!(top_layer(&s), Some(Layer::WorkspaceCreate));
}

#[test]
fn workspace_dialog_suppresses_an_open_resolve_sheet() {
    // The `else` branch that sets `layout.sheet` for `Resolve` never
    // runs while `workspace_manager::view` returns `Some` — matching
    // that, not just picking the `dialog` slot over the `sheet` slot.
    let mut s = state();
    s.workspace_mgr.rename_dialog = Some(crate::state::workspace_mgr::RenameWorkspaceDialog {
        workspace_id: knotra_vcs::model::workspace::WorkspaceId::new(),
        new_name: "x".to_owned(),
        error: None,
    });
    s.active_modal = ActiveModal::Resolve(knotra_vcs::ProjectId::new());
    assert_eq!(top_layer(&s), Some(Layer::WorkspaceRename));
}

#[test]
fn each_active_modal_variant_maps_to_its_own_layer() {
    let mut s = state();
    s.active_modal = ActiveModal::Pull;
    assert_eq!(top_layer(&s), Some(Layer::GetLatest));
    s.active_modal = ActiveModal::Tag;
    assert_eq!(top_layer(&s), Some(Layer::SaveReleasePoint));
    s.active_modal = ActiveModal::Switch;
    assert_eq!(top_layer(&s), Some(Layer::ChangeWorkArea));
    s.active_modal = ActiveModal::Changelog;
    assert_eq!(top_layer(&s), Some(Layer::GenerateNotes));
    let id = knotra_vcs::ProjectId::new();
    s.active_modal = ActiveModal::Resolve(id.clone());
    assert_eq!(top_layer(&s), Some(Layer::Resolve(id)));
}

#[test]
fn active_modal_outranks_the_switcher_and_remove_project() {
    let mut s = state();
    s.active_modal = ActiveModal::Pull;
    s.workspace_mgr.switcher_open = true;
    s.confirm_remove_dialog = Some(crate::state::ConfirmRemoveDialog {
        project_id: knotra_vcs::ProjectId::new(),
        project_name: "svc".to_owned(),
    });
    assert_eq!(top_layer(&s), Some(Layer::GetLatest));
}

#[test]
fn switcher_outranks_remove_project() {
    let mut s = state();
    s.workspace_mgr.switcher_open = true;
    s.confirm_remove_dialog = Some(crate::state::ConfirmRemoveDialog {
        project_id: knotra_vcs::ProjectId::new(),
        project_name: "svc".to_owned(),
    });
    assert_eq!(top_layer(&s), Some(Layer::WorkspaceMenu));
}

#[test]
fn remove_project_is_the_last_resort() {
    let mut s = state();
    s.confirm_remove_dialog = Some(crate::state::ConfirmRemoveDialog {
        project_id: knotra_vcs::ProjectId::new(),
        project_name: "svc".to_owned(),
    });
    assert_eq!(top_layer(&s), Some(Layer::RemoveProject));
}

use super::*;

#[test]
fn create_dialog_defaults_empty() {
    let d = CreateWorkspaceDialog::default();
    assert!(d.name.is_empty());
    assert!(d.error.is_none());
}

#[test]
fn workspace_name_rejects_empty() {
    let workspaces = Vec::new();
    assert_eq!(
        validate_workspace_name("  ", &workspaces, None),
        Err(WorkspaceNameError::Empty)
    );
}

#[test]
fn workspace_name_rejects_duplicate_case_insensitive() {
    let workspaces = vec![Workspace::new("Work")];
    assert_eq!(
        validate_workspace_name(" work ", &workspaces, None),
        Err(WorkspaceNameError::Duplicate)
    );
}

#[test]
fn workspace_name_allows_current_name_for_rename() {
    let workspace = Workspace::new("Work");
    let id = workspace.id;
    let workspaces = vec![workspace];
    assert_eq!(
        validate_workspace_name(" work ", &workspaces, Some(&id)),
        Ok("work".to_owned())
    );
}

#[test]
fn delete_active_workspace_selects_nearest_remaining_workspace() {
    assert_eq!(next_active_index_after_delete(0, 3), 0);
    assert_eq!(next_active_index_after_delete(1, 3), 1);
    assert_eq!(next_active_index_after_delete(2, 3), 1);
}

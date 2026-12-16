use super::*;
use crate::config::AppConfig;
use knotra_vcs::{
    ConflictStatus, Project, ProjectStatus, RemoteStatus, RepositoryIdentity, VcsKind,
    WorkingTreeStatus, Workspace, WorkspaceStatus,
};

/// A project with no `WorkspaceStatus` entry classifies as
/// `NeedsHelp`/`StatusUnknown` (`state/dashboard.rs::classify`'s `else`
/// branch) — the one tier never collapsed regardless of config, so this
/// alone is enough for a visible card.
fn needs_help_project(name: &str) -> Project {
    Project::new(name, "/tmp")
}

/// A clean status (no conflict, no relevant counts) classifies as
/// `AllSet` — collapsed by default (`AppConfig::default()`'s
/// `dashboard_all_set_collapsed: true`).
fn clean_status(project_id: knotra_vcs::ProjectId) -> ProjectStatus {
    ProjectStatus {
        project_id,
        identity: RepositoryIdentity {
            path: "/tmp".into(),
            vcs_kind: VcsKind::Git,
        },
        context: None,
        remote: RemoteStatus::default(),
        working_tree: WorkingTreeStatus::default(),
        conflict: ConflictStatus::default(),
        refreshed_at: jiff::Timestamp::now(),
        read_error: None,
    }
}

#[test]
fn card_focus_ids_contains_only_row_name_ids_in_display_order() {
    let mut state = AppState::new(AppConfig::default());
    let a = needs_help_project("alpha");
    let b = needs_help_project("beta");
    let (a_id, b_id) = (a.id.clone(), b.id.clone());
    state.workspace = Some(Workspace {
        projects: vec![a, b],
        ..Workspace::new("Test")
    });

    let ids = card_focus_ids(&state);
    assert_eq!(
        ids,
        vec![
            crate::view::ids::row::name(&a_id),
            crate::view::ids::row::name(&b_id),
        ],
        "only the two row-name ids, in display order — no checkboxes, \
         section headers, or row actions"
    );
}

#[test]
fn card_focus_ids_skips_rows_in_a_collapsed_all_set_section() {
    let mut state = AppState::new(AppConfig::default());
    // Asserted explicitly so this test fails loudly if the default ever
    // changes, rather than silently passing for the wrong reason.
    assert!(state.config.dashboard_all_set_collapsed);

    let needs_help = needs_help_project("alpha");
    let all_set = needs_help_project("beta");
    let needs_help_id = needs_help.id.clone();
    let all_set_id = all_set.id.clone();
    state.workspace = Some(Workspace {
        projects: vec![needs_help, all_set],
        ..Workspace::new("Test")
    });
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![clean_status(all_set_id)],
        last_refresh: None,
    });

    let ids = card_focus_ids(&state);
    assert_eq!(
        ids,
        vec![crate::view::ids::row::name(&needs_help_id)],
        "the AllSet-tier project sits in a collapsed section and must \
         be excluded"
    );
}

//! RFC-084 Amendment A1 §3's "Generate notes" row, missing from §3 of the
//! first handoff.

use crate::state::{ActiveModal, AppState};
use crate::tests::screen_catalogue::entry::{Entry, fixed_time};
use knotra_vcs::model::changelog::ProjectCommits;
use knotra_vcs::{ChangelogDraft, Project, Workspace};

/// RFC-084 Amendment A1 §3: every selected project ran, but none had a
/// new commit since the chosen reference -- `plain.changelog.no_changes_found`,
/// not `plain.changelog.no_projects` (that one needs an empty `projects`
/// list instead, already drawn by `dialog: changelog Idle (Generate)`).
fn changelog_ready_nothing_to_say() -> AppState {
    use crate::state::changelog::ChangelogPhase;

    let mut state = crate::tests::make_state();
    let project = Project::new("knotra-app", "/tmp/knotra-demo/knotra-app");
    let project_id = project.id.clone();
    let workspace = Workspace {
        projects: vec![project],
        ..Workspace::new("Main")
    };
    state.workspace = Some(workspace);
    state.active_modal = ActiveModal::Changelog;
    state
        .changelog
        .project_selection
        .insert(project_id.clone(), true);
    state.changelog.phase = ChangelogPhase::Ready(ChangelogDraft {
        release_name: "v1.0.0".to_owned(),
        generated_at: fixed_time(),
        projects: vec![ProjectCommits {
            project_id,
            project_name: "knotra-app".to_owned(),
            since_ref: "abc123".to_owned(),
            entries: Vec::new(),
            error: None,
        }],
    });
    state
}

pub(in crate::tests::screen_catalogue) fn entries() -> Vec<Entry> {
    vec![Entry::new(
        "changelog-ready-nothing-to-say",
        changelog_ready_nothing_to_say,
    )]
}

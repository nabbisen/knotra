use crate::state::AppState;
use iced_test::core::Size;
use knotra_vcs::{
    ConflictStatus, Project, ProjectStatus, RemoteStatus, RepositoryIdentity, VcsKind,
    WorkingTreeStatus, Workspace, WorkspaceStatus,
};

/// One project per `StatusFilter` category, each category given a
/// **different count** (1 through 5) — Task 110 §2 also checks each
/// chip's own status-count digit, and a fixture that gave every
/// category the same count (as Task 108 A1's own fixture did, one
/// project each) would make `find("1")` ambiguous: all five chips
/// would show "1" at once, and `find` returns only the first match in
/// traversal order, not necessarily the chip under test. Distinct
/// counts make `find("1")`/`find("2")`/…/`find("5")` each name
/// exactly one chip's own count unambiguously.
fn install_one_project_per_status(state: &mut AppState) {
    state.config.dashboard_all_set_collapsed = false;

    let base_status = |project: &Project| ProjectStatus {
        project_id: project.id.clone(),
        identity: RepositoryIdentity {
            path: project.path.clone(),
            vcs_kind: VcsKind::Git,
        },
        context: None,
        remote: RemoteStatus::default(),
        working_tree: WorkingTreeStatus::default(),
        conflict: ConflictStatus::default(),
        refreshed_at: jiff::Timestamp::now(),
        read_error: None,
    };

    let mut all_projects = Vec::new();
    let mut all_statuses = Vec::new();

    // Needs help: 1 project, conflicted.
    for n in 1..=1 {
        let project = Project::new(format!("Needs Help Co {n}"), format!("/tmp/needs-{n}"));
        let mut status = base_status(&project);
        status.conflict = ConflictStatus {
            has_conflict: true,
            conflict_count: Some(2),
            detection_unavailable: false,
        };
        all_projects.push(project);
        all_statuses.push(status);
    }
    // Unsaved work: 2 projects, dirty.
    for n in 1..=2 {
        let project = Project::new(format!("Unsaved Work Co {n}"), format!("/tmp/dirty-{n}"));
        let mut status = base_status(&project);
        status.working_tree = WorkingTreeStatus {
            uncommitted_count: 3,
            untracked_count: 0,
        };
        all_projects.push(project);
        all_statuses.push(status);
    }
    // Updates available (behind): 3 projects.
    for n in 1..=3 {
        let project = Project::new(format!("Behind Co {n}"), format!("/tmp/behind-{n}"));
        let mut status = base_status(&project);
        status.remote = RemoteStatus {
            ahead: 0,
            behind: 2,
            upstream: Some("origin/main".to_owned()),
        };
        all_projects.push(project);
        all_statuses.push(status);
    }
    // Local commits (ahead): 4 projects.
    for n in 1..=4 {
        let project = Project::new(format!("Ahead Co {n}"), format!("/tmp/ahead-{n}"));
        let mut status = base_status(&project);
        status.remote = RemoteStatus {
            ahead: 2,
            behind: 0,
            upstream: Some("origin/main".to_owned()),
        };
        all_projects.push(project);
        all_statuses.push(status);
    }
    // All set: 5 projects.
    for n in 1..=5 {
        let project = Project::new(format!("All Set Co {n}"), format!("/tmp/allset-{n}"));
        let status = base_status(&project);
        all_projects.push(project);
        all_statuses.push(status);
    }

    let mut workspace = Workspace::new("Demo");
    workspace.projects = all_projects;
    state.all_workspaces = vec![workspace];
    state.active_workspace_idx = 0;
    state.workspace = state.all_workspaces.first().cloned();
    state.workspace_status = Some(WorkspaceStatus {
        projects: all_statuses,
        last_refresh: None,
    });
}

/// A generously wide logical size: nothing in the dashboard's own
/// widths (the search field's 220px, the longest Japanese label) asks
/// for anything near this, so a label rendered here is at its
/// natural, unclamped size.
const REFERENCE_SIZE: Size = Size {
    width: 4000.0,
    height: 2000.0,
};

/// Builds a reference [`Simulator`] from the same state (so the same
/// locale, selection mode and `width_mode`-driven composition apply)
/// at [`REFERENCE_SIZE`], to read a label's natural size from.
fn reference_simulator(state: &AppState) -> iced_test::Simulator<'_, crate::message::Message> {
    crate::tests::headless::simulator(crate::view::app_view(state), REFERENCE_SIZE)
}

/// Checks that `label` renders at exactly its own natural size (width
/// within 0.5px, height exactly equal) in `ui`, and that it lies
/// entirely inside `viewport_width` — a control can be unclamped and
/// still pushed off-screen, which the size check alone does not catch
/// (Review 280 §2.1's own "⋯" finding). `reference` is a
/// [`Simulator`] built from the same state at [`REFERENCE_SIZE`].
/// Returns the failure message instead of panicking, so the caller
/// can run the full matrix and report every cell that fails.
fn check_label(
    ui: &mut iced_test::Simulator<'_, crate::message::Message>,
    reference: &mut iced_test::Simulator<'_, crate::message::Message>,
    label: &str,
    viewport_width: f32,
    context: &str,
) -> Result<(), String> {
    let actual = ui
        .find(label)
        .map_err(|e| format!("{context}: label {label:?} not found: {e}"))?
        .bounds();
    let natural = reference
        .find(label)
        .map_err(|e| format!("{context}: label {label:?} not found at the reference size: {e}"))?
        .bounds();

    let mut problems = Vec::new();
    if (actual.width - natural.width).abs() > 0.5 {
        problems.push(format!(
            "width {:.2} != natural {:.2} (clamped)",
            actual.width, natural.width
        ));
    }
    if actual.height != natural.height {
        problems.push(format!(
            "height {:.2} != natural {:.2}",
            actual.height, natural.height
        ));
    }
    if actual.x + actual.width > viewport_width + 0.5 {
        problems.push(format!(
            "right edge {:.2} exceeds the viewport's {:.2}",
            actual.x + actual.width,
            viewport_width
        ));
    }

    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{context}: label {label:?} {actual:?} (natural {natural:?}): {}",
            problems.join("; ")
        ))
    }
}

mod control_fits_its_space;
mod japanese_word_wrap;
mod line_never_wraps_or_clamps;
mod release_window_at_533x400;

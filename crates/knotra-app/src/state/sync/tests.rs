use super::*;
use jiff::Timestamp;
use knotra_vcs::{
    ProjectId, WorkspaceStatus,
    model::status::{ConflictStatus, RemoteStatus, RepositoryIdentity, VcsKind, WorkingTreeStatus},
};

fn make_project(name: &str) -> knotra_vcs::Project {
    knotra_vcs::Project::new(name, "/tmp")
}

fn make_status(
    project_id: ProjectId,
    uncommitted: u32,
    conflict: bool,
) -> knotra_vcs::ProjectStatus {
    make_status_with_upstream(project_id, uncommitted, conflict, Some("origin/main"))
}

fn make_status_with_upstream(
    project_id: ProjectId,
    uncommitted: u32,
    conflict: bool,
    upstream: Option<&str>,
) -> knotra_vcs::ProjectStatus {
    knotra_vcs::ProjectStatus {
        project_id,
        identity: RepositoryIdentity {
            path: "/tmp".into(),
            vcs_kind: VcsKind::Git,
        },
        context: None,
        remote: RemoteStatus {
            upstream: upstream.map(str::to_owned),
            ..RemoteStatus::default()
        },
        working_tree: WorkingTreeStatus {
            uncommitted_count: uncommitted,
            untracked_count: 0,
        },
        conflict: ConflictStatus {
            has_conflict: conflict,
            conflict_count: None,
            detection_unavailable: false,
        },
        refreshed_at: Timestamp::now(),
        read_error: None,
    }
}

#[test]
fn clean_project_gets_pull_disposition() {
    let p = make_project("svc");
    let status = make_status(p.id.clone(), 0, false);
    let ws = WorkspaceStatus {
        projects: vec![status],
        last_refresh: None,
    };

    let mut sc = SyncCenterState::default();
    sc.project_selection.insert(p.id.clone(), true);
    let plan = sc.build_plan(std::slice::from_ref(&p), Some(&ws));

    assert_eq!(plan.entries[0].disposition, SmartPullDisposition::Pull);
}

#[test]
fn dirty_project_defaults_to_fetch_only() {
    let p = make_project("svc");
    let status = make_status(p.id.clone(), 3, false);
    let ws = WorkspaceStatus {
        projects: vec![status],
        last_refresh: None,
    };

    let mut sc = SyncCenterState::default();
    sc.project_selection.insert(p.id.clone(), true);
    let plan = sc.build_plan(std::slice::from_ref(&p), Some(&ws));

    assert_eq!(plan.entries[0].disposition, SmartPullDisposition::FetchOnly);
}

#[test]
fn conflicted_project_is_excluded() {
    let p = make_project("svc");
    let status = make_status(p.id.clone(), 0, true);
    let ws = WorkspaceStatus {
        projects: vec![status],
        last_refresh: None,
    };

    let mut sc = SyncCenterState::default();
    sc.project_selection.insert(p.id.clone(), true);
    let plan = sc.build_plan(std::slice::from_ref(&p), Some(&ws));

    assert_eq!(plan.entries[0].disposition, SmartPullDisposition::Excluded);
    assert_eq!(
        plan.entries[0].skip_reason,
        Some(SmartPullSkipReason::Conflict)
    );
}

/// RFC-077 D1: "Ready to finish" is still `has_conflict: true` — an
/// operation is in progress, it has just resolved every file — so Get
/// latest safely must keep skipping it exactly as it skips "Needs a
/// choice". This test uses `conflict_count: Some(0)` directly, since
/// `make_status`'s own helper always leaves it `None`.
#[test]
fn conflicted_project_ready_to_finish_is_also_excluded() {
    let p = make_project("svc");
    let mut status = make_status(p.id.clone(), 0, true);
    status.conflict.conflict_count = Some(0);
    let ws = WorkspaceStatus {
        projects: vec![status],
        last_refresh: None,
    };

    let mut sc = SyncCenterState::default();
    sc.project_selection.insert(p.id.clone(), true);
    let plan = sc.build_plan(std::slice::from_ref(&p), Some(&ws));

    assert_eq!(plan.entries[0].disposition, SmartPullDisposition::Excluded);
    assert_eq!(
        plan.entries[0].skip_reason,
        Some(SmartPullSkipReason::Conflict)
    );
}

#[test]
fn deselected_project_is_excluded() {
    let p = make_project("svc");
    let mut sc = SyncCenterState::default();
    sc.project_selection.insert(p.id.clone(), true);
    sc.project_selection.insert(p.id.clone(), false);

    let plan = sc.build_plan(std::slice::from_ref(&p), None);
    assert_eq!(plan.entries[0].disposition, SmartPullDisposition::Excluded);
    assert_eq!(
        plan.entries[0].skip_reason,
        Some(SmartPullSkipReason::Deselected)
    );
}

#[test]
fn selected_project_without_upstream_is_excluded() {
    let p = make_project("svc");
    let status = make_status_with_upstream(p.id.clone(), 0, false, None);
    let ws = WorkspaceStatus {
        projects: vec![status],
        last_refresh: None,
    };

    let mut sc = SyncCenterState::default();
    sc.project_selection.insert(p.id.clone(), true);
    let plan = sc.build_plan(std::slice::from_ref(&p), Some(&ws));

    assert_eq!(plan.entries[0].disposition, SmartPullDisposition::Excluded);
    assert_eq!(
        plan.entries[0].skip_reason,
        Some(SmartPullSkipReason::NoUpstream)
    );
}

#[test]
fn mixed_upstream_plan_has_pull_and_skipped_no_upstream() {
    let p1 = make_project("has-upstream");
    let p2 = make_project("no-upstream");

    let s1 = make_status(p1.id.clone(), 0, false);
    let s2 = make_status_with_upstream(p2.id.clone(), 0, false, None);
    let ws = WorkspaceStatus {
        projects: vec![s1, s2],
        last_refresh: None,
    };

    let mut sc = SyncCenterState::default();
    sc.project_selection.insert(p1.id.clone(), true);
    sc.project_selection.insert(p2.id.clone(), true);
    let plan = sc.build_plan(&[p1, p2], Some(&ws));

    assert_eq!(plan.pull_count(), 1);
    assert_eq!(plan.excluded_count(), 1);
    assert_eq!(
        plan.entries[1].skip_reason,
        Some(SmartPullSkipReason::NoUpstream)
    );
}

#[test]
fn user_override_stash_and_pull() {
    let p = make_project("svc");
    let status = make_status(p.id.clone(), 2, false);
    let ws = WorkspaceStatus {
        projects: vec![status],
        last_refresh: None,
    };

    let mut sc = SyncCenterState::default();
    sc.project_selection.insert(p.id.clone(), true);
    sc.disposition_overrides
        .insert(p.id.clone(), SmartPullDisposition::StashAndPull);

    let plan = sc.build_plan(std::slice::from_ref(&p), Some(&ws));
    assert_eq!(
        plan.entries[0].disposition,
        SmartPullDisposition::StashAndPull
    );
}

/// RFC-081 D9 S2: "a choice ... come[s] before any override" — an
/// override must never pull a project that needs a choice, even when
/// the user set one before the conflict was known.
#[test]
fn user_override_never_reaches_a_project_that_needs_a_choice() {
    let p = make_project("svc");
    let status = make_status(p.id.clone(), 0, true);
    let ws = WorkspaceStatus {
        projects: vec![status],
        last_refresh: None,
    };

    let mut sc = SyncCenterState::default();
    sc.project_selection.insert(p.id.clone(), true);
    sc.disposition_overrides
        .insert(p.id.clone(), SmartPullDisposition::Pull);

    let plan = sc.build_plan(std::slice::from_ref(&p), Some(&ws));
    assert_eq!(
        plan.entries[0].disposition,
        SmartPullDisposition::Excluded,
        "an override must not reach a project that needs a choice"
    );
    assert_eq!(
        plan.entries[0].skip_reason,
        Some(SmartPullSkipReason::Conflict)
    );
}

/// RFC-081 D9 S2: "... and an unknown state come before any override".
/// When the unmerged-file count could not be read, `detection_unavailable`
/// must behave the same as "no status" for an override's purposes —
/// never pulled, skipped with the existing missing-status reason.
#[test]
fn user_override_never_reaches_a_project_with_an_unreadable_state() {
    let p = make_project("svc");
    let mut status = make_status(p.id.clone(), 0, false);
    status.conflict.detection_unavailable = true;
    let ws = WorkspaceStatus {
        projects: vec![status],
        last_refresh: None,
    };

    let mut sc = SyncCenterState::default();
    sc.project_selection.insert(p.id.clone(), true);
    sc.disposition_overrides
        .insert(p.id.clone(), SmartPullDisposition::Pull);

    let plan = sc.build_plan(std::slice::from_ref(&p), Some(&ws));
    assert_eq!(
        plan.entries[0].disposition,
        SmartPullDisposition::Excluded,
        "an override must not reach a project whose conflict state is unreadable"
    );
    assert_eq!(
        plan.entries[0].skip_reason,
        Some(SmartPullSkipReason::MissingStatus)
    );
}

#[test]
fn plan_pull_count() {
    let p1 = make_project("a");
    let p2 = make_project("b");
    let p3 = make_project("c");

    let s1 = make_status(p1.id.clone(), 0, false);
    let s2 = make_status(p2.id.clone(), 1, false); // dirty → FetchOnly
    let s3 = make_status(p3.id.clone(), 0, true); // conflict → Excluded
    let ws = WorkspaceStatus {
        projects: vec![s1, s2, s3],
        last_refresh: None,
    };

    let mut sc = SyncCenterState::default();
    sc.project_selection.insert(p1.id.clone(), true);
    sc.project_selection.insert(p2.id.clone(), true);
    sc.project_selection.insert(p3.id.clone(), true);
    let plan = sc.build_plan(&[p1, p2, p3], Some(&ws));

    assert_eq!(plan.pull_count(), 1);
    assert_eq!(plan.excluded_count(), 1);
}

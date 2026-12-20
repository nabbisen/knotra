use super::*;
use jiff::Timestamp;
use knotra_vcs::model::status::{
    ConflictStatus, RemoteStatus, RepositoryIdentity, VcsContext, VcsKind, WorkingTreeStatus,
};
use uuid::Uuid;

fn project(number: u128, name: &str, group: Option<&str>) -> Project {
    let mut project = Project::new(name, format!("/project/{number}"));
    project.id = ProjectId(Uuid::from_u128(number));
    project.group = group.map(str::to_owned);
    project
}

fn status(project: &Project) -> knotra_vcs::ProjectStatus {
    knotra_vcs::ProjectStatus {
        project_id: project.id.clone(),
        identity: RepositoryIdentity {
            path: project.path.clone(),
            vcs_kind: VcsKind::Git,
        },
        context: Some(VcsContext {
            label: "feature/work".to_owned(),
            branch: Some("feature/work".to_owned()),
            jj_change_id: None,
            jj_bookmark: None,
            is_detached: false,
            unborn: false,
        }),
        remote: RemoteStatus::default(),
        working_tree: WorkingTreeStatus::default(),
        conflict: ConflictStatus::default(),
        refreshed_at: Timestamp::now(),
        read_error: None,
    }
}

fn entry_for<'a>(
    project: &'a Project,
    status: Option<&'a knotra_vcs::ProjectStatus>,
    missing: bool,
) -> DashboardEntry<'a> {
    classify(project, status, missing)
}

#[test]
fn classification_uses_the_specified_priority_and_typed_detached_fact() {
    let project = project(1, "api", None);
    let mut status = status(&project);
    status.conflict.has_conflict = true;
    status.conflict.detection_unavailable = true;
    status.read_error = Some("read failed".to_owned());
    status.context.as_mut().expect("context").is_detached = true;
    status.working_tree.uncommitted_count = 2;
    status.remote.ahead = 3;
    status.remote.behind = 4;

    assert_eq!(
        entry_for(&project, Some(&status), true).cause,
        Some(DashboardCause::MissingPath)
    );
    assert_eq!(
        entry_for(&project, Some(&status), false).cause,
        Some(DashboardCause::Conflict)
    );
    status.conflict.has_conflict = false;
    assert_eq!(
        entry_for(&project, Some(&status), false).cause,
        Some(DashboardCause::ConflictDetectionUnavailable)
    );
    status.conflict.detection_unavailable = false;
    assert_eq!(
        entry_for(&project, Some(&status), false).cause,
        Some(DashboardCause::ReadUnavailable)
    );
    status.read_error = None;
    assert_eq!(
        entry_for(&project, Some(&status), false).cause,
        Some(DashboardCause::DetachedContext)
    );

    status.identity.vcs_kind = VcsKind::Jujutsu;
    status.context.as_mut().expect("context").branch = None;
    status.context.as_mut().expect("context").jj_change_id = Some("abc123".to_owned());
    assert_eq!(
        entry_for(&project, Some(&status), false).cause,
        Some(DashboardCause::DetachedContext)
    );
}

/// RFC-077 D1: "Needs a choice" when at least one file is unmerged
/// (or the count could not be read); "Ready to finish" when an
/// operation is in progress but `conflict_count` is `Some(0)`. Both
/// stay in `NeedsHelp`, and both get the same (danger) badge.
#[test]
fn ready_to_finish_is_its_own_cause_distinct_from_needs_a_choice() {
    let project = project(1, "api", None);
    let mut status = status(&project);
    status.conflict.has_conflict = true;
    status.conflict.conflict_count = Some(1);
    let entry = entry_for(&project, Some(&status), false);
    assert_eq!(entry.tier, DashboardTier::NeedsHelp);
    assert_eq!(entry.cause, Some(DashboardCause::Conflict));

    status.conflict.conflict_count = Some(0);
    let entry = entry_for(&project, Some(&status), false);
    assert_eq!(entry.tier, DashboardTier::NeedsHelp);
    assert_eq!(entry.cause, Some(DashboardCause::ReadyToFinish));
    assert_eq!(badge_for_cause(entry.cause.unwrap()).0, Tone::Danger);
}

#[test]
fn display_labels_do_not_create_in_progress_or_help_tiers() {
    let project = project(1, "api", None);
    for label in ["main", "master", "trunk", "feature/work", "bookmark"] {
        let mut status = status(&project);
        status.context.as_mut().expect("context").label = label.to_owned();
        status.context.as_mut().expect("context").branch = Some(label.to_owned());
        assert_eq!(
            entry_for(&project, Some(&status), false).tier,
            DashboardTier::AllSet
        );
    }
    let not_yet_read = entry_for(&project, None, false);
    assert_eq!(not_yet_read.tier, DashboardTier::Loading);
    assert_eq!(not_yet_read.cause, None);
}

#[test]
fn fact_filters_follow_the_complete_typed_truth_table() {
    let project = project(1, "api", None);
    let mut observed = status(&project);
    observed.remote.behind = 1;
    observed.remote.ahead = 1;
    observed.working_tree.uncommitted_count = 1;

    let mut cases = Vec::new();
    cases.push((
        entry_for(&project, Some(&observed), true),
        [false, false, false, false, true],
    ));

    let mut missing_with_stale_conflict = observed.clone();
    missing_with_stale_conflict.conflict.has_conflict = true;
    let missing_conflict_entry = entry_for(&project, Some(&missing_with_stale_conflict), true);
    assert_eq!(missing_conflict_entry.tier, DashboardTier::NeedsHelp);
    assert_eq!(
        missing_conflict_entry.cause,
        Some(DashboardCause::MissingPath)
    );
    cases.push((missing_conflict_entry, [false, false, false, false, true]));

    let mut conflict = observed.clone();
    conflict.conflict.has_conflict = true;
    cases.push((
        entry_for(&project, Some(&conflict), false),
        [false, true, true, true, true],
    ));

    let mut detection = observed.clone();
    detection.conflict.detection_unavailable = true;
    cases.push((
        entry_for(&project, Some(&detection), false),
        [false, true, true, true, true],
    ));

    let mut read = observed.clone();
    read.read_error = Some("failed".to_owned());
    cases.push((
        entry_for(&project, Some(&read), false),
        [false, false, false, false, true],
    ));

    let mut detached = observed.clone();
    detached.context.as_mut().expect("context").is_detached = true;
    cases.push((
        entry_for(&project, Some(&detached), false),
        [false, true, true, true, true],
    ));
    // RFC-073 A8 handoff D21: not yet read matches no chip at all —
    // not even "Needs help", unlike every other row in this table.
    let loading_entry = entry_for(&project, None, false);
    assert_eq!(loading_entry.tier, DashboardTier::Loading);
    cases.push((loading_entry, [false, false, false, false, false]));
    cases.push((
        entry_for(&project, Some(&observed), false),
        [false, true, true, true, false],
    ));

    let clean = status(&project);
    cases.push((
        entry_for(&project, Some(&clean), false),
        [true, false, false, false, false],
    ));

    let filters = [
        StatusFilter::AllSet,
        StatusFilter::Behind,
        StatusFilter::Ahead,
        StatusFilter::Dirty,
        StatusFilter::NeedsHelp,
    ];
    for (entry, expected) in cases {
        for (filter, expected) in filters.iter().zip(expected) {
            assert_eq!(
                matches_status_filter(&entry, filter),
                expected,
                "{filter:?}"
            );
        }
    }
}

#[test]
fn relevant_count_and_recommended_order_use_kind_before_value() {
    let projects = vec![
        project(1, "one changed", None),
        project(2, "many behind", None),
        project(3, "five changed", None),
        project(4, "ahead", None),
    ];
    let mut statuses: Vec<_> = projects.iter().map(status).collect();
    statuses[0].working_tree.uncommitted_count = 1;
    statuses[0].remote.behind = 200;
    statuses[1].remote.behind = 100;
    statuses[2].working_tree.uncommitted_count = 5;
    statuses[3].remote.ahead = 2;
    let workspace_status = WorkspaceStatus {
        projects: statuses,
        last_refresh: None,
    };
    let display = build_dashboard_display(
        &projects,
        Some(&workspace_status),
        &HashSet::new(),
        &FilterState::default(),
        DashboardDisplayOptions {
            grouping: DashboardGrouping::None,
            sort: DashboardSort::Recommended,
            in_progress_collapsed: false,
            all_set_collapsed: false,
        },
    );
    assert_eq!(
        display.ordered_selectable_ids,
        vec![
            projects[2].id.clone(),
            projects[0].id.clone(),
            projects[3].id.clone(),
            projects[1].id.clone(),
        ]
    );
    assert_eq!(
        display.sections[0].entries[1].relevant_count,
        Some(RelevantCount {
            kind: ProgressKind::Uncommitted,
            value: 1,
        })
    );
}

#[test]
fn project_groups_are_case_stable_with_ungrouped_last() {
    let projects = vec![
        project(1, "z", None),
        project(2, "b", Some("alpha")),
        project(3, "a", Some("Alpha")),
        project(4, "c", Some("Beta")),
    ];
    let statuses = WorkspaceStatus {
        projects: projects.iter().map(status).collect(),
        last_refresh: None,
    };
    let display = build_dashboard_display(
        &projects,
        Some(&statuses),
        &HashSet::new(),
        &FilterState::default(),
        DashboardDisplayOptions {
            grouping: DashboardGrouping::ProjectGroup,
            sort: DashboardSort::NameAscending,
            in_progress_collapsed: false,
            all_set_collapsed: true,
        },
    );
    let keys: Vec<_> = display
        .sections
        .iter()
        .map(|section| section.key.clone())
        .collect();
    assert_eq!(
        keys,
        vec![
            DashboardSectionKey::ProjectGroup(Some("Alpha".to_owned())),
            DashboardSectionKey::ProjectGroup(Some("alpha".to_owned())),
            DashboardSectionKey::ProjectGroup(Some("Beta".to_owned())),
            DashboardSectionKey::ProjectGroup(None),
        ]
    );
}

#[test]
fn selectable_ids_equal_rendered_rows_for_all_display_combinations() {
    let projects = vec![
        project(1, "help", Some("A")),
        project(2, "work", Some("A")),
        project(3, "set", None),
    ];
    let mut statuses: Vec<_> = projects.iter().map(status).collect();
    statuses[0].conflict.has_conflict = true;
    statuses[1].working_tree.untracked_count = 2;
    let workspace_status = WorkspaceStatus {
        projects: statuses,
        last_refresh: None,
    };

    for grouping in [
        DashboardGrouping::Attention,
        DashboardGrouping::ProjectGroup,
        DashboardGrouping::None,
    ] {
        for sort in [DashboardSort::Recommended, DashboardSort::NameAscending] {
            for in_progress_collapsed in [false, true] {
                for all_set_collapsed in [false, true] {
                    let display = build_dashboard_display(
                        &projects,
                        Some(&workspace_status),
                        &HashSet::new(),
                        &FilterState::default(),
                        DashboardDisplayOptions {
                            grouping,
                            sort,
                            in_progress_collapsed,
                            all_set_collapsed,
                        },
                    );
                    let rendered: Vec<_> = display
                        .sections
                        .iter()
                        .filter(|section| !section.collapsed)
                        .flat_map(|section| section.entries.iter())
                        .map(|entry| entry.project.id.clone())
                        .collect();
                    assert_eq!(display.ordered_selectable_ids, rendered);
                    let unique: HashSet<_> = display
                        .sections
                        .iter()
                        .flat_map(|section| section.entries.iter())
                        .map(|entry| entry.project.id.clone())
                        .collect();
                    assert_eq!(unique.len(), projects.len());
                    assert_eq!(
                        display
                            .sections
                            .iter()
                            .map(|section| section.entries.len())
                            .sum::<usize>(),
                        projects.len()
                    );
                    if grouping != DashboardGrouping::Attention {
                        assert_eq!(display.ordered_selectable_ids.len(), projects.len());
                    }
                }
            }
        }
    }
}

/// RFC-071 D3/Amendment A4: every chip's tone, matching the table's
/// five rows (RFC-073 D5 removed `Conflict`, the sixth).
#[test]
fn badge_for_filter_matches_d3s_table() {
    assert_eq!(badge_for_filter(&StatusFilter::NeedsHelp).0, Tone::Danger);
    assert_eq!(badge_for_filter(&StatusFilter::Dirty).0, Tone::Warning);
    assert_eq!(badge_for_filter(&StatusFilter::Behind).0, Tone::Info);
    assert_eq!(badge_for_filter(&StatusFilter::Ahead).0, Tone::Info);
    assert_eq!(badge_for_filter(&StatusFilter::AllSet).0, Tone::Success);
}

/// RFC-071 D3: every `DashboardCause` is `danger` — none of them is
/// "all set" or "in progress".
#[test]
fn badge_for_cause_is_always_danger() {
    for cause in [
        DashboardCause::MissingPath,
        DashboardCause::Conflict,
        DashboardCause::ReadyToFinish,
        DashboardCause::ConflictDetectionUnavailable,
        DashboardCause::ReadUnavailable,
        DashboardCause::DetachedContext,
    ] {
        assert_eq!(badge_for_cause(cause).0, Tone::Danger, "{cause:?}");
    }
}

/// RFC-073 A8 handoff D21: `Loading` is calm — `info`, not `danger`.
#[test]
fn badge_for_loading_is_info() {
    assert_eq!(badge_for_loading().0, Tone::Info);
}

/// RFC-073 D3: the kind label tells something only when the workspace
/// holds both Git and Jujutsu — not for no status at all, not for one
/// kind alone, not for the same kind twice.
#[test]
fn workspace_has_mixed_vcs_kinds_requires_both_kinds_present() {
    let git_project = project(1, "git-repo", None);
    let mut git_status = status(&git_project);
    git_status.identity.vcs_kind = VcsKind::Git;

    let other_git_project = project(2, "other-git-repo", None);
    let mut other_git_status = status(&other_git_project);
    other_git_status.identity.vcs_kind = VcsKind::Git;

    let jj_project = project(3, "jj-repo", None);
    let mut jj_status = status(&jj_project);
    jj_status.identity.vcs_kind = VcsKind::Jujutsu;

    assert!(!workspace_has_mixed_vcs_kinds(None));

    let git_only = WorkspaceStatus {
        projects: vec![git_status.clone(), other_git_status],
        last_refresh: None,
    };
    assert!(!workspace_has_mixed_vcs_kinds(Some(&git_only)));

    let mixed = WorkspaceStatus {
        projects: vec![git_status, jj_status],
        last_refresh: None,
    };
    assert!(workspace_has_mixed_vcs_kinds(Some(&mixed)));
}

/// RFC-071 D3: `Uncommitted`/`Untracked` are both
/// "Unsaved work" (`warning`); `Ahead`/`Behind` are both `info`.
#[test]
fn badge_for_progress_matches_d3s_table() {
    assert_eq!(
        badge_for_progress(ProgressKind::Uncommitted).0,
        Tone::Warning
    );
    assert_eq!(badge_for_progress(ProgressKind::Untracked).0, Tone::Warning);
    assert_eq!(badge_for_progress(ProgressKind::Ahead).0, Tone::Info);
    assert_eq!(badge_for_progress(ProgressKind::Behind).0, Tone::Info);
}

#[test]
fn badge_for_all_set_is_success() {
    assert_eq!(badge_for_all_set().0, Tone::Success);
}

/// RFC-071 D5: a chip's count reads from the full classified set,
/// independent of the active search text or other status-filter
/// toggles — toggling `NeedsHelp` must not move `AllSet`'s own number.
#[test]
fn count_for_filter_is_independent_of_active_filters() {
    let needs_help = project(1, "needs-help", None);
    let mut needs_help_status = status(&needs_help);
    needs_help_status.conflict.has_conflict = true;

    let all_set = project(2, "all-set", None);
    let all_set_status = status(&all_set);

    let projects = [needs_help.clone(), all_set.clone()];
    let ws_status = knotra_vcs::WorkspaceStatus {
        projects: vec![needs_help_status, all_set_status],
        ..Default::default()
    };
    let missing = HashSet::new();

    assert_eq!(
        count_for_filter(
            &projects,
            Some(&ws_status),
            &missing,
            &StatusFilter::NeedsHelp
        ),
        1
    );
    assert_eq!(
        count_for_filter(&projects, Some(&ws_status), &missing, &StatusFilter::AllSet),
        1
    );
    assert_eq!(
        count_for_filter(&projects, Some(&ws_status), &missing, &StatusFilter::Dirty),
        0
    );
}

/// RFC-073 A8 handoff D21/R9: three points of the same start-up — all
/// loading, part-way, done — each checked the same two ways: which
/// sections `build_dashboard_display` draws, and what every status
/// chip counts (`Loading` must never move one).
#[test]
fn three_points_of_a_start_up_the_loading_group_and_the_chips() {
    let alpha = project(1, "alpha", None);
    let beta = project(2, "beta", None);
    let gamma = project(3, "gamma", None);
    let projects = [alpha.clone(), beta.clone(), gamma.clone()];
    let missing = HashSet::new();
    let filters = [
        StatusFilter::AllSet,
        StatusFilter::Behind,
        StatusFilter::Ahead,
        StatusFilter::Dirty,
        StatusFilter::NeedsHelp,
    ];
    let options = DashboardDisplayOptions {
        grouping: DashboardGrouping::Attention,
        sort: DashboardSort::Recommended,
        in_progress_collapsed: false,
        all_set_collapsed: false,
    };

    // Point 1 — start-up: no project has been read yet. All three sit
    // in the one `Loading` section; no chip counts any of them —
    // not even `NeedsHelp`, the old (pre-RFC-073-D21) home for "unknown".
    let display =
        build_dashboard_display(&projects, None, &missing, &FilterState::default(), options);
    assert_eq!(
        display.sections.iter().map(|s| &s.key).collect::<Vec<_>>(),
        vec![&DashboardSectionKey::Tier(DashboardTier::Loading)]
    );
    assert_eq!(display.sections[0].entries.len(), 3);
    for filter in &filters {
        assert_eq!(
            count_for_filter(&projects, None, &missing, filter),
            0,
            "{filter:?} must stay at 0 while every project is still Loading"
        );
    }

    // Point 2 — part-way: Alpha has been read (clean, so `AllSet`);
    // Beta and Gamma have not. `Loading` holds the two unread
    // projects; `AllSet`'s own chip — the only one with anything to
    // count yet — reads 1.
    let ws_status = knotra_vcs::WorkspaceStatus {
        projects: vec![status(&alpha)],
        ..Default::default()
    };
    let display = build_dashboard_display(
        &projects,
        Some(&ws_status),
        &missing,
        &FilterState::default(),
        options,
    );
    assert_eq!(
        display.sections.iter().map(|s| &s.key).collect::<Vec<_>>(),
        vec![
            &DashboardSectionKey::Tier(DashboardTier::Loading),
            &DashboardSectionKey::Tier(DashboardTier::AllSet),
        ]
    );
    assert_eq!(display.sections[0].entries.len(), 2);
    assert_eq!(display.sections[1].entries.len(), 1);
    assert_eq!(
        count_for_filter(&projects, Some(&ws_status), &missing, &StatusFilter::AllSet),
        1
    );
    assert_eq!(
        count_for_filter(
            &projects,
            Some(&ws_status),
            &missing,
            &StatusFilter::NeedsHelp
        ),
        0
    );

    // Point 3 — done: every project has been read. `Loading` holds
    // nothing, so it does not appear at all — "the group appears
    // only while it has a project in it" (RFC-073 D21).
    let mut beta_status = status(&beta);
    beta_status.conflict.has_conflict = true;
    let ws_status = knotra_vcs::WorkspaceStatus {
        projects: vec![status(&alpha), beta_status, status(&gamma)],
        ..Default::default()
    };
    let display = build_dashboard_display(
        &projects,
        Some(&ws_status),
        &missing,
        &FilterState::default(),
        options,
    );
    assert!(
        !display
            .sections
            .iter()
            .any(|s| s.key == DashboardSectionKey::Tier(DashboardTier::Loading)),
        "once every project has been read, Loading must not appear at all"
    );
    assert_eq!(
        count_for_filter(
            &projects,
            Some(&ws_status),
            &missing,
            &StatusFilter::NeedsHelp
        ),
        1
    );
    assert_eq!(
        count_for_filter(&projects, Some(&ws_status), &missing, &StatusFilter::AllSet),
        2
    );
}

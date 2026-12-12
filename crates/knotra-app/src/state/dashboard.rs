//! Pure dashboard classification, filtering, grouping, and ordering.

use std::{cmp::Ordering, collections::HashSet};

use knotra_ui::widget::{Tone, status_symbol as symbol};
use knotra_vcs::{ProjectId, WorkspaceStatus, model::project::Project};

use crate::{
    config::{DashboardGrouping, DashboardSort},
    message::StatusFilter,
    state::FilterState,
};

/// `Loading` sorts before every other tier (`#[derive(Ord)]` uses
/// declaration order) — RFC-073 A8 handoff D21: a project not yet read
/// shows first, not folded into `NeedsHelp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DashboardTier {
    Loading,
    NeedsHelp,
    InProgress,
    AllSet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DashboardCause {
    MissingPath,
    /// "Needs a choice": an operation is in progress, and at least one
    /// file is still unmerged (RFC-077 D1).
    Conflict,
    /// "Ready to finish": an operation is in progress, but every file has
    /// been resolved — `ConflictStatus::conflict_count` is `Some(0)`
    /// (RFC-077 D1).
    ReadyToFinish,
    ConflictDetectionUnavailable,
    ReadUnavailable,
    DetachedContext,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProgressKind {
    Uncommitted,
    Untracked,
    Ahead,
    Behind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelevantCount {
    pub kind: ProgressKind,
    pub value: u32,
}

#[derive(Debug, Clone)]
pub struct DashboardEntry<'a> {
    pub project: &'a Project,
    pub status: Option<&'a knotra_vcs::ProjectStatus>,
    pub tier: DashboardTier,
    pub cause: Option<DashboardCause>,
    pub relevant_count: Option<RelevantCount>,
}

// --- RFC-071 D3 / Amendment A4: tone and symbol ----------------------------
//
// A badge goes on each row's status line and on each chip — never on a
// group heading, which is structure, not a status (A4). Every function here
// is exhaustive over its own enum, with no `_` arm, so a new `StatusFilter`,
// `DashboardCause` or `ProgressKind` variant fails to compile without a
// tone and a symbol, rather than silently rendering with neither.

/// A chip's badge. Every `StatusFilter` variant is one of D3's five rows
/// (RFC-073 D5 removed the sixth, `Conflict` — "Needs a choice" duplicated
/// `NeedsHelp`'s own meaning), each its own row.
#[must_use]
pub fn badge_for_filter(filter: &StatusFilter) -> (Tone, snora::Icon) {
    match filter {
        StatusFilter::NeedsHelp => (Tone::Danger, symbol::alert()),
        StatusFilter::Dirty => (Tone::Warning, symbol::unsaved()),
        StatusFilter::Behind => (Tone::Info, symbol::updates_available()),
        StatusFilter::Ahead => (Tone::Info, symbol::local_commits()),
        StatusFilter::AllSet => (Tone::Success, symbol::all_set()),
    }
}

/// A needs-help row's badge. Every `DashboardCause` variant is a reason a
/// project needs help — none of them is "all set" or "in progress" — so
/// every one shares D3's "Needs help, Needs a choice, unreadable" row:
/// `danger`, alert.
#[must_use]
pub fn badge_for_cause(cause: DashboardCause) -> (Tone, snora::Icon) {
    match cause {
        DashboardCause::MissingPath
        | DashboardCause::Conflict
        | DashboardCause::ReadyToFinish
        | DashboardCause::ConflictDetectionUnavailable
        | DashboardCause::ReadUnavailable
        | DashboardCause::DetachedContext => (Tone::Danger, symbol::alert()),
    }
}

/// A loading row's badge (RFC-073 A8 handoff D21): a calm, neutral sign —
/// `info`, not `danger` — a project not yet read is not a problem.
#[must_use]
pub fn badge_for_loading() -> (Tone, snora::Icon) {
    (Tone::Info, symbol::loading())
}

/// An in-progress row's badge. `Uncommitted`/`Untracked` are both "work not
/// yet saved to the repository" (Review 250 §3 confirms `Untracked` here) —
/// D3's "Unsaved work" row, `warning`. `Ahead`/`Behind` are D3's "Local
/// commits"/"Updates available" rows, both `info` but with different
/// arrows.
#[must_use]
pub fn badge_for_progress(kind: ProgressKind) -> (Tone, snora::Icon) {
    match kind {
        ProgressKind::Uncommitted | ProgressKind::Untracked => (Tone::Warning, symbol::unsaved()),
        ProgressKind::Ahead => (Tone::Info, symbol::local_commits()),
        ProgressKind::Behind => (Tone::Info, symbol::updates_available()),
    }
}

/// An all-set row's badge. D3's "All set" row: `success`, check. A plain
/// function rather than a one-armed match over a unit case, since there is
/// no enum to be exhaustive over here.
#[must_use]
pub fn badge_for_all_set() -> (Tone, snora::Icon) {
    (Tone::Success, symbol::all_set())
}

/// RFC-073 D9: the one outcome-to-badge mapping used everywhere a
/// completed per-project operation shows its result outside the dashboard
/// itself — the ready check (`freezer.rs`), Smart Pull's plan and results,
/// Change work area's results, and History's entry outcome and per-project
/// lines — so "success"/"failure"/"skipped" always mean the same colour
/// and symbol, never a screen-specific glyph. Exhaustive over
/// `ProjectOperationOutcome`, the same discipline as this file's other
/// `badge_for_*` functions, even though the type it classifies is not
/// dashboard-specific.
#[must_use]
pub fn badge_for_operation_outcome(
    outcome: knotra_vcs::model::operation::ProjectOperationOutcome,
) -> (Tone, snora::Icon) {
    use knotra_vcs::model::operation::ProjectOperationOutcome;
    match outcome {
        ProjectOperationOutcome::Succeeded => (Tone::Success, symbol::all_set()),
        ProjectOperationOutcome::Failed => (Tone::Danger, symbol::alert()),
        ProjectOperationOutcome::Skipped => (Tone::Info, symbol::skipped()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DashboardSectionKey {
    Tier(DashboardTier),
    ProjectGroup(Option<String>),
    Flat,
}

#[derive(Debug, Clone)]
pub struct DashboardSection<'a> {
    pub key: DashboardSectionKey,
    pub collapsed: bool,
    pub entries: Vec<DashboardEntry<'a>>,
}

#[derive(Debug, Clone, Default)]
pub struct DashboardDisplay<'a> {
    pub sections: Vec<DashboardSection<'a>>,
    pub ordered_selectable_ids: Vec<ProjectId>,
}

#[derive(Debug, Clone, Copy)]
pub struct DashboardDisplayOptions {
    pub grouping: DashboardGrouping,
    pub sort: DashboardSort,
    pub in_progress_collapsed: bool,
    pub all_set_collapsed: bool,
}

/// Every project, classified, before `FilterState` (search text, active
/// group, status-filter toggles) narrows the list. Shared by
/// [`build_dashboard_display`] and [`count_for_filter`] — RFC-071 D5's chip
/// counts read from this same unfiltered set, so toggling one chip never
/// moves another chip's own number.
fn classify_all<'a>(
    projects: &'a [Project],
    workspace_status: Option<&'a WorkspaceStatus>,
    missing_projects: &HashSet<ProjectId>,
) -> Vec<DashboardEntry<'a>> {
    let statuses = workspace_status
        .map(|status| status.projects.as_slice())
        .unwrap_or_default();
    projects
        .iter()
        .map(|project| {
            let status = statuses
                .iter()
                .find(|status| status.project_id == project.id);
            classify(project, status, missing_projects.contains(&project.id))
        })
        .collect()
}

/// RFC-071 D5: a chip's own count — how many of the full, unfiltered
/// classified set match `filter`.
#[must_use]
pub fn count_for_filter(
    projects: &[Project],
    workspace_status: Option<&WorkspaceStatus>,
    missing_projects: &HashSet<ProjectId>,
    filter: &StatusFilter,
) -> usize {
    classify_all(projects, workspace_status, missing_projects)
        .iter()
        .filter(|entry| matches_status_filter(entry, filter))
        .count()
}

pub fn build_dashboard_display<'a>(
    projects: &'a [Project],
    workspace_status: Option<&'a WorkspaceStatus>,
    missing_projects: &HashSet<ProjectId>,
    filter: &FilterState,
    options: DashboardDisplayOptions,
) -> DashboardDisplay<'a> {
    let mut entries: Vec<_> = classify_all(projects, workspace_status, missing_projects)
        .into_iter()
        .filter(|entry| matches_filter(entry, filter))
        .collect();

    sort_entries(&mut entries, options.sort);

    let sections = match options.grouping {
        DashboardGrouping::Attention => attention_sections(
            entries,
            options.in_progress_collapsed,
            options.all_set_collapsed,
        ),
        DashboardGrouping::ProjectGroup => project_group_sections(entries),
        DashboardGrouping::None => (!entries.is_empty())
            .then_some(DashboardSection {
                key: DashboardSectionKey::Flat,
                collapsed: false,
                entries,
            })
            .into_iter()
            .collect(),
    };
    let ordered_selectable_ids = sections
        .iter()
        .filter(|section| !section.collapsed)
        .flat_map(|section| section.entries.iter())
        .map(|entry| entry.project.id.clone())
        .collect();

    DashboardDisplay {
        sections,
        ordered_selectable_ids,
    }
}

/// RFC-073 A8 handoff §1: the one condition for "ready to finish" — an
/// unfinished Git operation whose conflicts are all marked done
/// (`conflict_count` read as exactly zero, not merely absent). Shared by
/// [`classify`] (the dashboard's own cause) and `detail_panel.rs`/
/// `freezer.rs` (which say the same state in their own words), so none of
/// the three keeps a second copy of this test.
pub(crate) fn conflict_is_ready_to_finish(
    conflict: &knotra_vcs::model::status::ConflictStatus,
) -> bool {
    conflict.has_conflict && conflict.conflict_count == Some(0)
}

fn classify<'a>(
    project: &'a Project,
    status: Option<&'a knotra_vcs::ProjectStatus>,
    path_missing: bool,
) -> DashboardEntry<'a> {
    let (tier, cause, relevant_count) = if path_missing {
        (
            DashboardTier::NeedsHelp,
            Some(DashboardCause::MissingPath),
            None,
        )
    } else if let Some(status) = status {
        if status.conflict.has_conflict {
            (
                DashboardTier::NeedsHelp,
                Some(if conflict_is_ready_to_finish(&status.conflict) {
                    DashboardCause::ReadyToFinish
                } else {
                    DashboardCause::Conflict
                }),
                None,
            )
        } else if status.conflict.detection_unavailable {
            (
                DashboardTier::NeedsHelp,
                Some(DashboardCause::ConflictDetectionUnavailable),
                None,
            )
        } else if status.read_error.is_some() {
            (
                DashboardTier::NeedsHelp,
                Some(DashboardCause::ReadUnavailable),
                None,
            )
        } else if status
            .context
            .as_ref()
            .is_some_and(|context| context.is_detached)
        {
            (
                DashboardTier::NeedsHelp,
                Some(DashboardCause::DetachedContext),
                None,
            )
        } else if let Some(relevant_count) = relevant_count(status) {
            (DashboardTier::InProgress, None, Some(relevant_count))
        } else {
            (DashboardTier::AllSet, None, None)
        }
    } else {
        // RFC-073 A8 handoff D21: not yet read is not a problem — its own
        // calm `Loading` tier, not folded into `NeedsHelp`. A status that
        // *could not* be read stays under `NeedsHelp`/`MissingPath` (the
        // `path_missing` branch above) or `ReadUnavailable` (checked
        // inside the `Some(status)` branch once a read error comes back) —
        // both already handled before this final `else`, which is reached
        // only when no read has completed for this project at all.
        (DashboardTier::Loading, None, None)
    };

    DashboardEntry {
        project,
        status,
        tier,
        cause,
        relevant_count,
    }
}

fn relevant_count(status: &knotra_vcs::ProjectStatus) -> Option<RelevantCount> {
    [
        (
            ProgressKind::Uncommitted,
            status.working_tree.uncommitted_count,
        ),
        (ProgressKind::Untracked, status.working_tree.untracked_count),
        (ProgressKind::Ahead, status.remote.ahead),
        (ProgressKind::Behind, status.remote.behind),
    ]
    .into_iter()
    .find(|(_, value)| *value > 0)
    .map(|(kind, value)| RelevantCount { kind, value })
}

fn matches_filter(entry: &DashboardEntry<'_>, filter: &FilterState) -> bool {
    if !filter.search_text.is_empty()
        && !entry
            .project
            .name
            .to_lowercase()
            .contains(&filter.search_text.to_lowercase())
    {
        return false;
    }
    if let Some(group) = &filter.active_group
        && entry.project.group.as_deref() != Some(group.as_str())
    {
        return false;
    }
    filter.status_filters.is_empty()
        || filter
            .status_filters
            .iter()
            .any(|status_filter| matches_status_filter(entry, status_filter))
}

fn matches_status_filter(entry: &DashboardEntry<'_>, filter: &StatusFilter) -> bool {
    let usable_status_facts = !matches!(
        entry.cause,
        Some(DashboardCause::MissingPath | DashboardCause::ReadUnavailable)
    );
    match filter {
        StatusFilter::AllSet => entry.tier == DashboardTier::AllSet,
        StatusFilter::Behind => {
            usable_status_facts && entry.status.is_some_and(|status| status.remote.behind > 0)
        }
        StatusFilter::Ahead => {
            usable_status_facts && entry.status.is_some_and(|status| status.remote.ahead > 0)
        }
        StatusFilter::Dirty => {
            usable_status_facts
                && entry
                    .status
                    .is_some_and(|status| status.working_tree.is_dirty())
        }
        StatusFilter::NeedsHelp => entry.tier == DashboardTier::NeedsHelp,
    }
}

/// RFC-073 D3: whether the active workspace holds both Git and Jujutsu
/// projects — the only time a row's VCS-kind label ("Git" / "jj") tells
/// the viewer something a single-kind workspace wouldn't already imply.
/// `None` (no status snapshot yet) counts as not-mixed, the same as an
/// empty workspace: there is nothing yet to call "mixed".
#[must_use]
pub fn workspace_has_mixed_vcs_kinds(workspace_status: Option<&WorkspaceStatus>) -> bool {
    let projects = workspace_status
        .map(|status| status.projects.as_slice())
        .unwrap_or(&[]);
    let has_git = projects
        .iter()
        .any(|p| p.identity.vcs_kind == knotra_vcs::VcsKind::Git);
    let has_jujutsu = projects
        .iter()
        .any(|p| p.identity.vcs_kind == knotra_vcs::VcsKind::Jujutsu);
    has_git && has_jujutsu
}

fn attention_sections<'a>(
    entries: Vec<DashboardEntry<'a>>,
    in_progress_collapsed: bool,
    all_set_collapsed: bool,
) -> Vec<DashboardSection<'a>> {
    [
        // RFC-073 A8 handoff D21: first in the list, and never collapsed —
        // the same as `NeedsHelp` below, which also carries no collapse
        // toggle. "The group appears only while it has a project in it" is
        // `filter_map`'s own `(!tier_entries.is_empty())` below, unchanged.
        (DashboardTier::Loading, false),
        (DashboardTier::NeedsHelp, false),
        (DashboardTier::InProgress, in_progress_collapsed),
        (DashboardTier::AllSet, all_set_collapsed),
    ]
    .into_iter()
    .filter_map(|(tier, collapsed)| {
        let tier_entries: Vec<_> = entries
            .iter()
            .filter(|entry| entry.tier == tier)
            .cloned()
            .collect();
        (!tier_entries.is_empty()).then_some(DashboardSection {
            key: DashboardSectionKey::Tier(tier),
            collapsed,
            entries: tier_entries,
        })
    })
    .collect()
}

fn project_group_sections<'a>(entries: Vec<DashboardEntry<'a>>) -> Vec<DashboardSection<'a>> {
    let mut names: Vec<String> = entries
        .iter()
        .filter_map(|entry| entry.project.group.clone())
        .collect();
    names.sort_by(|left, right| {
        left.to_lowercase()
            .cmp(&right.to_lowercase())
            .then_with(|| left.cmp(right))
    });
    names.dedup();

    let mut sections: Vec<_> = names
        .into_iter()
        .map(|name| DashboardSection {
            key: DashboardSectionKey::ProjectGroup(Some(name.clone())),
            collapsed: false,
            entries: entries
                .iter()
                .filter(|entry| entry.project.group.as_deref() == Some(name.as_str()))
                .cloned()
                .collect(),
        })
        .collect();
    let ungrouped: Vec<_> = entries
        .into_iter()
        .filter(|entry| entry.project.group.is_none())
        .collect();
    if !ungrouped.is_empty() {
        sections.push(DashboardSection {
            key: DashboardSectionKey::ProjectGroup(None),
            collapsed: false,
            entries: ungrouped,
        });
    }
    sections
}

fn sort_entries(entries: &mut [DashboardEntry<'_>], sort: DashboardSort) {
    entries.sort_by(|left, right| match sort {
        DashboardSort::NameAscending => compare_identity(left, right),
        DashboardSort::Recommended => left
            .tier
            .cmp(&right.tier)
            .then_with(|| match left.tier {
                DashboardTier::Loading => Ordering::Equal,
                DashboardTier::NeedsHelp => cause_rank(left.cause).cmp(&cause_rank(right.cause)),
                DashboardTier::InProgress => compare_progress(left, right),
                DashboardTier::AllSet => Ordering::Equal,
            })
            .then_with(|| compare_identity(left, right)),
    });
}

fn compare_progress(left: &DashboardEntry<'_>, right: &DashboardEntry<'_>) -> Ordering {
    match (left.relevant_count, right.relevant_count) {
        (Some(left), Some(right)) => left
            .kind
            .cmp(&right.kind)
            .then_with(|| right.value.cmp(&left.value)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn cause_rank(cause: Option<DashboardCause>) -> u8 {
    match cause {
        Some(DashboardCause::Conflict) => 0,
        Some(DashboardCause::ReadyToFinish) => 1,
        Some(DashboardCause::MissingPath) => 2,
        Some(DashboardCause::ConflictDetectionUnavailable) => 3,
        Some(DashboardCause::ReadUnavailable) => 4,
        Some(DashboardCause::DetachedContext) => 5,
        None => 6,
    }
}

fn compare_identity(left: &DashboardEntry<'_>, right: &DashboardEntry<'_>) -> Ordering {
    left.project
        .name
        .to_lowercase()
        .cmp(&right.project.name.to_lowercase())
        .then_with(|| {
            left.project
                .id
                .to_string()
                .cmp(&right.project.id.to_string())
        })
}

#[cfg(test)]
mod tests {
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

    /// RFC-071 D3 / Review 250 §3: `Uncommitted`/`Untracked` are both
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
        // not even `NeedsHelp`, the old (pre-D21) home for "unknown".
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
        // only while it has a project in it" (D21).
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
}

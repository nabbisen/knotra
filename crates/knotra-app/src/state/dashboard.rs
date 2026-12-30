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
/// every one shares RFC-071 D3's "Needs help, Needs a choice, unreadable" row:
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
/// yet saved to the repository" —
/// RFC-071 D3's "Unsaved work" row, `warning`. `Ahead`/`Behind` are RFC-071 D3's "Local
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

/// An all-set row's badge. RFC-071 D3's "All set" row: `success`, check. A plain
/// function rather than a one-armed match over a unit case, since there is
/// no enum to be exhaustive over here.
#[must_use]
pub fn badge_for_all_set() -> (Tone, snora::Icon) {
    (Tone::Success, symbol::all_set())
}

/// RFC-089 D6: a queued-but-not-yet-run row's badge — `info`, the same
/// hollow-circle glyph the typed "○" it replaces drew.
#[must_use]
pub fn badge_for_waiting() -> (Tone, snora::Icon) {
    (Tone::Info, symbol::waiting())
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
mod tests;

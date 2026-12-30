//! RFC-084 §2's exhaustive matches, one per `knotra-app` type the handoff lists.

use super::Coverage;
use crate::state::add_project_search::{SearchPhase, SearchStopReason};
use crate::state::changelog::ChangelogPhase;
use crate::state::conflict_ops::{ConflictOutcome, ConflictPhase};
use crate::state::context::ContextPhase;
use crate::state::detail_panel::RecentCommitsPhase;
use crate::state::freezer::FreezerPhase;
use crate::state::layer::Layer;
use crate::state::sync::SyncPhase;
use crate::state::topology::TopologyPhase;
use crate::state::workspace_mgr::WorkspaceNameError;
use crate::state::{AddProjectStep, LoadPhase, RetryUnavailableReason, Screen};

pub(in crate::tests::screen_catalogue) fn screen_coverage(v: &Screen) -> Coverage {
    match v {
        Screen::Dashboard => {
            Coverage::ShownBy(&["dashboard selection mode, every reason, failed check"])
        }
        Screen::History => Coverage::ShownBy(&["history-the-list"]),
        Screen::Settings => Coverage::ShownBy(&["settings-top"]),
    }
}

pub(in crate::tests::screen_catalogue) fn layer_coverage(v: &Layer) -> Coverage {
    match v {
        Layer::ShortcutsSheet => Coverage::ShownBy(&["shortcuts-sheet"]),
        Layer::Palette => Coverage::ShownBy(&["palette-highlighted"]),
        Layer::AddProject => Coverage::ShownBy(&["dialog: add_project ChooseFolder (Next)"]),
        Layer::WorkspaceCreate => {
            Coverage::ShownBy(&["dialog: workspace_manager create (Create workspace)"])
        }
        Layer::WorkspaceRename => Coverage::ShownBy(&["workspace-rename"]),
        Layer::WorkspaceDelete => Coverage::ShownBy(&["dialog: workspace_manager delete (Delete)"]),
        Layer::RemoveProject => Coverage::ShownBy(&["dialog: remove_project (Remove from list)"]),
        Layer::WorkspaceMenu => Coverage::ShownBy(&["workspace-menu"]),
        Layer::GetLatest => Coverage::ShownBy(&[
            "dialog: smart_pull AwaitingConfirm, Get latest safely's plan (Start getting latest)",
        ]),
        Layer::SaveReleasePoint => Coverage::ShownBy(&[
            "dialog: freezer ValidationReady, many entries (Save a release point)",
        ]),
        Layer::GenerateNotes => Coverage::ShownBy(&["dialog: changelog Idle (Generate)"]),
        Layer::ChangeWorkArea => Coverage::ShownBy(&["dialog: context_switch (Change work area)"]),
        Layer::Resolve(_) => Coverage::ShownBy(&["resolve-browsing-many-files-git"]),
    }
}

pub(in crate::tests::screen_catalogue) fn add_project_step_coverage(
    v: &AddProjectStep,
) -> Coverage {
    match v {
        AddProjectStep::ChooseFolder => {
            Coverage::ShownBy(&["dialog: add_project ChooseFolder (Next)"])
        }
        AddProjectStep::NameProject => {
            Coverage::ShownBy(&["dialog: add_project NameProject (Add)"])
        }
        AddProjectStep::Search(_) => {
            Coverage::ShownBy(&["dialog: add_project search, many found rows (Add projects)"])
        }
    }
}

pub(in crate::tests::screen_catalogue) fn search_phase_coverage(v: &SearchPhase) -> Coverage {
    match v {
        SearchPhase::Running { .. } => {
            Coverage::ShownBy(&["dialog: add_project search, running (Cancel alone)"])
        }
        SearchPhase::Done(_) => {
            Coverage::ShownBy(&["dialog: add_project search, many found rows (Add projects)"])
        }
    }
}

pub(in crate::tests::screen_catalogue) fn search_stop_reason_coverage(
    v: &SearchStopReason,
) -> Coverage {
    match v {
        SearchStopReason::Limit => Coverage::ShownBy(&["add-project-search-stopped-limit"]),
        SearchStopReason::User => Coverage::ShownBy(&["add-project-search-stopped-user"]),
    }
}

pub(in crate::tests::screen_catalogue) fn sync_phase_coverage(v: &SyncPhase) -> Coverage {
    match v {
        SyncPhase::Idle => Coverage::Unreachable(
            "the Get latest modal never opens while this stays Idle -- opening it moves \
             straight to Planning or AwaitingConfirm",
        ),
        SyncPhase::FetchRunning { .. } => Coverage::ShownBy(&["get-latest-fetch-running"]),
        SyncPhase::Planning => Coverage::ShownBy(&["get-latest-planning"]),
        SyncPhase::RetryPreparing => Coverage::ShownBy(&["get-latest-retry-preparing"]),
        SyncPhase::RetryPreparationFailed => {
            Coverage::ShownBy(&["dialog: smart_pull RetryPreparationFailed (Review retry)"])
        }
        SyncPhase::AwaitingConfirm(_) => Coverage::ShownBy(&[
            "dialog: smart_pull AwaitingConfirm, Get latest safely's plan (Start getting latest)",
            "get-latest-plan-with-skip-reasons",
        ]),
        SyncPhase::PullRunning { .. } => Coverage::ShownBy(&["get-latest-pull-running"]),
        SyncPhase::Done(_) => Coverage::ShownBy(&[
            "dialog: smart_pull Done (Close, with Show details)",
            "get-latest-done-all-succeeded",
            "get-latest-done-some-failed",
            "get-latest-done-some-skipped",
            "get-latest-done-details-open",
            "get-latest-done-fetch-failed",
            "get-latest-done-work-not-restored",
            "get-latest-done-work-not-found",
            "get-latest-done-generic-failure",
            "get-latest-done-choice-needed-after-update",
        ]),
    }
}

pub(in crate::tests::screen_catalogue) fn freezer_phase_coverage(v: &FreezerPhase) -> Coverage {
    match v {
        FreezerPhase::Idle => Coverage::ShownBy(&["dialog: freezer Idle (Check readiness)"]),
        FreezerPhase::Validating { .. } => Coverage::ShownBy(&["release-point-validating"]),
        FreezerPhase::ValidationReady(_) => Coverage::ShownBy(&[
            "dialog: freezer ValidationReady, many entries (Save a release point)",
            "dialog: freezer ValidationReady, unreadable entry (Cancel, with Show details)",
            "release-point-every-blocker",
            "release-point-with-impact-warnings",
        ]),
        FreezerPhase::Executing => Coverage::ShownBy(&["release-point-executing"]),
        FreezerPhase::Done(_) => Coverage::ShownBy(&[
            "dialog: freezer Done (Close alone)",
            "release-point-done-rolled-back",
            "release-point-done-rollback-failed",
            "release-point-done-nothing-done",
        ]),
    }
}

pub(in crate::tests::screen_catalogue) fn context_phase_coverage(v: &ContextPhase) -> Coverage {
    match v {
        ContextPhase::Idle => Coverage::Unreachable(
            "the Change work area modal never opens while this stays Idle -- opening it moves \
             straight to LoadingList or, from cache, BrowsingList",
        ),
        ContextPhase::LoadingList(_) => Coverage::ShownBy(&["change-work-area-loading-list"]),
        ContextPhase::BrowsingList { .. } => Coverage::ShownBy(&[
            "dialog: context_switch BrowsingList (Cancel alone)",
            "change-work-area-list-with-candidates",
        ]),
        ContextPhase::ConfirmSwitch { .. } => Coverage::ShownBy(&[
            "dialog: context_switch (Change work area)",
            "change-work-area-confirm-clean",
        ]),
        ContextPhase::Switching { .. } => Coverage::ShownBy(&["change-work-area-switching"]),
        ContextPhase::Done(_) => Coverage::ShownBy(&[
            "dialog: context_switch Done (Close, with Show details)",
            "change-work-area-failed",
            "change-work-area-failed-details-open",
            "change-work-area-blocked-by-changes",
        ]),
    }
}

pub(in crate::tests::screen_catalogue) fn changelog_phase_coverage(v: &ChangelogPhase) -> Coverage {
    match v {
        ChangelogPhase::Idle => Coverage::ShownBy(&["dialog: changelog Idle (Generate)"]),
        ChangelogPhase::Collecting => {
            Coverage::ShownBy(&["dialog: changelog Collecting (Cancel alone)"])
        }
        ChangelogPhase::Ready(_) => Coverage::ShownBy(&[
            "dialog: changelog Ready (Close alone)",
            "changelog-ready-nothing-to-say",
        ]),
    }
}

pub(in crate::tests::screen_catalogue) fn recent_commits_phase_coverage(
    v: &RecentCommitsPhase,
) -> Coverage {
    match v {
        RecentCommitsPhase::Idle => Coverage::ShownBy(&["detail-panel-in-trouble"]),
        RecentCommitsPhase::Loading(_) => Coverage::ShownBy(&["detail-panel-loading-commits"]),
        RecentCommitsPhase::Loaded { .. } => Coverage::ShownBy(&["detail-panel-healthy"]),
    }
}

pub(in crate::tests::screen_catalogue) fn conflict_phase_coverage(v: &ConflictPhase) -> Coverage {
    match v {
        ConflictPhase::Idle => Coverage::Unreachable(
            "the Resolve sheet never opens while this stays Idle -- opening it moves straight \
             to Loading or, from cache, Browsing",
        ),
        ConflictPhase::Loading(_) => Coverage::ShownBy(&["resolve-loading"]),
        ConflictPhase::Browsing { .. } => Coverage::ShownBy(&[
            "resolve-browsing-git",
            "resolve-browsing-jujutsu",
            "resolve-browsing-many-files-git",
        ]),
        ConflictPhase::ConfirmStop { .. } => {
            Coverage::ShownBy(&["dialog: conflict resolve, ConfirmStop (Stop and discard edits)"])
        }
        ConflictPhase::Operating { .. } => Coverage::ShownBy(&["resolve-operating"]),
        ConflictPhase::Done { .. } => Coverage::ShownBy(&[
            "resolve-done-stopped-merge",
            "resolve-done-stopped-cherry-pick",
            "resolve-done-stopped-revert",
            "resolve-done-stopped-rebase",
            "resolve-done-stopped-am",
            "resolve-done-failed",
        ]),
    }
}

pub(in crate::tests::screen_catalogue) fn conflict_outcome_coverage(
    v: &ConflictOutcome,
) -> Coverage {
    match v {
        ConflictOutcome::Stopped(_) => Coverage::ShownBy(&[
            "resolve-done-stopped-merge",
            "resolve-done-stopped-cherry-pick",
            "resolve-done-stopped-revert",
            "resolve-done-stopped-rebase",
            "resolve-done-stopped-am",
        ]),
        ConflictOutcome::Failed { .. } => Coverage::ShownBy(&["resolve-done-failed"]),
    }
}

pub(in crate::tests::screen_catalogue) fn load_phase_coverage(v: &LoadPhase) -> Coverage {
    match v {
        LoadPhase::Startup => Coverage::ShownBy(&["dashboard-startup"]),
        LoadPhase::Refreshing => Coverage::ShownBy(&["dashboard-refreshing"]),
        LoadPhase::Ready => Coverage::ShownBy(&["dashboard-every-status-at-once"]),
    }
}

pub(in crate::tests::screen_catalogue) fn topology_phase_coverage(v: &TopologyPhase) -> Coverage {
    match v {
        TopologyPhase::Idle | TopologyPhase::Scanning => Coverage::Unreachable(
            "never drawn directly -- no view code reads TopologyPhase; its effect is the \
             freezer's own impact_warnings/topology_checked, covered by \
             release-point-with-impact-warnings below",
        ),
        TopologyPhase::Ready(_) => Coverage::ShownBy(&["release-point-with-impact-warnings"]),
    }
}

pub(in crate::tests::screen_catalogue) fn workspace_name_error_coverage(
    v: &WorkspaceNameError,
) -> Coverage {
    match v {
        WorkspaceNameError::Empty => Coverage::ShownBy(&[
            "workspace-create-error-empty",
            "workspace-rename-error-empty",
        ]),
        WorkspaceNameError::Duplicate => Coverage::ShownBy(&[
            "workspace-create-error-duplicate",
            "workspace-rename-error-duplicate",
        ]),
    }
}

pub(in crate::tests::screen_catalogue) fn retry_unavailable_reason_coverage(
    v: &RetryUnavailableReason,
) -> Coverage {
    match v {
        RetryUnavailableReason::NoEligibleTargets => {
            Coverage::ShownBy(&["dashboard selection mode, every reason, failed check"])
        }
        RetryUnavailableReason::ContextSwitch => {
            Coverage::ShownBy(&["result-strip-retry-unavailable-context-switch"])
        }
        RetryUnavailableReason::Freeze => {
            Coverage::ShownBy(&["result-strip-retry-unavailable-freeze"])
        }
        RetryUnavailableReason::FreezeRollback => {
            Coverage::ShownBy(&["result-strip-retry-unavailable-freeze-rollback"])
        }
        RetryUnavailableReason::StatusRefresh => {
            Coverage::ShownBy(&["result-strip-retry-unavailable-status-refresh"])
        }
    }
}

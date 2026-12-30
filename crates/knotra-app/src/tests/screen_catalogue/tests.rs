//! RFC-084 §2/§6's "ordinary test": every name a coverage match gives is a real
//! catalogue entry, every entry builds, and no two entries share a name.
//! Fast — it calls each coverage function over one hand-built sample per
//! variant (not the catalogue's own `AppState`s), and renders nothing.

use super::coverage::Coverage;
use super::coverage::app_types::*;
use super::coverage::vcs_types::*;
use super::entries;
use crate::state::add_project_search::{SearchOutcome, SearchPhase, SearchState, SearchStopReason};
use crate::state::changelog::ChangelogPhase;
use crate::state::conflict_ops::{ConflictOutcome, ConflictPhase};
use crate::state::context::ContextPhase;
use crate::state::detail_panel::RecentCommitsPhase;
use crate::state::freezer::FreezerPhase;
use crate::state::layer::Layer;
use crate::state::sync::{SyncPhase, SyncResult};
use crate::state::topology::TopologyPhase;
use crate::state::workspace_mgr::WorkspaceNameError;
use crate::state::{AddProjectStep, LoadPhase, OperationLeaseId, RetryUnavailableReason, Screen};
use knotra_vcs::model::operation::{
    ContextSwitchResult, FreezeBlocker, FreezeOutcome, FreezeResult, FreezeValidation,
    ProjectOperationOutcome, ProjectOperationResult, RetryExclusionReason, SmartPullPlan,
    SmartPullSkipReason,
};
use knotra_vcs::{ChangelogDraft, ContextTarget, GitOperation, ProjectId, RecentCommits};

fn shown_names(coverages: Vec<Coverage>) -> Vec<&'static str> {
    coverages
        .into_iter()
        .flat_map(|c| match c {
            Coverage::ShownBy(names) => names.to_vec(),
            Coverage::Unreachable(reason) => {
                assert!(!reason.is_empty(), "an Unreachable arm must give a reason");
                Vec::new()
            }
        })
        .collect()
}

fn one_context_switch_result() -> ContextSwitchResult {
    let project_id = ProjectId::new();
    ContextSwitchResult {
        project_id: project_id.clone(),
        project_name: "svc".to_owned(),
        target: "release/v2".to_owned(),
        operation_result: ProjectOperationResult {
            project_id,
            project_name: None,
            outcome: ProjectOperationOutcome::Succeeded,
            success: true,
            skip_reason: None,
            commands_executed: Vec::new(),
            stdout: String::new(),
            stderr: String::new(),
            exit_code: Some(0),
            error_message: None,
        },
        recovery_hint: None,
    }
}

/// One label (`"Type::Variant"`) and its [`Coverage`], for one sample per
/// variant of every type [`coverage`] names — the one place this
/// catalogue's own "ordinary test" (below) and the drawing stage's
/// `index.md` builder both read from, so neither keeps a second,
/// independently-drifting list of samples.
pub(super) fn all_variant_coverages() -> Vec<(&'static str, Coverage)> {
    fn labelled<T>(
        labels: &[&'static str],
        samples: &[T],
        f: impl Fn(&T) -> Coverage,
    ) -> Vec<(&'static str, Coverage)> {
        assert_eq!(
            labels.len(),
            samples.len(),
            "a label is missing or extra for this sample list"
        );
        labels.iter().copied().zip(samples.iter().map(f)).collect()
    }

    let mut pairs: Vec<(&'static str, Coverage)> = Vec::new();

    pairs.extend(labelled(
        &["Screen::Dashboard", "Screen::History", "Screen::Settings"],
        &[Screen::Dashboard, Screen::History, Screen::Settings],
        screen_coverage,
    ));

    let layer_samples = [
        Layer::ShortcutsSheet,
        Layer::Palette,
        Layer::AddProject,
        Layer::WorkspaceCreate,
        Layer::WorkspaceRename,
        Layer::WorkspaceDelete,
        Layer::RemoveProject,
        Layer::WorkspaceMenu,
        Layer::GetLatest,
        Layer::SaveReleasePoint,
        Layer::GenerateNotes,
        Layer::ChangeWorkArea,
        Layer::Resolve(ProjectId::new()),
    ];
    pairs.extend(labelled(
        &[
            "Layer::ShortcutsSheet",
            "Layer::Palette",
            "Layer::AddProject",
            "Layer::WorkspaceCreate",
            "Layer::WorkspaceRename",
            "Layer::WorkspaceDelete",
            "Layer::RemoveProject",
            "Layer::WorkspaceMenu",
            "Layer::GetLatest",
            "Layer::SaveReleasePoint",
            "Layer::GenerateNotes",
            "Layer::ChangeWorkArea",
            "Layer::Resolve",
        ],
        &layer_samples,
        layer_coverage,
    ));

    let search_state = SearchState::new(std::path::PathBuf::from("/tmp/knotra-demo"), 0);
    let add_project_step_samples = [
        AddProjectStep::ChooseFolder,
        AddProjectStep::NameProject,
        AddProjectStep::Search(search_state),
    ];
    pairs.extend(labelled(
        &[
            "AddProjectStep::ChooseFolder",
            "AddProjectStep::NameProject",
            "AddProjectStep::Search",
        ],
        &add_project_step_samples,
        add_project_step_coverage,
    ));

    let search_phase_samples = [
        SearchPhase::Running { found_so_far: 0 },
        SearchPhase::Done(SearchOutcome::default()),
    ];
    pairs.extend(labelled(
        &["SearchPhase::Running", "SearchPhase::Done"],
        &search_phase_samples,
        search_phase_coverage,
    ));

    pairs.extend(labelled(
        &["SearchStopReason::Limit", "SearchStopReason::User"],
        &[SearchStopReason::Limit, SearchStopReason::User],
        search_stop_reason_coverage,
    ));

    let sync_phase_samples = [
        SyncPhase::Idle,
        SyncPhase::FetchRunning {
            operation_id: knotra_vcs::OperationId::new(),
            lease_id: OperationLeaseId(1),
            started_at: jiff::Timestamp::now(),
            total: 1,
            done: 0,
            completed: Vec::new(),
            operation_results: Vec::new(),
        },
        SyncPhase::Planning,
        SyncPhase::RetryPreparing,
        SyncPhase::RetryPreparationFailed,
        SyncPhase::AwaitingConfirm(SmartPullPlan {
            id: knotra_vcs::OperationId::new(),
            entries: Vec::new(),
        }),
        SyncPhase::PullRunning {
            plan: SmartPullPlan {
                id: knotra_vcs::OperationId::new(),
                entries: Vec::new(),
            },
            lease_id: OperationLeaseId(2),
            started_at: jiff::Timestamp::now(),
            completed: Vec::new(),
        },
        SyncPhase::Done(SyncResult {
            per_project: Vec::new(),
        }),
    ];
    pairs.extend(labelled(
        &[
            "SyncPhase::Idle",
            "SyncPhase::FetchRunning",
            "SyncPhase::Planning",
            "SyncPhase::RetryPreparing",
            "SyncPhase::RetryPreparationFailed",
            "SyncPhase::AwaitingConfirm",
            "SyncPhase::PullRunning",
            "SyncPhase::Done",
        ],
        &sync_phase_samples,
        sync_phase_coverage,
    ));

    let freezer_phase_samples = [
        FreezerPhase::Idle,
        FreezerPhase::Validating {
            lease_id: OperationLeaseId(3),
        },
        FreezerPhase::ValidationReady(FreezeValidation {
            freeze_name: "v1.0.0".to_owned(),
            entries: Vec::new(),
        }),
        FreezerPhase::Executing,
        FreezerPhase::Done(FreezeResult {
            freeze_name: "v1.0.0".to_owned(),
            project_results: Vec::new(),
            outcome: FreezeOutcome::Success,
        }),
    ];
    pairs.extend(labelled(
        &[
            "FreezerPhase::Idle",
            "FreezerPhase::Validating",
            "FreezerPhase::ValidationReady",
            "FreezerPhase::Executing",
            "FreezerPhase::Done",
        ],
        &freezer_phase_samples,
        freezer_phase_coverage,
    ));

    let context_phase_samples = [
        ContextPhase::Idle,
        ContextPhase::LoadingList(ProjectId::new()),
        ContextPhase::BrowsingList {
            project_id: ProjectId::new(),
            list: Default::default(),
            search: String::new(),
        },
        ContextPhase::ConfirmSwitch {
            project_id: ProjectId::new(),
            project_name: "svc".to_owned(),
            target: ContextTarget::GitLocalBranch {
                name: "main".to_owned(),
            },
            target_label: "main".to_owned(),
            is_dirty: false,
            disabled_reason_key: None,
        },
        ContextPhase::Switching {
            target_label: "main".to_owned(),
        },
        ContextPhase::Done(one_context_switch_result()),
    ];
    pairs.extend(labelled(
        &[
            "ContextPhase::Idle",
            "ContextPhase::LoadingList",
            "ContextPhase::BrowsingList",
            "ContextPhase::ConfirmSwitch",
            "ContextPhase::Switching",
            "ContextPhase::Done",
        ],
        &context_phase_samples,
        context_phase_coverage,
    ));

    let changelog_phase_samples = [
        ChangelogPhase::Idle,
        ChangelogPhase::Collecting,
        ChangelogPhase::Ready(ChangelogDraft {
            release_name: "v1.0.0".to_owned(),
            generated_at: jiff::Timestamp::now(),
            projects: Vec::new(),
        }),
    ];
    pairs.extend(labelled(
        &[
            "ChangelogPhase::Idle",
            "ChangelogPhase::Collecting",
            "ChangelogPhase::Ready",
        ],
        &changelog_phase_samples,
        changelog_phase_coverage,
    ));

    let recent_commits_project_id = ProjectId::new();
    let recent_commits_samples = [
        RecentCommitsPhase::Idle,
        RecentCommitsPhase::Loading(recent_commits_project_id.clone()),
        RecentCommitsPhase::Loaded {
            project_id: recent_commits_project_id.clone(),
            commits: RecentCommits {
                project_id: recent_commits_project_id,
                entries: Vec::new(),
                error: None,
            },
        },
    ];
    pairs.extend(labelled(
        &[
            "RecentCommitsPhase::Idle",
            "RecentCommitsPhase::Loading",
            "RecentCommitsPhase::Loaded",
        ],
        &recent_commits_samples,
        recent_commits_phase_coverage,
    ));

    let conflict_phase_samples = [
        ConflictPhase::Idle,
        ConflictPhase::Loading(ProjectId::new()),
        ConflictPhase::Browsing {
            project_id: ProjectId::new(),
            detail: knotra_vcs::ProjectConflictDetail {
                project_id: ProjectId::new(),
                project_name: "svc".to_owned(),
                conflicted_files: Vec::new(),
                read_error: None,
            },
        },
        ConflictPhase::ConfirmStop {
            project_id: ProjectId::new(),
            detail: knotra_vcs::ProjectConflictDetail {
                project_id: ProjectId::new(),
                project_name: "svc".to_owned(),
                conflicted_files: Vec::new(),
                read_error: None,
            },
        },
        ConflictPhase::Operating {
            project_id: ProjectId::new(),
            action: "Marking resolved".to_owned(),
        },
        ConflictPhase::Done {
            project_id: ProjectId::new(),
            outcome: ConflictOutcome::Stopped(GitOperation::Merge),
        },
    ];
    pairs.extend(labelled(
        &[
            "ConflictPhase::Idle",
            "ConflictPhase::Loading",
            "ConflictPhase::Browsing",
            "ConflictPhase::ConfirmStop",
            "ConflictPhase::Operating",
            "ConflictPhase::Done",
        ],
        &conflict_phase_samples,
        conflict_phase_coverage,
    ));

    let conflict_outcome_samples = [
        ConflictOutcome::Stopped(GitOperation::Merge),
        ConflictOutcome::Failed {
            message_key: "plain.resolve.failed",
            result: None,
        },
    ];
    pairs.extend(labelled(
        &["ConflictOutcome::Stopped", "ConflictOutcome::Failed"],
        &conflict_outcome_samples,
        conflict_outcome_coverage,
    ));

    pairs.extend(labelled(
        &[
            "LoadPhase::Startup",
            "LoadPhase::Refreshing",
            "LoadPhase::Ready",
        ],
        &[LoadPhase::Startup, LoadPhase::Refreshing, LoadPhase::Ready],
        load_phase_coverage,
    ));

    let topology_phase_samples = [
        TopologyPhase::Idle,
        TopologyPhase::Scanning,
        TopologyPhase::Ready(Default::default()),
    ];
    pairs.extend(labelled(
        &[
            "TopologyPhase::Idle",
            "TopologyPhase::Scanning",
            "TopologyPhase::Ready",
        ],
        &topology_phase_samples,
        topology_phase_coverage,
    ));

    pairs.extend(labelled(
        &["WorkspaceNameError::Empty", "WorkspaceNameError::Duplicate"],
        &[WorkspaceNameError::Empty, WorkspaceNameError::Duplicate],
        workspace_name_error_coverage,
    ));

    let retry_unavailable_samples = [
        RetryUnavailableReason::NoEligibleTargets,
        RetryUnavailableReason::ContextSwitch,
        RetryUnavailableReason::Freeze,
        RetryUnavailableReason::FreezeRollback,
        RetryUnavailableReason::StatusRefresh,
    ];
    pairs.extend(labelled(
        &[
            "RetryUnavailableReason::NoEligibleTargets",
            "RetryUnavailableReason::ContextSwitch",
            "RetryUnavailableReason::Freeze",
            "RetryUnavailableReason::FreezeRollback",
            "RetryUnavailableReason::StatusRefresh",
        ],
        &retry_unavailable_samples,
        retry_unavailable_reason_coverage,
    ));

    let project_operation_outcome_samples = [
        ProjectOperationOutcome::Succeeded,
        ProjectOperationOutcome::Failed,
        ProjectOperationOutcome::Skipped,
    ];
    pairs.extend(labelled(
        &[
            "ProjectOperationOutcome::Succeeded",
            "ProjectOperationOutcome::Failed",
            "ProjectOperationOutcome::Skipped",
        ],
        &project_operation_outcome_samples,
        project_operation_outcome_coverage,
    ));

    let retry_exclusion_reason_samples = [
        RetryExclusionReason::NotInActiveWorkspace,
        RetryExclusionReason::ProjectPathMissing,
        RetryExclusionReason::UnsupportedRepository,
        RetryExclusionReason::StatusUnavailable,
    ];
    pairs.extend(labelled(
        &[
            "RetryExclusionReason::NotInActiveWorkspace",
            "RetryExclusionReason::ProjectPathMissing",
            "RetryExclusionReason::UnsupportedRepository",
            "RetryExclusionReason::StatusUnavailable",
        ],
        &retry_exclusion_reason_samples,
        retry_exclusion_reason_coverage,
    ));

    let smart_pull_skip_reason_samples = [
        SmartPullSkipReason::Deselected,
        SmartPullSkipReason::NoUpstream,
        SmartPullSkipReason::Conflict,
        SmartPullSkipReason::MissingStatus,
        SmartPullSkipReason::ProjectNotFound,
    ];
    pairs.extend(labelled(
        &[
            "SmartPullSkipReason::Deselected",
            "SmartPullSkipReason::NoUpstream",
            "SmartPullSkipReason::Conflict",
            "SmartPullSkipReason::MissingStatus",
            "SmartPullSkipReason::ProjectNotFound",
        ],
        &smart_pull_skip_reason_samples,
        smart_pull_skip_reason_coverage,
    ));

    let freeze_blocker_samples = [
        FreezeBlocker::UnresolvedConflict,
        FreezeBlocker::ReadyToFinish,
        FreezeBlocker::UncommittedChanges,
        FreezeBlocker::NameInUse,
        FreezeBlocker::Unreadable {
            reason: "could not open repository".to_owned(),
        },
    ];
    pairs.extend(labelled(
        &[
            "FreezeBlocker::UnresolvedConflict",
            "FreezeBlocker::ReadyToFinish",
            "FreezeBlocker::UncommittedChanges",
            "FreezeBlocker::NameInUse",
            "FreezeBlocker::Unreadable",
        ],
        &freeze_blocker_samples,
        freeze_blocker_coverage,
    ));

    let freeze_outcome_samples = [
        FreezeOutcome::Success,
        FreezeOutcome::RolledBack,
        FreezeOutcome::RollbackFailed,
        FreezeOutcome::NothingDone,
    ];
    pairs.extend(labelled(
        &[
            "FreezeOutcome::Success",
            "FreezeOutcome::RolledBack",
            "FreezeOutcome::RollbackFailed",
            "FreezeOutcome::NothingDone",
        ],
        &freeze_outcome_samples,
        freeze_outcome_coverage,
    ));

    pairs
}

/// Every name a coverage match gives, over one sample per variant.
fn all_coverage_names() -> Vec<&'static str> {
    shown_names(
        all_variant_coverages()
            .into_iter()
            .map(|(_, coverage)| coverage)
            .collect(),
    )
}

#[test]
fn every_coverage_name_is_a_real_catalogue_entry() {
    let entry_names: Vec<String> = entries().into_iter().map(|e| e.name).collect();
    let missing: Vec<&str> = all_coverage_names()
        .into_iter()
        .filter(|name| !entry_names.iter().any(|e| e == name))
        .collect();
    assert!(
        missing.is_empty(),
        "a coverage match names an entry that does not exist in entries(): {missing:?}"
    );
}

#[test]
fn every_catalogue_entry_builds() {
    for entry in entries() {
        let _ = (entry.build)();
    }
}

/// Every entry [`super::coverage::hand_listed`]'s two tables name (not
/// compiler-checked, since `GitOperation`/`RecoverySituation` are
/// `#[non_exhaustive]` outside `knotra-vcs`) is a real catalogue entry —
/// the one thing a person-kept list can still be machine-checked for.
#[test]
fn every_hand_listed_entry_name_is_a_real_catalogue_entry() {
    use super::coverage::hand_listed::{GIT_OPERATION_TABLE, RECOVERY_SITUATION_TABLE};

    let entry_names: Vec<String> = entries().into_iter().map(|e| e.name).collect();
    for (variant, name) in GIT_OPERATION_TABLE {
        assert!(
            entry_names.iter().any(|e| e == name),
            "GIT_OPERATION_TABLE names {name:?} for {variant}, which is not a real entry"
        );
    }
    for (variant, name) in RECOVERY_SITUATION_TABLE {
        if let Some(name) = name {
            assert!(
                entry_names.iter().any(|e| e == name),
                "RECOVERY_SITUATION_TABLE names {name:?} for {variant}, which is not a real entry"
            );
        }
    }
}

#[test]
fn no_two_catalogue_entries_share_a_name() {
    let names: Vec<String> = entries().into_iter().map(|e| e.name).collect();
    let mut seen = std::collections::HashSet::new();
    let duplicates: Vec<&String> = names.iter().filter(|n| !seen.insert(n.as_str())).collect();
    assert!(
        duplicates.is_empty(),
        "two catalogue entries share a name: {duplicates:?}"
    );
}

/// RFC-084 Amendment A1 §1's own proof: a few entries write a sentence
/// into their own state by hand (`state.t(key)`, or a plain literal, at
/// build time) instead of leaving the key for the view to translate
/// later. Built under the Japanese locale, each must show the Japanese
/// catalog text for its own key, not whatever its build happened to use.
/// Before this amendment's fix (locale set only after `(entry.build)()`
/// already ran), every one of these showed the English text instead --
/// this test failed with, e.g., `resolve-operating shows "Marking
/// resolved" -- the English text for "plain.resolve.marking"
/// ("ファイルを完了としてマーク中…"), not the Japanese`.
#[test]
fn a_hand_baked_text_takes_its_own_locale_from_when_the_state_was_built() {
    use knotra_ui::i18n::{Catalog, Locale};

    let catalog_en = Catalog::for_locale(Locale::En);
    let catalog_ja = Catalog::for_locale(Locale::Ja);

    type Reader = fn(&crate::state::AppState) -> String;
    let checks: Vec<(&str, &str, Reader)> = vec![
        (
            "resolve-operating",
            "plain.resolve.marking",
            |state| match &state.conflict_ops.phase {
                crate::state::conflict_ops::ConflictPhase::Operating { action, .. } => {
                    action.clone()
                }
                other => panic!("resolve-operating built {other:?}, not Operating"),
            },
        ),
        (
            "workspace-create-error-empty",
            "workspace.error.empty_name",
            |state| {
                state
                    .workspace_mgr
                    .create_dialog
                    .as_ref()
                    .and_then(|d| d.error.clone())
                    .expect("workspace-create-error-empty has an error message")
            },
        ),
        (
            "workspace-create-error-duplicate",
            "workspace.error.duplicate_name",
            |state| {
                state
                    .workspace_mgr
                    .create_dialog
                    .as_ref()
                    .and_then(|d| d.error.clone())
                    .expect("workspace-create-error-duplicate has an error message")
            },
        ),
        (
            "workspace-rename-error-empty",
            "workspace.error.empty_name",
            |state| {
                state
                    .workspace_mgr
                    .rename_dialog
                    .as_ref()
                    .and_then(|d| d.error.clone())
                    .expect("workspace-rename-error-empty has an error message")
            },
        ),
        (
            "workspace-rename-error-duplicate",
            "workspace.error.duplicate_name",
            |state| {
                state
                    .workspace_mgr
                    .rename_dialog
                    .as_ref()
                    .and_then(|d| d.error.clone())
                    .expect("workspace-rename-error-duplicate has an error message")
            },
        ),
        (
            "palette-highlighted",
            "palette.action.open_settings",
            |state| {
                state
                    .palette
                    .results
                    .get(
                        state
                            .palette
                            .highlighted
                            .expect("palette-highlighted has a highlighted row"),
                    )
                    .map(|e| e.label.clone())
                    .expect("palette-highlighted has a highlighted row")
            },
        ),
    ];

    for (entry_name, key, read) in checks {
        let entry = entries()
            .into_iter()
            .find(|e| e.name == entry_name)
            .unwrap_or_else(|| panic!("no catalogue entry named {entry_name:?}"));
        let state = crate::tests::with_test_locale(Locale::Ja, || (entry.build)());
        let got = read(&state);
        let english = catalog_en.t(key);
        let japanese = catalog_ja.t(key);
        assert_ne!(
            english, japanese,
            "{key:?} has the same text in both locales -- this check cannot tell them apart"
        );
        assert_eq!(
            got, japanese,
            "{entry_name} shows {got:?} -- the English text for {key:?} ({english:?}), not the \
             Japanese ({japanese:?})"
        );
    }
}

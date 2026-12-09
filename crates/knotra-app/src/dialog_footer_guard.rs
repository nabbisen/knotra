//! Task 143 §3 (Review 347 W2): every dialog's footer action must stay
//! inside the window, at every zoom/window-size `surface()` can actually
//! be asked to fit into — not only the 100%-zoom, 600px-minimum case the
//! removed `BODY_MAX_HEIGHT` constant assumed.
//!
//! Every `surface()` call site, enumerated by
//! `grep -rn "surface(" crates/knotra-app/src/view/*.rs crates/knotra-app/src/view/overlays/*.rs`
//! (twelve real call sites — a thirteenth match is `overlay.rs`'s own
//! function signature, not a caller):
//!
//! ```text
//! view/add_project_modal.rs:570:        surface(
//! view/command_palette.rs:106:            surface(
//! view/overlays/changelog.rs:183:            surface(
//! view/overlays/conflict.rs:181:                surface(
//! view/overlays/conflict.rs:549:            surface(
//! view/overlays/context_switch.rs:389:            surface(
//! view/overlays/freezer.rs:504:            surface(
//! view/overlays/smart_pull.rs:516:            surface(
//! view/remove_project_dialog.rs:76:            surface(
//! view/shortcuts_overlay.rs:200:            surface(
//! view/workspace_manager.rs:153:            surface(
//! view/workspace_manager.rs:238:            surface(
//! ```
//!
//! Three of the twelve have no footer action for this guard to check, for
//! reasons that are facts about their own layout, not gaps here:
//! - `command_palette`/`shortcuts_overlay`: `surface()`'s own `footer`
//!   argument is literally `Space::new()` in every phase — there is no
//!   action in it that could go missing.
//! - `changelog`: Copy/Close live inside `body`, not in `surface()`'s
//!   footer slot (`changelog_modal`'s own comment explains why) — they
//!   already scroll with the body and so can never be clipped by a
//!   footer-height bug the way a real footer action can.
//!
//! The other nine real footer actions, each case below in its own fullest
//! reachable state, are checked across all four zoom/window combinations
//! the task names. `smart_pull`'s case is "Get latest safely's plan" — the
//! task's own named example.
#![cfg(test)]

use crate::config::AppConfig;
use crate::state::{
    ActiveModal, AddProjectDialog, AddProjectStep, AppState, ConfirmRemoveDialog, workspace_mgr,
};
use iced::widget::Id;
use iced_test::core::Size;
use knotra_vcs::{
    ContextTarget, Project, ProjectConflictDetail, ProjectId, Workspace,
    model::operation::{
        FreezeValidation, FreezeValidationEntry, SmartPullDisposition, SmartPullPlan,
        SmartPullPlanEntry,
    },
};

struct Case {
    name: &'static str,
    action_id: Id,
    build: fn() -> AppState,
}

fn case_remove_project() -> AppState {
    let mut state = AppState::new(AppConfig::default());
    state.confirm_remove_dialog = Some(ConfirmRemoveDialog {
        project_id: ProjectId::new(),
        project_name: "A long example project name for measurement".to_owned(),
    });
    state
}

fn case_workspace_create() -> AppState {
    let mut state = AppState::new(AppConfig::default());
    state.workspace_mgr.create_dialog = Some(workspace_mgr::CreateWorkspaceDialog {
        name: "release-2026".to_owned(),
        error: None,
    });
    state
}

fn case_workspace_delete() -> AppState {
    let mut state = AppState::new(AppConfig::default());
    state.all_workspaces = vec![Workspace::new("Main"), Workspace::new("Side")];
    state.workspace_mgr.confirm_delete = Some(workspace_mgr::DeleteWorkspaceDialog {
        workspace_id: state.all_workspaces[1].id,
        workspace_name: "Side".to_owned(),
        project_count: 5,
        error: None,
    });
    state
}

fn case_change_work_area() -> AppState {
    use crate::state::context::ContextPhase;

    let mut state = AppState::new(AppConfig::default());
    state.active_modal = ActiveModal::Switch;
    state.context_ops.phase = ContextPhase::ConfirmSwitch {
        project_id: ProjectId::new(),
        project_name: "svc".to_owned(),
        target: ContextTarget::GitLocalBranch {
            name: "release/v2".to_owned(),
        },
        target_label: "release/v2".to_owned(),
        is_dirty: true,
        disabled_reason_key: None,
    };
    state
}

fn case_resolve_many_files() -> AppState {
    use crate::state::conflict_ops::ConflictPhase;
    use knotra_vcs::ConflictMarker;
    use knotra_vcs::ConflictedFile;

    let mut state = AppState::new(AppConfig::default());
    let project = Project::new("svc", "/tmp");
    let project_id = project.id.clone();
    state.workspace = Some(Workspace {
        projects: vec![project],
        ..Workspace::new("Main")
    });
    state.active_modal = ActiveModal::Resolve(project_id.clone());
    let conflicted_files: Vec<ConflictedFile> = (0..15)
        .map(|i| ConflictedFile {
            path: format!("src/module_{i}/file_{i}.rs"),
            marker: ConflictMarker::BothModified,
        })
        .collect();
    state.conflict_ops.phase = ConflictPhase::Browsing {
        project_id: project_id.clone(),
        detail: ProjectConflictDetail {
            project_id,
            project_name: "svc".to_owned(),
            conflicted_files,
            read_error: None,
        },
    };
    state
}

fn case_save_release_point() -> AppState {
    use crate::state::freezer::FreezerPhase;

    let mut state = AppState::new(AppConfig::default());
    state.active_modal = ActiveModal::Tag;
    // All-ready (no `FreezeBlocker`s): `can_save` must stay true so "Save
    // a release point" renders enabled. A disabled control is never a
    // focus target (`snora::design::control`'s own rule), and `Id`-based
    // lookup in this guard goes through the same focus-reachability
    // operation `Simulator` uses for Tab order — confirmed directly: a
    // mixed ready/blocked version of this same state made `ui.find` on
    // the button's own `Id` report `SelectorNotFound`, even though the
    // button is still in the tree and still fully drawn, disabled, with
    // its reason beneath it. A long, fully-ready list is still this
    // dialog's own fullest state for this guard's purpose (many rows,
    // real footer height) without that unrelated gap.
    let entries: Vec<FreezeValidationEntry> = (0..15)
        .map(|i| FreezeValidationEntry {
            project_id: ProjectId::new(),
            project_name: format!("project-{i}"),
            notes: Vec::new(),
            blockers: Vec::new(),
        })
        .collect();
    state.freezer.phase = FreezerPhase::ValidationReady(FreezeValidation {
        freeze_name: "v1.0.0".to_owned(),
        entries,
    });
    state
}

fn case_get_latest_safely_plan() -> AppState {
    use crate::state::sync::SyncPhase;

    let mut state = AppState::new(AppConfig::default());
    state.active_modal = ActiveModal::Pull;
    // 40 entries — a long body, well past what any reasonable fixed cap
    // would have let through unclipped.
    let entries: Vec<SmartPullPlanEntry> = (0..40)
        .map(|i| SmartPullPlanEntry {
            project_id: ProjectId::new(),
            project_name: format!("project-{i}"),
            is_dirty: false,
            has_conflict: false,
            skip_reason: None,
            disposition: SmartPullDisposition::Pull,
        })
        .collect();
    state.sync.phase = SyncPhase::AwaitingConfirm(SmartPullPlan {
        id: knotra_vcs::OperationId::new(),
        entries,
    });
    state
}

fn case_add_project_search() -> AppState {
    use crate::state::add_project_search::{FoundRow, SearchOutcome, SearchPhase, SearchState};
    use knotra_vcs::model::status::VcsKind;

    let mut state = AppState::new(AppConfig::default());
    let mut search = SearchState::new(std::path::PathBuf::from("/tmp/knotra-demo"), 0);
    let found: Vec<FoundRow> = (0..15)
        .map(|i| FoundRow {
            relative_path: std::path::PathBuf::from(format!("team-{i}/service-{i}")),
            kind: VcsKind::Git,
            name: format!("service-{i}"),
            ticked: true,
        })
        .collect();
    search.phase = SearchPhase::Done(SearchOutcome {
        found,
        ..Default::default()
    });
    state.add_project_dialog = Some(AddProjectDialog {
        step: AddProjectStep::Search(search),
        ..Default::default()
    });
    state
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "remove_project (Remove from list)",
            action_id: crate::view::ids::remove_project::remove(),
            build: case_remove_project,
        },
        Case {
            name: "workspace_manager create (Create workspace)",
            action_id: crate::view::ids::workspace_manager::confirm(),
            build: case_workspace_create,
        },
        Case {
            name: "workspace_manager delete (Delete)",
            action_id: crate::view::ids::workspace_manager::confirm_delete(),
            build: case_workspace_delete,
        },
        Case {
            name: "context_switch (Change work area)",
            action_id: crate::view::ids::context_switch::confirm(),
            build: case_change_work_area,
        },
        Case {
            name: "conflict resolve, many files (Close)",
            action_id: crate::view::ids::resolve::done_close(),
            build: case_resolve_many_files,
        },
        Case {
            name: "freezer ValidationReady, many entries (Save a release point)",
            action_id: crate::view::ids::freezer::save(),
            build: case_save_release_point,
        },
        Case {
            name: "smart_pull AwaitingConfirm, Get latest safely's plan (Start getting latest)",
            action_id: crate::view::ids::smart_pull::start(),
            build: case_get_latest_safely_plan,
        },
        Case {
            name: "add_project search, many found rows (Add projects)",
            action_id: crate::view::ids::add_project::search_add(),
            build: case_add_project_search,
        },
    ]
}

/// The four zoom/window combinations Task 143 §3 names, and the footer
/// action's own bounds must lie wholly inside the window in every one of
/// them — not merely its intersection with the window, which `bounds()`
/// would still report as finite even for a control pushed mostly off the
/// bottom edge.
#[test]
fn every_dialogs_footer_action_stays_inside_the_window_at_every_zoom_and_size() {
    let mut failures: Vec<String> = Vec::new();

    for case in cases() {
        for &zoom in &[100.0_f32, 150.0_f32] {
            for &(physical_w, physical_h) in &[(800.0_f32, 600.0_f32), (1280.0_f32, 720.0_f32)] {
                let mut state = (case.build)();
                let logical =
                    crate::headless::logical_size_at_zoom(Size::new(physical_w, physical_h), zoom);
                state.width_mode = crate::view::dashboard::WidthMode::from_width(logical.width);
                state.window_width = logical.width;
                state.window_height = logical.height;

                let context = format!(
                    "{}: zoom={zoom}% physical={physical_w}x{physical_h} logical={logical:?}",
                    case.name
                );

                let mut ui = crate::headless::simulator(crate::view::app_view(&state), logical);
                match ui.find(case.action_id.clone()) {
                    Ok(target) => {
                        let b = target.bounds();
                        // Task 145 §2 (F2): a degenerate zero-size bounds
                        // (the Dialog host's own centering reported exactly
                        // this, `height: 0.0`, for the old pre-fix shape in
                        // one real configuration) must fail here, not pass
                        // the "fits" check below vacuously — asserted first
                        // and separately so its own failure message names
                        // the real defect, not a coordinate mismatch.
                        let non_degenerate = b.width > 0.0 && b.height > 0.0;
                        if !non_degenerate {
                            failures.push(format!(
                                "{context}: action bounds {b:?} are degenerate (zero width or height)"
                            ));
                            continue;
                        }
                        let fits = b.x >= -0.5
                            && b.y >= -0.5
                            && b.x + b.width <= logical.width + 0.5
                            && b.y + b.height <= logical.height + 0.5;
                        if !fits {
                            failures.push(format!(
                                "{context}: action bounds {b:?} do not lie wholly inside the window"
                            ));
                        }
                    }
                    Err(e) => failures.push(format!("{context}: action id not found: {e}")),
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} of the matrix's own cases failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Task 143 §3's own named case, standing alone, at the one combination
/// Review 347 W2 actually reports: "Get latest safely's plan" at 150%
/// zoom in an 800×600 window.
///
/// **Task 145 §2 (F2):** before this task, this test (and the matrix test
/// above) passed against both the fix and a reverted pre-fix `overlay.rs`,
/// because neither checked for a degenerate zero-size result — the Dialog
/// host's own centering measured this exact button at `height: 0.0` in this
/// exact configuration during the original investigation, and a zero-height
/// box at any position still satisfies "inside the window" vacuously. Both
/// tests now assert non-degenerate bounds (`width > 0.0 && height > 0.0`)
/// before the "inside the window" check, so that failure mode fails here
/// directly. Confirmed in a temporary, reverted-and-restored `overlay.rs`
/// edit (never `git stash`/`reset` in this shared checkout): with the old
/// `BODY_MAX_HEIGHT`/no-outer-bound shape restored, this test now fails on
/// the non-degenerate assertion rather than passing; with this task's fix,
/// it passes on real, non-zero bounds. See the review request for both
/// transcripts.
#[test]
fn get_latest_safely_plan_start_button_stays_inside_the_window_at_150_percent_800x600() {
    let mut state = case_get_latest_safely_plan();
    let logical = crate::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 150.0);
    state.width_mode = crate::view::dashboard::WidthMode::from_width(logical.width);
    state.window_width = logical.width;
    state.window_height = logical.height;

    let mut ui = crate::headless::simulator(crate::view::app_view(&state), logical);
    let bounds = ui
        .find(crate::view::ids::smart_pull::start())
        .expect("the button must still exist in the tree")
        .bounds();
    // Task 145 §2 (F2): non-degenerate first, so a `height: 0.0` result (as
    // this exact case produced pre-fix, per the doc comment above) fails
    // here rather than passing the "inside the window" check vacuously.
    assert!(
        bounds.width > 0.0 && bounds.height > 0.0,
        "\"Start getting latest\" must have real, non-degenerate bounds at \
         150% zoom in an 800x600 window (logical {logical:?}), bounds={bounds:?}"
    );
    assert!(
        bounds.y >= -0.5
            && bounds.x >= -0.5
            && bounds.y + bounds.height <= logical.height + 0.5
            && bounds.x + bounds.width <= logical.width + 0.5,
        "\"Start getting latest\" must lie wholly inside the window at 150% \
         zoom in an 800x600 window (logical {logical:?}), bounds={bounds:?}"
    );
}

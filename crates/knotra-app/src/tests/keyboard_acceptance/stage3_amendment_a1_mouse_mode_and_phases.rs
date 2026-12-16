use super::{Rig, SIZE, drive, focused_id, key};
use crate::config::AppConfig;
use crate::message::{
    BackgroundMessage, Message, PaletteMessage, ShortcutMessage, SyncMessage, WorkspaceMessage,
};
use crate::state::conflict_ops::ConflictPhase;
use crate::state::context::ContextPhase;
use crate::state::freezer::FreezerPhase;
use crate::state::layer::{Layer, WindowFocusMode};
use crate::state::{AppState, OperationOwner};
use crate::view::ids;
use iced::keyboard::key::Named;
use knotra_vcs::model::operation::{FreezeValidation, FreezeValidationEntry};
use knotra_vcs::model::status::{RemoteStatus, RepositoryIdentity, VcsKind, WorkingTreeStatus};
use knotra_vcs::{Project, ProjectId, ProjectStatus, Workspace, WorkspaceStatus};

fn tab_to(rig: &mut Rig, state: &mut AppState, target: &iced::widget::Id) -> bool {
    for _ in 0..40 {
        drive(rig, state, Message::Shortcut(ShortcutMessage::FocusNext));
        if focused_id(rig, state) == Some(target.clone()) {
            return true;
        }
    }
    false
}

fn last_message(rig: &Rig) -> Message {
    rig.messages()
        .last()
        .cloned()
        .expect("the key press must have published a message")
}

fn one_clean_project_selected() -> (AppState, ProjectId) {
    let mut state = AppState::new(AppConfig::default());
    let project = Project::new("Alpha", "/tmp");
    let id = project.id.clone();
    state.workspace = Some(Workspace {
        projects: vec![project],
        ..Workspace::new("Main")
    });
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![ProjectStatus {
            project_id: id.clone(),
            identity: RepositoryIdentity {
                path: "/tmp".into(),
                vcs_kind: VcsKind::Git,
            },
            context: None,
            remote: RemoteStatus {
                upstream: Some("origin/main".to_owned()),
                ..RemoteStatus::default()
            },
            working_tree: WorkingTreeStatus::default(),
            conflict: Default::default(),
            refreshed_at: jiff::Timestamp::now(),
            read_error: None,
        }],
        last_refresh: None,
    });
    state.selection_mode = true;
    state.selection.select_all(std::slice::from_ref(&id));
    state.load_phase = crate::state::LoadPhase::Ready;
    // The one project is clean, so its section is `AllSet` —
    // collapsed by default (`AppConfig::default`), which excludes it
    // from `visible_project_ids`/`selection_summary` entirely (its
    // *section* being collapsed, not the project itself, per
    // `dashboard.rs::build_dashboard_display`'s own `ordered_
    // selectable_ids` filter). Expanded here so "Get latest safely"
    // is a real, enabled Tab stop/palette result, same as a reader
    // who has looked at that section would see.
    state.config.dashboard_all_set_collapsed = false;
    (state, id)
}

/// §4 rows 1-2. No dirty projects, so `AwaitingConfirm`'s own entry
/// (Cancel) is a real, reachable Tab stop — unlike a dirty project's
/// own already-selected disposition toggle (see
/// `stage3_focus_follows_id_in_windows::entry_is_the_already_
/// selected_and_so_unreachable_disposition_toggle`'s own finding).
///
/// **This is the F2 regression test**: row 1's own final assertion
/// (nothing focused after Planning → the plan, in Mouse mode) is
/// exactly Review 302 F2's own bug — a click-opened window's later
/// phase change wrongly getting a ring.
#[test]
fn get_latest_safely_by_click_then_tab_then_a_later_phase_change() {
    let (mut state, id) = one_clean_project_selected();
    let mut rig = Rig::new(SIZE);

    // Opened by a click: nothing tabbed to first (RFC-121).
    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::BulkPullRequested),
    );
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Mouse),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );
    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest)
    );

    // Row 1: Planning → the plan, in Mouse mode — nothing focused, no ring.
    assert_eq!(
        focused_id(&mut rig, &state),
        None,
        "a phase change in Mouse mode must never focus anything (Review 302 F2)"
    );

    // Row 2, first half: the reader's first Tab inside the window
    // flips Mouse → Keyboard (`app.rs::handle_shortcut`) and moves
    // real focus to the window's own first control — the header's
    // Close (`overlay::surface`'s own header is pushed before the
    // body/footer, so it is always first).
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::smart_pull::close()),
        "Tab, now in Keyboard mode, must reach the window's own first control"
    );

    // Row 2, second half: a later phase change, now in Keyboard mode,
    // must focus the new phase's own entry. `AwaitingConfirm` →
    // `RetryPreparationFailed`, driven through the real message
    // `smart_pull_retry_status_ready`'s own stale-request guard
    // answers with (a mismatched `lease_id` against the `retry_
    // preparation` set up by hand below — `PullRunning`'s own real
    // completion path would do just as well, but *always* chains a
    // real workspace-status refresh, `Task::perform`ing a real VCS
    // subprocess this harness cannot run; this path returns `Task::
    // none()`, so it is driven exactly as the real app would produce
    // it, start to finish, with nothing bypassed).
    //
    // First, Tab on to the plan's own Cancel — unlike Close (part of
    // every phase's own header, `overlay::surface`'s own unconditional
    // layer), `AwaitingConfirm`'s own footer Cancel has no id at all in
    // `RetryPreparationFailed`'s own, differently-shaped footer, so
    // real focus is genuinely lost by the transition below, not merely
    // left on a control that happens to survive it — the actual case
    // `settle_layer_focus`'s own "nothing really focused" check exists
    // for.
    assert!(tab_to(&mut rig, &mut state, &ids::smart_pull::cancel()));

    let workspace_id = state.workspace.as_ref().unwrap().id;
    let lease_id = crate::state::OperationLeaseId(777);
    let request_id = crate::state::sync::RetryPreparationId(1);
    state.sync.retry_preparation = Some(crate::state::sync::SmartPullRetryPreparation {
        id: request_id,
        workspace_id,
        source_operation_id: knotra_vcs::OperationId::new(),
        lease_id,
        eligible_ids: vec![id],
        exclusions: Vec::new(),
    });
    drive(
        &mut rig,
        &mut state,
        Message::Background(BackgroundMessage::SmartPullRetryStatusReady {
            // `request_id`/`workspace_id`/`lease_id` all match the
            // `retry_preparation` set up above — past the handler's own
            // first, stale-request guard — but the phase itself is
            // `AwaitingConfirm`, not the `RetryPreparing` this
            // completion is only ever real for, so its own *second*
            // guard (now reached) is what actually lands on
            // `RetryPreparationFailed`.
            request_id,
            workspace_id,
            lease_id,
            statuses: Vec::new(),
        }),
    );
    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest),
        "sanity: the window must still be open"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::smart_pull::retry_failed_close()),
        "a later phase change, in Keyboard mode, must focus the new phase's own entry"
    );
}

/// §4 row 3: opened by Enter on the selection bar's own "Get latest
/// safely" — real prior focus, so Amendment A1 resolves Keyboard
/// mode, and the plan's own entry (Cancel, no dirty projects) is
/// focused the moment Planning becomes the plan.
#[test]
fn get_latest_safely_by_enter_focuses_the_plans_entry() {
    let (mut state, _id) = one_clean_project_selected();
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(&mut rig, &mut state, &ids::selection_bar::pull()));
    key(&mut rig, &state, Named::Enter);
    let opened = last_message(&rig);
    assert!(matches!(
        opened,
        Message::Sync(SyncMessage::BulkPullRequested)
    ));
    drive(&mut rig, &mut state, opened);
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest)
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::smart_pull::cancel()),
        "Planning → the plan, in Keyboard mode, must focus the plan's own entry"
    );
}

/// Amendment to the footers-and-reasons handoff (`rfcs/handoffs/033-
/// ui-ux-foundation-shell-and-overlay-contracts/footers-and-reasons-
/// amendment-a1-phase-change-focus.md`), §3's guard over the whole
/// class: every pair of phases a background result can move a window
/// between, enumerated by instrument (grep over `app/background/*.rs`
/// against each window's own `entry_id`), not a hand-typed list —
/// the exact commands and their output are pasted in this change's
/// own review request. "Get latest safely"'s own two testable pairs
/// not already covered by `get_latest_safely_by_click_then_tab_then_
/// a_later_phase_change`/`...a2_tests::tab_before_the_late_answer...`
/// (`AwaitingConfirm` → `RetryPreparationFailed`) or `get_latest_
/// safely_by_enter_focuses_the_plans_entry` (`Planning` →
/// `AwaitingConfirm`) follow.
///
/// **Two enumerated pairs are not tested by any real message here**,
/// confirmed unsafe by direct probe, not assumed: `FetchRunning` →
/// `Done` and `PullRunning` → `Done` (`smart_pull_project_completed`'s
/// own "done/got >= total/expected" branch) unconditionally chains
/// `shared::refresh_workspace_task`, which spawns one real
/// `tokio::spawn` per project (`VcsAdapter::read_workspace_status`) —
/// outside a real Tokio runtime, driving that through `drive()`
/// panics with "there is no reactor running" on the very first poll,
/// before this test ever reaches an assertion. The single-project
/// refresh every other pair's own completion handler chains
/// (`refresh_single_project_status_task`/`context_switch_done`'s own
/// inline `Task::perform`) has no such call and is safe, confirmed
/// the same way. This is a harness limit, not a defect in the fix:
/// production runs under a real runtime, where this task is ordinary.
#[test]
fn get_latest_retry_preparing_to_retry_preparation_failed_focuses_the_new_entry() {
    let (mut state, id) = one_clean_project_selected();
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::BulkPullRequested),
    );
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Mouse),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );
    // `RetryPreparing` has no entry (no controls) — the header's own
    // Close is the only thing on screen, and so the only "last
    // focusable control" Tab can reach.
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(focused_id(&mut rig, &state), Some(ids::smart_pull::close()));

    let workspace_id = state.workspace.as_ref().unwrap().id;
    let lease_id = crate::state::OperationLeaseId(901);
    let request_id = crate::state::sync::RetryPreparationId(1);
    let source_operation_id = knotra_vcs::OperationId::new();
    state.sync.phase = crate::state::sync::SyncPhase::RetryPreparing;
    // `source_matches` (the handler's own first guard) needs a real
    // `Completed` activity whose own `operation_id` agrees with the
    // preparation below — without this, the early, stale-request
    // guard fires regardless of the statuses this test cares about,
    // which would make the comment above it false.
    state.activity.latest = crate::state::LatestOpState::Completed {
        log: knotra_vcs::model::operation::OperationLog {
            result: knotra_vcs::model::operation::OperationResult {
                operation_id: source_operation_id,
                kind: knotra_vcs::model::operation::OperationKind::Fetch,
                started_at: jiff::Timestamp::now(),
                finished_at: jiff::Timestamp::now(),
                per_project: Vec::new(),
                rollback_attempted: false,
                rollback_succeeded: None,
            },
            recovery_hints: Vec::new(),
        },
        retry: crate::state::RetryAvailability::NotApplicable,
    };
    state.sync.retry_preparation = Some(crate::state::sync::SmartPullRetryPreparation {
        id: request_id,
        workspace_id,
        source_operation_id,
        lease_id,
        eligible_ids: vec![id.clone()],
        exclusions: Vec::new(),
    });
    // Every eligible project's own status failed to read — readable
    // is empty, so `smart_pull_retry_status_ready`'s own third guard
    // (not the stale-request one the already-passing tests exercise)
    // is what actually lands on `RetryPreparationFailed` here.
    drive(
        &mut rig,
        &mut state,
        Message::Background(BackgroundMessage::SmartPullRetryStatusReady {
            request_id,
            workspace_id,
            lease_id,
            statuses: vec![knotra_vcs::ProjectStatus {
                project_id: id,
                identity: RepositoryIdentity {
                    path: "/tmp".into(),
                    vcs_kind: VcsKind::Git,
                },
                context: None,
                remote: RemoteStatus::default(),
                working_tree: WorkingTreeStatus::default(),
                conflict: Default::default(),
                refreshed_at: jiff::Timestamp::now(),
                read_error: Some("boom".to_owned()),
            }],
        }),
    );

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest),
        "sanity: the window must still be open"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::smart_pull::retry_failed_close()),
        "every eligible status failing to read, in Keyboard mode, must focus \
         RetryPreparationFailed's own entry"
    );
}

#[test]
fn get_latest_retry_preparing_to_awaiting_confirm_focuses_the_new_entry() {
    let (mut state, id) = one_clean_project_selected();
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::BulkPullRequested),
    );
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Mouse),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(focused_id(&mut rig, &state), Some(ids::smart_pull::close()));

    let workspace_id = state.workspace.as_ref().unwrap().id;
    let lease_id = crate::state::OperationLeaseId(902);
    let request_id = crate::state::sync::RetryPreparationId(2);
    let source_operation_id = knotra_vcs::OperationId::new();
    state.sync.phase = crate::state::sync::SyncPhase::RetryPreparing;
    state.activity.latest = crate::state::LatestOpState::Completed {
        log: knotra_vcs::model::operation::OperationLog {
            result: knotra_vcs::model::operation::OperationResult {
                operation_id: source_operation_id,
                kind: knotra_vcs::model::operation::OperationKind::Fetch,
                started_at: jiff::Timestamp::now(),
                finished_at: jiff::Timestamp::now(),
                per_project: Vec::new(),
                rollback_attempted: false,
                rollback_succeeded: None,
            },
            recovery_hints: Vec::new(),
        },
        retry: crate::state::RetryAvailability::NotApplicable,
    };
    state.sync.retry_preparation = Some(crate::state::sync::SmartPullRetryPreparation {
        id: request_id,
        workspace_id,
        source_operation_id,
        lease_id,
        eligible_ids: vec![id.clone()],
        exclusions: Vec::new(),
    });
    // Every eligible project's status read cleanly — the happy path,
    // landing on `AwaitingConfirm` with a real plan.
    drive(
        &mut rig,
        &mut state,
        Message::Background(BackgroundMessage::SmartPullRetryStatusReady {
            request_id,
            workspace_id,
            lease_id,
            statuses: vec![knotra_vcs::ProjectStatus {
                project_id: id,
                identity: RepositoryIdentity {
                    path: "/tmp".into(),
                    vcs_kind: VcsKind::Git,
                },
                context: None,
                remote: RemoteStatus {
                    upstream: Some("origin/main".to_owned()),
                    ..RemoteStatus::default()
                },
                working_tree: WorkingTreeStatus::default(),
                conflict: Default::default(),
                refreshed_at: jiff::Timestamp::now(),
                read_error: None,
            }],
        }),
    );

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GetLatest),
        "sanity: the window must still be open"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::smart_pull::cancel()),
        "every eligible status reading cleanly, in Keyboard mode, must focus \
         AwaitingConfirm's own entry"
    );
}

/// §4 row 4: Save release point by Ctrl+T — a real shortcut, so
/// Keyboard mode is set synchronously (no `Task::then` involved at
/// all, confirmed already by `stage3_entry_by_shortcut::ctrl_t_opens_
/// freezer_and_focuses_the_name_field_synchronously`) — then Check
/// readiness → ready. `ValidateRequested`'s own real path
/// (`VcsAdapter::validate_freeze`) spawns real Tokio tasks this
/// harness has no reactor for, so the validation's own completion
/// message is driven directly instead — the same bypass `stage3_
/// entry_ids::freezer_entry_validation_ready_never_save` already
/// established for this exact phase, with a real lease acquired
/// first so the real handler (`freeze_validation_done`) accepts it
/// rather than discarding it as stale.
#[test]
fn save_release_point_by_ctrl_t_then_ready_focuses_the_ready_entry() {
    let mut state = AppState::new(AppConfig::default());
    state.workspace = Some(Workspace {
        projects: vec![Project::new("Alpha", "/tmp")],
        ..Workspace::new("Main")
    });
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::OpenFreezer),
    );
    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::SaveReleasePoint)
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::freezer::release_name()),
        "sanity: Ctrl+T must focus Idle's own entry synchronously"
    );

    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::FreezeValidation)
        .expect("sanity: the interlock must be free to acquire");
    state.freezer.phase = FreezerPhase::Validating { lease_id };
    let validation = FreezeValidation {
        freeze_name: "v1".to_owned(),
        entries: vec![FreezeValidationEntry {
            project_id: ProjectId::new(),
            project_name: "Alpha".to_owned(),
            notes: Vec::new(),
            blockers: Vec::new(),
        }],
    };
    drive(
        &mut rig,
        &mut state,
        Message::Background(BackgroundMessage::FreezeValidationDone {
            lease_id,
            validation,
        }),
    );

    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::freezer::cancel()),
        "Check readiness → ready, in Keyboard mode, must focus the ready phase's own entry"
    );
}

/// Phase-change-focus guard: `FreezerPhase::Executing` disables Close
/// too (RFC-033 §2's own non-cancellable-mutation rule) — nothing is
/// focusable at all while it runs, so there is no "last focusable
/// control" to tab to. Driving `FocusNext` still flips the mode and
/// settles real focus onto nothing (`app.rs`'s own unconditional
/// `window_focus_mode = Keyboard`), matching the degenerate case the
/// amendment's own rule names: "a phase with no controls leaves
/// focus nowhere until the next phase has one."
#[test]
fn save_release_point_executing_to_done_focuses_the_new_entry() {
    let mut state = AppState::new(AppConfig::default());
    state.workspace = Some(Workspace {
        projects: vec![Project::new("Alpha", "/tmp")],
        ..Workspace::new("Main")
    });
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::OpenFreezer),
    );
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::FreezeExecution)
        .expect("sanity: the interlock must be free to acquire");
    state.freezer.phase = FreezerPhase::Executing;
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        None,
        "sanity: Executing has nothing focusable, not even Close"
    );

    drive(
        &mut rig,
        &mut state,
        Message::Background(BackgroundMessage::FreezeExecutionDone {
            lease_id,
            result: knotra_vcs::model::operation::FreezeResult {
                freeze_name: "v1".to_owned(),
                project_results: Vec::new(),
                outcome: knotra_vcs::model::operation::FreezeOutcome::NothingDone,
            },
        }),
    );

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::SaveReleasePoint),
        "sanity: the window must still be open"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::freezer::done_close()),
        "Executing finishing, in Keyboard mode, must focus Done's own entry, even though \
         nothing was focused before"
    );
}

/// Phase-change-focus guard, conflict resolve panel: `Loading`'s own
/// entry is `resolve::close()` (the file-list fallback with no detail
/// yet) — real focus is settled there by Tab before the background
/// result arrives. `ConflictOpsMessage::ProjectSelected`'s own async
/// fetch (`VcsAdapter::list_conflicted_files`) is never run here —
/// `drive()` only executes a `Task`'s widget operations, silently
/// dropping any message-producing sub-task, so `Loading` is entered
/// directly, matching the state that handler itself would have left
/// behind the instant before its own fetch resolves.
#[test]
fn resolve_loading_to_browsing_with_files_focuses_the_new_entry() {
    let (mut state, id) = one_clean_project_selected();
    state.active_modal = crate::state::ActiveModal::Resolve(id.clone());
    state.conflict_ops.phase = ConflictPhase::Loading(id.clone());
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::resolve::close()),
        "sanity: Loading's own entry, via the no-detail-yet fallback, is Close"
    );

    drive(
        &mut rig,
        &mut state,
        Message::Background(BackgroundMessage::ConflictFilesLoaded {
            detail: knotra_vcs::model::conflict::ProjectConflictDetail {
                project_id: id.clone(),
                project_name: "Alpha".to_owned(),
                conflicted_files: vec![knotra_vcs::model::conflict::ConflictedFile {
                    path: "src/lib.rs".to_owned(),
                    marker: knotra_vcs::model::conflict::ConflictMarker::BothModified,
                }],
                read_error: None,
            },
            operations: Vec::new(),
        }),
    );

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::Resolve(id)),
        "sanity: the panel must still be open"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::resolve::mark_done(0)),
        "the files loading, in Keyboard mode, must focus Browsing's own entry \
         (no editor/merge tool configured, Git — the first file's own Mark done)"
    );
}

/// Phase-change-focus guard, conflict resolve panel: `Operating` has
/// no entry (RFC-067 R5: nothing is focusable while a mutation runs,
/// not even Close) — a successful Mark done with no stop lands back
/// on `Browsing`, a real, distinct entry.
#[test]
fn resolve_operating_to_browsing_focuses_the_new_entry() {
    let (mut state, id) = one_clean_project_selected();
    state.active_modal = crate::state::ActiveModal::Resolve(id.clone());
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::ConflictMutation)
        .expect("sanity: the interlock must be free to acquire");
    state.conflict_ops.phase = ConflictPhase::Operating {
        project_id: id.clone(),
        action: "Marking resolved".to_owned(),
    };
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        None,
        "sanity: Operating has nothing focusable, not even Close"
    );

    drive(
        &mut rig,
        &mut state,
        Message::Background(BackgroundMessage::ConflictOperationCompleted {
            lease_id,
            result: Box::new(knotra_vcs::model::operation::ProjectOperationResult {
                project_id: id.clone(),
                project_name: Some("Alpha".to_owned()),
                outcome: knotra_vcs::model::operation::ProjectOperationOutcome::Succeeded,
                success: true,
                skip_reason: None,
                commands_executed: Vec::new(),
                stdout: String::new(),
                stderr: String::new(),
                exit_code: Some(0),
                error_message: None,
            }),
            detail: knotra_vcs::model::conflict::ProjectConflictDetail {
                project_id: id.clone(),
                project_name: "Alpha".to_owned(),
                conflicted_files: vec![knotra_vcs::model::conflict::ConflictedFile {
                    path: "src/lib.rs".to_owned(),
                    marker: knotra_vcs::model::conflict::ConflictMarker::BothModified,
                }],
                read_error: None,
            },
            operations: Vec::new(),
            stopped_operation: None,
        }),
    );

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::Resolve(id)),
        "sanity: the panel must still be open"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::resolve::mark_done(0)),
        "a successful mutation with no stop, in Keyboard mode, must focus Browsing's \
         own entry, even though nothing was focused before"
    );
}

/// Phase-change-focus guard, conflict resolve panel: a failed
/// mutation lands on `Done` regardless of what was being attempted —
/// also a transition out of `Operating`'s own no-entry phase.
#[test]
fn resolve_operating_to_done_focuses_the_new_entry() {
    let (mut state, id) = one_clean_project_selected();
    state.active_modal = crate::state::ActiveModal::Resolve(id.clone());
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::ConflictMutation)
        .expect("sanity: the interlock must be free to acquire");
    state.conflict_ops.phase = ConflictPhase::Operating {
        project_id: id.clone(),
        action: "Marking resolved".to_owned(),
    };
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(focused_id(&mut rig, &state), None);

    drive(
        &mut rig,
        &mut state,
        Message::Background(BackgroundMessage::ConflictOperationCompleted {
            lease_id,
            result: Box::new(knotra_vcs::model::operation::ProjectOperationResult {
                project_id: id.clone(),
                project_name: Some("Alpha".to_owned()),
                outcome: knotra_vcs::model::operation::ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: Vec::new(),
                stdout: String::new(),
                stderr: "conflict markers remain".to_owned(),
                exit_code: Some(1),
                error_message: Some("conflict markers remain".to_owned()),
            }),
            detail: knotra_vcs::model::conflict::ProjectConflictDetail {
                project_id: id.clone(),
                project_name: "Alpha".to_owned(),
                conflicted_files: Vec::new(),
                read_error: None,
            },
            operations: Vec::new(),
            stopped_operation: None,
        }),
    );

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::Resolve(id)),
        "sanity: the panel must still be open"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::resolve::done_close()),
        "a failed mutation, in Keyboard mode, must focus Done's own entry, even though \
         nothing was focused before"
    );
}

/// Phase-change-focus guard, context switch: `LoadingList` has no
/// *designated* entry (the candidate list itself hasn't arrived),
/// but the window's own Close stays enabled (only `Switching`
/// disables it) and is what Tab actually reaches — a successful
/// load still lands on `BrowsingList`'s own entry, a real, distinct
/// control, confirming the fix fires on `entry_id`'s own before/after
/// disagreement, not on whether anything was really focused.
#[test]
fn switch_loading_list_to_browsing_list_focuses_the_new_entry() {
    let (mut state, id) = one_clean_project_selected();
    state.active_modal = crate::state::ActiveModal::Switch;
    state.context_ops.phase = ContextPhase::LoadingList(id.clone());
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::context_switch::close()),
        "sanity: LoadingList has no designated entry, but Close stays enabled"
    );

    drive(
        &mut rig,
        &mut state,
        Message::Background(BackgroundMessage::ContextListLoaded(
            knotra_vcs::ContextList {
                project_id: id,
                vcs_kind: VcsKind::Git,
                candidates: vec![knotra_vcs::ContextCandidate {
                    label: "develop".to_owned(),
                    target: knotra_vcs::model::status::ContextTarget::GitLocalBranch {
                        name: "develop".to_owned(),
                    },
                    is_current: false,
                }],
                warning: None,
            },
        )),
    );

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::ChangeWorkArea),
        "sanity: the window must still be open"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::context_switch::target()),
        "the candidate list loading, in Keyboard mode, must focus BrowsingList's own entry"
    );
}

/// Phase-change-focus guard, context switch: `Switching` disables
/// Close too (a real change is in flight) — nothing is focusable at
/// all while it runs — a real completion lands on `Done`, a real,
/// distinct entry.
#[test]
fn switch_switching_to_done_focuses_the_new_entry() {
    let (mut state, id) = one_clean_project_selected();
    state.active_modal = crate::state::ActiveModal::Switch;
    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::ContextSwitch)
        .expect("sanity: the interlock must be free to acquire");
    state.context_ops.phase = ContextPhase::Switching {
        target_label: "develop".to_owned(),
    };
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        None,
        "sanity: Switching has nothing focusable, not even Close"
    );

    drive(
        &mut rig,
        &mut state,
        Message::Background(BackgroundMessage::ContextSwitchDone {
            lease_id,
            result: Box::new(knotra_vcs::model::operation::ContextSwitchResult {
                project_id: id,
                project_name: "Alpha".to_owned(),
                target: "develop".to_owned(),
                operation_result: knotra_vcs::model::operation::ProjectOperationResult {
                    project_id: ProjectId::new(),
                    project_name: Some("Alpha".to_owned()),
                    outcome: knotra_vcs::model::operation::ProjectOperationOutcome::Succeeded,
                    success: true,
                    skip_reason: None,
                    commands_executed: Vec::new(),
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: Some(0),
                    error_message: None,
                },
                recovery_hint: None,
            }),
        }),
    );

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::ChangeWorkArea),
        "sanity: the window must still be open"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::context_switch::done_close()),
        "the switch completing, in Keyboard mode, must focus Done's own entry, even \
         though nothing was focused before"
    );
}

/// Phase-change-focus guard, changelog: `entry_id` names `since()`
/// as `Collecting`'s own entry, but Since is itself disabled while
/// collecting runs (it cannot be re-triggered), so real Tab actually
/// reaches Close instead — `Ready`'s own entry (`copy()`) is a
/// different control at a different position, the exact kind of
/// collision the amendment's own root cause names, and the fix
/// fires on `entry_id`'s before/after disagreement regardless of
/// what was really focused.
#[test]
fn changelog_collecting_to_ready_focuses_the_new_entry() {
    let mut state = AppState::new(AppConfig::default());
    state.active_modal = crate::state::ActiveModal::Changelog;
    let request_id = state.changelog.begin_collection();
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::changelog::close()),
        "sanity: Since is disabled while Collecting runs, so Tab reaches Close instead"
    );

    drive(
        &mut rig,
        &mut state,
        Message::Background(BackgroundMessage::ChangelogDraftReady {
            request_id,
            draft: knotra_vcs::ChangelogDraft {
                release_name: "v1".to_owned(),
                generated_at: jiff::Timestamp::now(),
                projects: Vec::new(),
            },
        }),
    );

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::GenerateNotes),
        "sanity: the window must still be open"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::changelog::copy()),
        "the draft arriving, in Keyboard mode, must focus Ready's own entry"
    );
}

/// §4 row 5 (first of three new windows beyond what
/// `stage3_amendment_a1_return_on_close` already covers — Review 302
/// F3's own complaint about `entry_id` called directly rather than
/// proven through a real key): the command palette, opened by Enter
/// on its own shell button.
#[test]
fn palette_opened_by_enter_focuses_its_own_query_field() {
    let mut state = AppState::new(AppConfig::default());
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(&mut rig, &mut state, &ids::shell::palette()));
    key(&mut rig, &state, Named::Enter);
    let opened = last_message(&rig);
    assert!(matches!(opened, Message::Palette(PaletteMessage::Opened)));
    drive(&mut rig, &mut state, opened);
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );

    assert_eq!(focused_id(&mut rig, &state), Some(ids::palette::query()));
}

/// §4 row 5, second window: Add project, from the empty-workspace
/// screen's own first-class button.
#[test]
fn add_project_opened_by_enter_focuses_the_path_field() {
    let mut state = AppState::new(AppConfig::default());
    state.workspace = Some(Workspace::new("Main"));
    state.load_phase = crate::state::LoadPhase::Ready;
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(
        &mut rig,
        &mut state,
        &ids::empty::add_first_project()
    ));
    key(&mut rig, &state, Named::Enter);
    let opened = last_message(&rig);
    assert!(matches!(
        opened,
        Message::Workspace(WorkspaceMessage::AddProjectDialogOpened)
    ));
    drive(&mut rig, &mut state, opened);
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );

    assert_eq!(focused_id(&mut rig, &state), Some(ids::add_project::path()));
}

/// §4 row 5, third window: Rename workspace — a different `Layer`
/// from `stage3_amendment_a1_return_on_close`'s own `WorkspaceCreate`,
/// reached the same "replaces the menu, inherits its mode" way.
#[test]
fn rename_workspace_opened_from_the_keyboard_menu_focuses_the_name_field() {
    let mut state = AppState::new(AppConfig::default());
    state.all_workspaces = vec![Workspace::new("Main"), Workspace::new("Second")];
    state.active_workspace_idx = 0;
    state.workspace = state.all_workspaces.first().cloned();
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(
        &mut rig,
        &mut state,
        &ids::shell::workspace_switcher()
    ));
    key(&mut rig, &state, Named::Enter);
    let toggled = last_message(&rig);
    assert!(matches!(
        toggled,
        Message::Workspace(WorkspaceMessage::SwitcherToggled)
    ));
    drive(&mut rig, &mut state, toggled);
    drive(
        &mut rig,
        &mut state,
        Message::WindowFocusModeResolved(WindowFocusMode::Keyboard),
    );
    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::WorkspaceMenu)
    );

    assert!(tab_to(&mut rig, &mut state, &ids::switcher::rename()));
    key(&mut rig, &state, Named::Enter);
    let renamed = last_message(&rig);
    assert!(matches!(
        renamed,
        Message::Workspace(WorkspaceMessage::RenameWorkspaceDialogOpened)
    ));
    drive(&mut rig, &mut state, renamed);

    assert_eq!(
        crate::state::layer::top_layer(&state),
        Some(Layer::WorkspaceRename)
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::workspace_manager::name())
    );
}

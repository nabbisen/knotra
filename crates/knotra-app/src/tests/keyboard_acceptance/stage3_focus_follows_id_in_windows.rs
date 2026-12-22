use super::{Rig, SIZE, drive, focused_id};
use crate::config::AppConfig;
use crate::message::{Message, SyncMessage};
use crate::state::AppState;
use crate::view::ids;
use knotra_vcs::model::status::{RemoteStatus, RepositoryIdentity, VcsKind, WorkingTreeStatus};
use knotra_vcs::{Project, ProjectId, ProjectStatus, Workspace, WorkspaceStatus};

fn dirty_status(id: ProjectId) -> ProjectStatus {
    ProjectStatus {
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
        working_tree: WorkingTreeStatus {
            uncommitted_count: 1,
            untracked_count: 0,
        },
        conflict: Default::default(),
        refreshed_at: jiff::Timestamp::now(),
        read_error: None,
    }
}

/// Two dirty projects (so both entries draw a disposition-toggle pair
/// — `smart_pull.rs`'s own gate on `is_dirty && !has_conflict &&
/// skip_reason.is_none()`), opened through the real, synchronous
/// `BulkPullRequested` → `SmartPullPlanRequested` path
/// (`app/sync.rs`'s own plan builder reads `workspace_status`
/// directly, no async await needed), landing in `AwaitingConfirm`.
fn awaiting_confirm_with_two_dirty_projects() -> (AppState, ProjectId, ProjectId) {
    let mut state = AppState::new(AppConfig::default());
    let alpha = Project::new("Alpha", "/tmp");
    let beta = Project::new("Beta", "/tmp");
    let (alpha_id, beta_id) = (alpha.id.clone(), beta.id.clone());
    state.workspace = Some(Workspace {
        projects: vec![alpha, beta],
        ..Workspace::new("Main")
    });
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![
            dirty_status(alpha_id.clone()),
            dirty_status(beta_id.clone()),
        ],
        last_refresh: None,
    });
    // `BulkPullRequested`'s own handler calls `sync.set_selection`
    // against `state.selection.selected_ids` — both projects must be
    // selected here, or `build_plan` excludes them as `Deselected`
    // regardless of their own dirty/upstream/conflict status.
    // `selection_mode` is also on, so the selection bar's own "Get
    // latest safely" renders and is a real Tab stop — the test opens
    // the window through it, the same way a keyboard user would.
    state.selection_mode = true;
    state
        .selection
        .select_all(&[alpha_id.clone(), beta_id.clone()]);
    (state, alpha_id, beta_id)
}

fn assert_awaiting_confirm_with_two_dirty_entries(state: &AppState) {
    use crate::state::sync::SyncPhase;
    match &state.sync.phase {
        SyncPhase::AwaitingConfirm(plan) => {
            assert_eq!(
                plan.entries.len(),
                2,
                "sanity: both projects must be dirty, non-conflicted plan entries"
            );
            for e in &plan.entries {
                assert!(
                    e.is_dirty && !e.has_conflict && e.skip_reason.is_none(),
                    "sanity: entry {:?} must be dirty/non-conflicted/not skipped, got \
                     is_dirty={} has_conflict={} skip_reason={:?} disposition={:?}",
                    e.project_name,
                    e.is_dirty,
                    e.has_conflict,
                    e.skip_reason,
                    e.disposition
                );
            }
        }
        other => panic!("sanity: expected AwaitingConfirm, got {other:?}"),
    }
}

/// RFC-086 D2 fixed a found production bug this test used to pin:
/// RFC-075 stage 3's own single most important row is that a window's
/// own moving row must not steal another project's focus out from
/// under it. This phase's own two disposition toggles
/// (`ids::smart_pull::check_only`/`get_anyway`) used to be keyed by
/// the entry's *position* in `plan.entries`
/// (`format!("smart_pull.entry.{index}.check_only")`), not by the
/// project's own id — unlike every other per-row control in this
/// codebase (`ids::row::checkbox`/`name`/`action`, all keyed by
/// `ProjectId`). `FollowsId` follows the *id* — so when a
/// position-keyed id stayed in the tree after a reorder, it simply
/// named whatever new entry had taken over that position, and focus
/// silently followed the position instead of the project. Now that
/// both ids take a `&ProjectId`, the same reorder leaves Alpha's own
/// id unchanged wherever it moves, and `FollowsId` keeps real focus on
/// it — the same property the dashboard's own rows already hold for a
/// sort.
#[test]
fn disposition_toggle_follows_its_own_project_across_a_reorder() {
    let (mut state, alpha_id, _beta_id) = awaiting_confirm_with_two_dirty_projects();
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::BulkPullRequested),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );
    assert_awaiting_confirm_with_two_dirty_entries(&state);

    // Alpha is `plan.entries[0]` (built from `workspace.projects`'s
    // own order) to start. Reached by real Tab presses, from wherever
    // focus happens to be.
    for _ in 0..10 {
        drive(
            &mut rig,
            &mut state,
            Message::Shortcut(crate::message::ShortcutMessage::FocusNext),
        );
        if focused_id(&mut rig, &state) == Some(ids::smart_pull::get_anyway(&alpha_id)) {
            break;
        }
    }
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::smart_pull::get_anyway(&alpha_id)),
        "sanity: Tab must be able to reach Alpha's own \"Get anyway\""
    );

    // The reorder: Alpha's own entry moves from index 0 to index 1.
    if let crate::state::sync::SyncPhase::AwaitingConfirm(plan) = &mut state.sync.phase {
        plan.entries.reverse();
    }

    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::smart_pull::get_anyway(&alpha_id)),
        "fixed by RFC-086 D2: focus must follow Alpha's own project wherever its entry \
         moves, not stay on the position it used to occupy"
    );
}

/// RFC-075 handoff "Get latest opens with focus" §2 (K2) fixed the defect
/// this test used to document: `smart_pull_entry_id`'s old code picked the first dirty
/// project's own `check_only(&project_id)` — but every entry's disposition
/// starts `FetchOnly`, i.e. "Check only" *is* the default, already-selected
/// choice, and `pick_disposition_btn`'s own self-disabling default (same
/// file) takes an already-selected button out of the Tab order entirely
/// ("briefly not a Tab stop, same as every other self-disabling control"),
/// so `settle_layer_focus`'s own `operation::focus(entry_now)` call was
/// always a no-op in the common case this phase is reached in at all.
///
/// Now the entry is Cancel, always, while the plan is shown — checked two
/// ways: it names Cancel even with a real choice in the plan (both
/// entries dirty, nothing toggled yet, the same fixture this test used to
/// use for the opposite point), and changing one project's own choice
/// afterward does not steal real focus away from a different, unrelated
/// row the user had already pressed — focus moves only when something
/// explicitly asks it to, never as a side effect of the plan's own data
/// changing underneath it.
#[test]
fn smart_pull_entry_is_cancel_and_changing_a_choice_does_not_move_focus() {
    let (mut state, alpha_id, beta_id) = awaiting_confirm_with_two_dirty_projects();
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::BulkPullRequested),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );
    assert_awaiting_confirm_with_two_dirty_entries(&state);

    // Both entries default to `FetchOnly` — "Check only" already
    // selected on both, confirmed before drawing any conclusion from it.
    if let crate::state::sync::SyncPhase::AwaitingConfirm(plan) = &state.sync.phase {
        for e in &plan.entries {
            assert_eq!(
                e.disposition,
                knotra_vcs::model::operation::SmartPullDisposition::FetchOnly,
                "sanity: {:?}'s own disposition must still be the default",
                e.project_name
            );
        }
    }

    assert_eq!(
        crate::view::overlays::smart_pull_entry_id(&state),
        Some(ids::smart_pull::cancel()),
        "RFC-075 handoff §2: the entry is Cancel, always, while the plan is shown — even \
         with a real choice in it"
    );

    // Tab to Alpha's own "Get anyway" (a real Tab stop, unlike the
    // already-selected "Check only").
    for _ in 0..10 {
        drive(
            &mut rig,
            &mut state,
            Message::Shortcut(crate::message::ShortcutMessage::FocusNext),
        );
        if focused_id(&mut rig, &state) == Some(ids::smart_pull::get_anyway(&alpha_id)) {
            break;
        }
    }
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::smart_pull::get_anyway(&alpha_id)),
        "sanity: Tab must be able to reach Alpha's own \"Get anyway\""
    );

    // Change Beta's own choice — a different row, so Alpha's own real
    // focus has no reason to move at all, let alone back to Cancel.
    drive(
        &mut rig,
        &mut state,
        Message::Sync(SyncMessage::DispositionChanged(
            beta_id,
            knotra_vcs::model::operation::SmartPullDisposition::Pull,
        )),
    );

    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::smart_pull::get_anyway(&alpha_id)),
        "changing a choice must not move focus away from the row the user already pressed"
    );
}

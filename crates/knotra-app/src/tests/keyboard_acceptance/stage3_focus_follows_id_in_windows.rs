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

/// **Characterization test for a found production bug — not a test
/// of correct behavior.** RFC-075 stage 3's own single most important row: a
/// window's own moving row must not steal another project's focus
/// out from under it. This phase's own two disposition toggles
/// (`ids::smart_pull::check_only`/`get_anyway`) are keyed by the
/// entry's *position* in `plan.entries` (`format!("smart_pull.entry.
/// {index}.check_only")`), not by the project's own id — unlike every
/// other per-row control in this codebase (`ids::row::checkbox`/
/// `name`/`action`, all keyed by `ProjectId`). `FollowsId` does
/// exactly what its own name says: it follows the *id* — so when
/// Alpha's own entry moves from index 0 to index 1 (the same reorder
/// a sort would produce) while focus is on Alpha's own "Get anyway",
/// focus does not travel with Alpha to `get_anyway(1)`; it stays on
/// the id `get_anyway(0)`, which the reorder has handed to Beta.
///
/// This test asserts the *observed, buggy* behavior, not the correct
/// one — standard practice for pinning down a known defect without
/// leaving a permanently-red test in the suite. Documented in this
/// fork's own report as a found production bug, not fixed here (out
/// of this task's scope, and not this test's job): **the fix is to
/// key these two ids by `ProjectId`, the same as every other per-row
/// control, and this test's own assertion must be flipped to require
/// `get_anyway(1)` the day that lands.**
#[test]
fn disposition_toggle_does_not_follow_its_own_project_across_a_reorder() {
    let (mut state, _alpha_id, _beta_id) = awaiting_confirm_with_two_dirty_projects();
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
    // own order) — its own "Get anyway" is `get_anyway(0)`. Reached
    // by real Tab presses, from wherever focus happens to be.
    for _ in 0..10 {
        drive(
            &mut rig,
            &mut state,
            Message::Shortcut(crate::message::ShortcutMessage::FocusNext),
        );
        if focused_id(&mut rig, &state) == Some(ids::smart_pull::get_anyway(0)) {
            break;
        }
    }
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::smart_pull::get_anyway(0)),
        "sanity: Tab must be able to reach Alpha's own \"Get anyway\""
    );

    // The reorder: Alpha's own entry moves to index 1.
    if let crate::state::sync::SyncPhase::AwaitingConfirm(plan) = &mut state.sync.phase {
        plan.entries.reverse();
    }

    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::smart_pull::get_anyway(0)),
        "known bug, pinned by this test: focus stays on the *id* get_anyway(0), which the \
         reorder just handed to Beta, instead of following Alpha to get_anyway(1) — see \
         this test's own doc comment"
    );
}

/// **A second, independent finding** (not the id-keying one above),
/// and the root cause of what first looked like a `settle_layer_
/// focus`/`Task::then` harness bug while writing the test above:
/// `smart_pull_entry_id`'s own doc comment (`view/overlays/
/// smart_pull.rs` ~line 38) says "the first dirty project's own
/// disposition choice stands in for" the phase's entry, and its code
/// picks that project's own `check_only(i)` unconditionally. But
/// `pick_disposition_btn`'s own doc comment (same file, ~line 680)
/// says the *already-selected* disposition's own button has no
/// `on_press` and so "is briefly not a Tab stop, same as every other
/// self-disabling control" — and every entry's disposition starts
/// `FetchOnly`, i.e. "Check only" *is* the default, already-selected
/// choice. So in the common case this phase is reached in at all —
/// nothing has been toggled yet — `smart_pull_entry_id` names a
/// control that cannot be focused, and `settle_layer_focus`'s own
/// `operation::focus(entry_now)` call is a real no-op, not a harness
/// limitation: confirmed directly below by asserting Tab cannot
/// reach `check_only(0)` in this exact state, the same state
/// `smart_pull_entry_id` names it the entry for.
///
/// Item 4 ("a change is never the entry") is why `check_only` — the
/// no-op, "stay as you are" choice — was picked over `get_anyway` in
/// the first place; the bug is that the *same* property that makes
/// it safe to land on (pressing it would do nothing) is exactly what
/// makes `control.rs` take it out of the Tab order entirely, so it
/// cannot be landed on by Tab, or settled onto by `operation::focus`,
/// either. Documented here, not fixed (out of this task's scope).
#[test]
fn entry_is_the_already_selected_and_so_unreachable_disposition_toggle() {
    let (mut state, _alpha_id, _beta_id) = awaiting_confirm_with_two_dirty_projects();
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
    // selected on both, confirmed before drawing any conclusion from
    // it.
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

    // `smart_pull_entry_id` names Alpha's own `check_only(0)` as this
    // phase's entry.
    assert_eq!(
        crate::view::overlays::smart_pull_entry_id(&state),
        Some(ids::smart_pull::check_only(0))
    );

    // Yet Tab cannot reach it: `control.rs`'s own self-disabling
    // default takes it out of the Tab order, so cycling Tab well
    // past the window's own control count never lands on it.
    let mut reached_entry = false;
    for _ in 0..20 {
        drive(
            &mut rig,
            &mut state,
            Message::Shortcut(crate::message::ShortcutMessage::FocusNext),
        );
        if focused_id(&mut rig, &state) == Some(ids::smart_pull::check_only(0)) {
            reached_entry = true;
            break;
        }
    }
    assert!(
        !reached_entry,
        "expected Tab to never reach check_only(0) while it is the already-selected, \
         self-disabling choice — if this now fails, smart_pull.rs's own disabling rule \
         changed and this test (and the bug it documents) should be revisited"
    );

    // And this is exactly why `settle_layer_focus` could not have
    // settled real focus onto it either: a fresh query, independent
    // of the Tab cycling above, still reports nothing real actually
    // held by that id in this window.
    let mut fresh_rig = Rig::new(SIZE);
    let mut fresh_state = {
        let (s, ..) = awaiting_confirm_with_two_dirty_projects();
        s
    };
    drive(
        &mut fresh_rig,
        &mut fresh_state,
        Message::Sync(SyncMessage::BulkPullRequested),
    );
    drive(
        &mut fresh_rig,
        &mut fresh_state,
        Message::Sync(SyncMessage::SmartPullPlanRequested),
    );
    assert_ne!(
        focused_id(&mut fresh_rig, &fresh_state),
        Some(ids::smart_pull::check_only(0)),
        "the phase becoming ready must not have settled focus onto its own named entry, \
         since that entry is not a real Tab stop in this state"
    );
}

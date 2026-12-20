use super::{Rig, SIZE, drive, focused_id};
use crate::config::{AppConfig, AppPaths};
use crate::message::{BackgroundMessage, Message, ShortcutMessage};
use crate::state::{AppState, OperationOwner, Screen};
use crate::view::ids;
use iced::widget::Id;
use knotra_vcs::model::operation::OperationKind;
use knotra_vcs::{OperationId, OperationLog, OperationResult};

fn tmp_paths() -> (AppPaths, tempfile::TempDir) {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = AppPaths {
        config_file: tmp.path().join("config.toml"),
        workspaces_dir: tmp.path().join("workspaces"),
        history_dir: tmp.path().join("history"),
    };
    (paths, tmp)
}

fn tab(rig: &mut Rig, state: &mut AppState) {
    drive(rig, state, Message::Shortcut(ShortcutMessage::FocusNext));
}
fn shift_tab(rig: &mut Rig, state: &mut AppState) {
    drive(
        rig,
        state,
        Message::Shortcut(ShortcutMessage::FocusPrevious),
    );
}

fn tab_to(rig: &mut Rig, state: &mut AppState, target: &Id) -> bool {
    for _ in 0..40 {
        tab(rig, state);
        if focused_id(rig, state) == Some(target.clone()) {
            return true;
        }
    }
    false
}

fn assert_tab_sequence_wraps(rig: &mut Rig, state: &mut AppState, expected: &[Id]) {
    for _ in 0..expected.len() * 2 {
        if focused_id(rig, state) == Some(expected[0].clone()) {
            break;
        }
        tab(rig, state);
    }
    assert_eq!(
        focused_id(rig, state),
        Some(expected[0].clone()),
        "sanity: Tab must be able to reach {:?}",
        expected[0]
    );
    for want in &expected[1..] {
        tab(rig, state);
        assert_eq!(
            focused_id(rig, state),
            Some(want.clone()),
            "expected {want:?}"
        );
    }
    tab(rig, state);
    assert_eq!(
        focused_id(rig, state),
        Some(expected[0].clone()),
        "Tab past the last control must wrap to the first"
    );
    shift_tab(rig, state);
    assert_eq!(
        focused_id(rig, state),
        Some(expected.last().unwrap().clone()),
        "Shift+Tab before the first control must wrap to the last"
    );
}

/// A minimal, real `OperationLog` — empty `per_project` throughout,
/// since every test in this module is about *which entry holds
/// focus*, never about what a given entry's own summary/detail
/// renders (`history.rs`'s own test module already covers that).
fn sample_log(id: OperationId) -> OperationLog {
    let now = jiff::Timestamp::now();
    OperationLog {
        result: OperationResult {
            operation_id: id,
            kind: OperationKind::Fetch,
            started_at: now,
            finished_at: now,
            per_project: Vec::new(),
            rollback_attempted: false,
            rollback_succeeded: None,
        },
        recovery_hints: Vec::new(),
    }
}

fn history_state_two_entries() -> (AppState, OperationId, OperationId, tempfile::TempDir) {
    let (paths, tmp) = tmp_paths();
    let mut state = AppState::new_with_paths(AppConfig::default(), paths);
    state.screen = Screen::History;
    let id_a = OperationId::new();
    let id_b = OperationId::new();
    state.operation_logs = vec![sample_log(id_a), sample_log(id_b)];
    // Row 2's own "one of them expanded" — its detail content (none,
    // here, since `per_project` is empty) must add no extra Tab stop;
    // `history.rs`'s own `record_row` never does (checked directly:
    // its detail is plain `text`, nothing focusable).
    state.history_expanded.insert(id_a);
    (state, id_a, id_b, tmp)
}

// -----------------------------------------------------------------
// Row 2: History's Tab sequence, with two entries, one expanded.
// -----------------------------------------------------------------

#[test]
fn history_tab_sequence_two_entries_one_expanded_wraps_both_ways() {
    let (mut state, id_a, id_b, _tmp) = history_state_two_entries();
    let mut rig = Rig::new(SIZE);

    // RFC-075 Amendment A2: neither nav tab is ever disabled any more, so
    // both are Tab stops regardless of which screen is active.
    let expected: Vec<Id> = vec![
        ids::shell::nav_dashboard(),
        ids::shell::nav_history(),
        ids::shell::refresh(),
        ids::shell::palette(),
        ids::shell::settings(),
        ids::history::search(),
        ids::history::toggle(&id_a),
        ids::history::copy(&id_a),
        ids::history::toggle(&id_b),
        ids::history::copy(&id_b),
    ];

    assert_tab_sequence_wraps(&mut rig, &mut state, &expected);
}

// -----------------------------------------------------------------
// Row 4: a new History entry arriving above the currently-focused
// one — focus stays on its own entry, by `OperationId`.
// -----------------------------------------------------------------

/// Mirrors `focus_follows_its_id::focus_stays_on_its_project_when_a_
/// refresh_moves_it_to_another_tier`'s own real-message shape: a
/// genuine `BackgroundMessage` a live fetch completing would publish
/// (`SingleFetchCompleted`), not a direct `state.operation_logs`
/// write — `persist_log`'s own `insert(0, ...)` (`app/background/
/// mod.rs`) is what actually puts the new entry above every existing
/// one.
///
/// **Found failing against production code, then fixed at the root**
/// (a test must never assert a known defect as correct, and the
/// RFC-075 stage 4 Amendment A1 handoff's own §2 requires this exact scenario to survive). The
/// test-writing pass confirmed directly (instrumented
/// `knotra_ui::widget::keyed::FollowsId::follow`, reverted after)
/// that the redraw applying `persist_log`'s insert reported
/// `survey.focused` as the *new* entry's own toggle, not `None` —
/// `list()`'s own plain `Column` (no stable per-item key) reused the
/// tree-position-0 widget's internal `is_focused` flag for whatever
/// now rendered there, before `FollowsId` ever got a look, and
/// `follow`'s own "something is really, currently focused — trust it
/// completely" rule then took that leaked, spurious focus at face
/// value instead of running `belongs_on`'s id-based reconciliation at
/// all. Same class as Settings' own per-workspace Remove (removing a
/// non-last workspace) — one mechanism, not two bugs.
///
/// Fixed by giving `list()`'s own callers a keyed alternative,
/// `knotra_ui::widget::list_keyed` (built on `iced::widget::keyed::
/// Column`, which exists for exactly this: "adding an element at the
/// top may cause a loss of continuity on every element on the list"
/// — `iced_widget::keyed`'s own module docs). History's `view_body`
/// now calls it keyed by each entry's own `OperationId` (made `Copy`
/// for this — a `Uuid` already is — `knotra-vcs/src/model/
/// operation.rs`); Settings' own per-workspace list is converted the
/// same way, keyed by `WorkspaceId`. `list()` itself, and every other
/// caller (dashboard rows, window lists), is untouched — reconciling
/// *their* own reorders/insertions the same way is a separate,
/// broader change left for a separate report, not made here.
#[test]
fn focus_stays_on_its_entry_when_a_new_one_arrives_above_it() {
    let (mut state, id_a, _id_b, _tmp) = history_state_two_entries();
    let mut rig = Rig::new(SIZE);

    assert!(tab_to(&mut rig, &mut state, &ids::history::toggle(&id_a)));

    let lease_id = state
        .operation_interlock
        .try_acquire(OperationOwner::SingleFetch)
        .expect("sanity: the interlock starts idle");
    let new_id = OperationId::new();
    drive(
        &mut rig,
        &mut state,
        Message::Background(BackgroundMessage::SingleFetchCompleted {
            lease_id,
            log: sample_log(new_id),
        }),
    );

    assert_eq!(
        state.operation_logs.first().map(|l| l.result.operation_id),
        Some(new_id),
        "sanity: the new entry must really land above (index 0)"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::history::toggle(&id_a)),
        "focus must stay on its own entry, by OperationId — not on whatever is now at \
         the position it used to occupy"
    );
}

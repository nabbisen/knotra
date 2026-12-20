//! RFC-075 Amendment A1/A2: focus-follows-id acceptance tests.

use super::{Rig, SIZE, drive, focused_id, key};
use crate::config::AppConfig;
use crate::message::{BackgroundMessage, Message, SelectionMessage, ShortcutMessage};
use crate::state::AppState;
use crate::view::ids;
use iced::keyboard::key::Named;
use knotra_vcs::model::status::{RepositoryIdentity, VcsKind, WorkingTreeStatus};
use knotra_vcs::{Project, ProjectId, ProjectStatus, Workspace, WorkspaceStatus};

/// Its own status came back with a read error — RFC-073 A8 handoff
/// D21 moved "no status registered at all" to its own calm `Loading`
/// tier (no row action, no section toggle), so a genuine `NeedsHelp`
/// cause is needed here for the tab-order tests that walk through its
/// row. A read error (not a missing folder) keeps it fetchable/no
/// upstream exactly as the old status-less fallback did, for the
/// tests that probe the selection bar's own bulk actions.
fn one_project_state() -> AppState {
    let mut state = AppState::new(AppConfig::default());
    let project = Project::new("Alpha", "/tmp");
    let project_id = project.id.clone();
    state.workspace = Some(Workspace {
        projects: vec![project],
        ..Workspace::new("Main")
    });
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![ProjectStatus {
            project_id,
            identity: RepositoryIdentity {
                path: "/tmp".into(),
                vcs_kind: VcsKind::Git,
            },
            context: None,
            remote: Default::default(),
            working_tree: WorkingTreeStatus::default(),
            conflict: Default::default(),
            refreshed_at: jiff::Timestamp::now(),
            read_error: Some("read failed".to_owned()),
        }],
        last_refresh: None,
    });
    state.load_phase = crate::state::LoadPhase::Ready;
    state
}

/// A clean status (no conflict, no relevant counts) classifies as
/// `InProgress` once at least one count is non-zero below, or
/// `AllSet` with none — `uncommitted: 1` keeps this one in
/// `InProgress`, which (unlike `AllSet`) is **not** collapsed by
/// default, so the row stays visible and simply moves to a different
/// section — the direct "same id, new position" case, not the
/// "its own row disappears" one `focus_goes_to_the_neighbour_...`
/// covers separately.
fn in_progress_status(id: ProjectId) -> ProjectStatus {
    ProjectStatus {
        project_id: id,
        identity: RepositoryIdentity {
            path: "/tmp".into(),
            vcs_kind: VcsKind::Git,
        },
        context: None,
        remote: Default::default(),
        working_tree: WorkingTreeStatus {
            uncommitted_count: 1,
            ..WorkingTreeStatus::default()
        },
        conflict: Default::default(),
        refreshed_at: jiff::Timestamp::now(),
        read_error: None,
    }
}

/// Both projects' own folders are marked missing — RFC-073 A8 handoff
/// D21 moved "no status entry at all" to its own calm `Loading` tier
/// (no row action), so a genuine `NeedsHelp` cause is needed for both
/// to keep "two needs help projects" literally true, with a real
/// `.action` id on each row for the tests that tab to it.
fn two_needs_help_projects() -> (AppState, ProjectId, ProjectId) {
    let mut state = AppState::new(AppConfig::default());
    let alpha = Project::new("Alpha", "/tmp");
    let beta = Project::new("Beta", "/tmp");
    let (alpha_id, beta_id) = (alpha.id.clone(), beta.id.clone());
    state.workspace = Some(Workspace {
        projects: vec![alpha, beta],
        ..Workspace::new("Main")
    });
    state.missing_projects.insert(alpha_id.clone());
    state.missing_projects.insert(beta_id.clone());
    state.load_phase = crate::state::LoadPhase::Ready;
    (state, alpha_id, beta_id)
}

/// A reproduction, corrected to a case where Alpha's
/// row stays visible (not collapsed away) so this tests the
/// mechanism's **primary** rule directly: the control with the same
/// id, wherever it now is — not the fallback-to-neighbour rule, which
/// is a different, separately-tested case below.
///
/// **Seen failing first on `279c0ee`** (before this amendment):
/// `focused_id` came back `Some(beta_id's name)` — the position Alpha
/// vacated, which Beta's row slid into once Alpha moved to
/// `InProgress` and the section list re-sorted — never Alpha's own
/// id, confirming the bug is real and this test catches it.
#[test]
fn focus_stays_on_its_project_when_a_refresh_moves_it_to_another_tier() {
    let (mut state, alpha_id, _beta_id) = two_needs_help_projects();
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::ArrowDown),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&alpha_id)),
        "sanity: ↓ must focus Alpha's name first"
    );

    // The refresh lands: Alpha's status is now known, and it is no
    // longer `NeedsHelp` — a `BackgroundMessage`, the real message a
    // live refresh completing publishes, not a direct field write.
    // Beta has no entry in this status, but stays in `missing_projects`
    // (`two_needs_help_projects`'s own setup), so it keeps classifying
    // as `NeedsHelp`/`MissingPath` — `classify`'s `path_missing` branch
    // runs before it ever looks at `status` — unmoved, same as the
    // review's own reproduction.
    drive(
        &mut rig,
        &mut state,
        Message::Background(BackgroundMessage::WorkspaceStatusRefreshed(
            WorkspaceStatus {
                projects: vec![in_progress_status(alpha_id.clone())],
                last_refresh: None,
            },
        )),
    );

    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&alpha_id)),
        "focus must stay on Alpha's own name, now in a different section — \
         not on whatever row slid into the position Alpha's used to be"
    );
}

/// The fallback rule: with Alpha's own control genuinely gone (the
/// project removed outright, not merely moved to another section),
/// focus goes to its neighbour — the next survivor in the old order,
/// here Beta.
#[test]
fn focus_goes_to_the_neighbour_when_its_own_project_is_removed() {
    let (mut state, alpha_id, beta_id) = two_needs_help_projects();
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::ArrowDown),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&alpha_id))
    );

    state
        .workspace
        .as_mut()
        .unwrap()
        .projects
        .retain(|p| p.id != alpha_id);
    // A no-op message, just to drive one more rebuild/redraw through
    // `Rig` the same way every other step here does.
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusPrevious),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );

    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&beta_id)),
        "with Alpha gone outright, focus must land on its neighbour, Beta"
    );
}

/// The reader's own move, when a filter narrows the list on a **later**
/// step: Tab's own choice (settled by its own redraw before the filter
/// message even arrives) must still stand, not be pulled back once
/// `follow()` reconciles the filter's own reorder.
#[test]
fn the_readers_tab_stands_once_a_later_step_also_narrows_the_list() {
    let (mut state, alpha_id, _beta_id) = two_needs_help_projects();
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::ArrowDown),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&alpha_id))
    );

    // Tab, as its own step — settled (its own redraw records "Alpha's
    // action" as the freshly remembered focus) before anything else
    // happens.
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::action(&alpha_id))
    );

    // *Then*, a filter narrows the list to Alpha alone, as a later,
    // separate step — `focused_id`'s own rebuild is that step; it
    // need not be a Tab press.
    state.filter.search_text = "Alpha".to_owned();
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::action(&alpha_id)),
        "Tab's own earlier move must still stand once the filter's own \
         reorder is reconciled on a later step"
    );
}

/// **Does not share `snora::Keyed`'s own documented limit** (Tab
/// pressed in the very same redraw the row set also changes shape
/// in) — checked directly rather than assumed to still apply, since
/// `knotra_ui::widget::keyed::FollowsId`'s own `resync` closes exactly
/// the gap that produces it (see that module's own doc comment): Tab's
/// own move, applied via `operate()`, is already reflected in
/// `state.focused` before this same step's reconciliation ever runs,
/// so it has nothing stale to fall back to.
#[test]
fn a_tab_in_the_exact_same_step_a_reorder_happens_is_not_undone_either() {
    let (mut state, alpha_id, _beta_id) = two_needs_help_projects();
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::ArrowDown),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&alpha_id))
    );

    // Narrows the list to Alpha alone, *then* drives Tab — both take
    // effect in the one redraw this single `drive` step settles.
    state.filter.search_text = "Alpha".to_owned();
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::action(&alpha_id)),
        "Tab's own move, in the very same step the filter also narrowed the list, must stand"
    );
}

/// A structural change *elsewhere* on the page (every row gains a
/// checkbox once selection mode turns on) must not disturb a focus
/// that has nothing to do with it: Alpha's own name, still really
/// focused through the same rebuild, must stay put — not be pulled
/// onto some other id by this reconciliation mistaking "nothing of
/// mine changed" for "something must be reassigned". (Amendment A1's
/// own version of this test instead pressed "Select" first and
/// expected focus to land back on it — that was really testing the
/// stage-2 `operation::focus` fix A2 §2 removes, not this mechanism;
/// `keyboard_acceptance::findings::entering_selection_mode_keeps_
/// focus_on_select` already covers that real "Select" press, and
/// still passes with no explicit fix behind it at all — see A2's own
/// report for why: with the whole page under one wrap, nothing here
/// moves "Select" away from itself in the first place.)
#[test]
fn entering_selection_mode_elsewhere_does_not_move_focus_off_alphas_row() {
    let (mut state, alpha_id, _beta_id) = two_needs_help_projects();
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::ArrowDown),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&alpha_id))
    );

    drive(
        &mut rig,
        &mut state,
        Message::Selection(SelectionMessage::ModeEntered),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&alpha_id)),
        "Alpha's own name must still be focused once every row gains a checkbox"
    );
}

/// Amendment A2 §3, rows 1-3, with "Check now" disabled by its own
/// Enter press. `ids::shell::refresh()` is one of `view.rs`'s own
/// `reserved` ids (`knotra_ui::widget::focus_by_id_page`'s own parameter):
/// gone from a real survey the moment it disables, but never treated
/// as removed outright. Named here rather than "the shell's own
/// shape never changes" alone, since Amendment A1's own version of
/// this test asserted today's *bug* as if it were the fix — see
/// A2's own review (F3) for why that assertion was backwards.
#[test]
fn check_now_keeps_its_place_during_a_refresh_started_by_its_own_press() {
    use crate::message::WorkspaceMessage;

    let mut state = one_project_state();
    let mut rig = Rig::new(SIZE);

    // Amendment A2: `nav_dashboard` is a stop too now (never disabled,
    // so it keeps focus once pressed); then `nav_history`; the third
    // reaches "Check now".
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(focused_id(&mut rig, &state), Some(ids::shell::refresh()));

    key(&mut rig, &state, Named::Enter);
    assert!(
        matches!(
            rig.messages(),
            [Message::Workspace(WorkspaceMessage::RefreshRequested)]
        ),
        "Enter on \"Check now\" must still press it once, same as any other control"
    );

    // The real handler spawns an async VCS scan (needs a Tokio
    // runtime this harness does not have) — only its own effect on
    // `is_refreshing` matters here, so that one field is set directly
    // rather than driving the message itself through `app::update`.
    state.is_refreshing = true;

    // 1. No other control takes focus, no ring appears elsewhere.
    assert_eq!(
        focused_id(&mut rig, &state),
        None,
        "nothing should report as focused while \"Check now\" is disabled"
    );

    // 3. When the refresh ends, with the reader having not moved,
    // focus is on "Check now" again.
    state.is_refreshing = false;
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::refresh()),
        "\"Check now\" must be focused again once the refresh ends"
    );
}

/// Row 2, the forward direction: Tab, with "Check now" disabled and
/// nothing really focused, reaches the control after it — not the
/// page's own first control, which is what `sequential_focus`'s own
/// "nothing focused" fallback would otherwise land on.
#[test]
fn tab_reaches_the_control_after_check_now_once_it_disables() {
    let mut state = one_project_state();
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(focused_id(&mut rig, &state), Some(ids::shell::refresh()));

    state.is_refreshing = true;
    assert_eq!(focused_id(&mut rig, &state), None);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::palette()),
        "Tab must continue to the control after the disabled \"Check now\", \
         not restart from the page's own first control"
    );
}

/// Row 2, the backward direction: Shift+Tab, under the same
/// conditions, reaches the control before it.
#[test]
fn shift_tab_reaches_the_control_before_check_now_once_it_disables() {
    let mut state = one_project_state();
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(focused_id(&mut rig, &state), Some(ids::shell::refresh()));

    state.is_refreshing = true;
    assert_eq!(focused_id(&mut rig, &state), None);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusPrevious),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::nav_history()),
        "Shift+Tab must reach the control before the disabled \"Check now\", \
         not wrap to the page's own last control"
    );
}

/// The same three rows, this time for a refresh an automatic trigger
/// starts (a periodic timer, a filesystem watcher) while "Check now"
/// already holds focus from an earlier Tab, never itself pressed.
#[test]
fn check_now_keeps_its_place_during_an_automatic_refresh() {
    let mut state = one_project_state();
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(focused_id(&mut rig, &state), Some(ids::shell::refresh()));

    // No press at all — the refresh starts on its own.
    state.is_refreshing = true;
    assert_eq!(focused_id(&mut rig, &state), None);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(focused_id(&mut rig, &state), Some(ids::shell::palette()));

    state.is_refreshing = false;
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::palette()),
        "the reader did move (Tab, above) before the refresh ended — \"Check now\" \
         must not steal focus back from where they actually are"
    );
}

/// Amendment A2 §3's own "any other page control that disables itself
/// when pressed" — the selection bar's "Check for updates"
/// (`ids::selection_bar::fetch()`), the other `reserved` id `view.rs`
/// passes: pressing it acquires `operation_interlock` (`OperationOwner
/// ::BulkFetch`), and the same lock gates its own `can_act`, so it
/// disables itself exactly the way "Check now" does. One
/// representative row of the same table (Tab reaches the control
/// after it) rather than the full 1-3 set again, since the mechanism
/// itself (`reserved`) is the same one "Check now"'s own tests
/// already exercise in full.
#[test]
fn tab_reaches_the_control_after_selection_bar_fetch_once_it_disables() {
    use crate::state::OperationOwner;

    let mut state = one_project_state();
    let project_id = state.workspace.as_ref().unwrap().projects[0].id.clone();
    state.selection_mode = true;
    state.selection.toggle(project_id);
    let mut rig = Rig::new(SIZE);

    // Shell (5, Amendment A2: neither nav tab disables) + chips (5) +
    // Arrange + search + Select (13) + the row's own checkbox, name,
    // action (3, NeedsHelp) + Exit (1) = 17 presses; the 18th reaches
    // "Check for updates", the selection bar's own first bulk action.
    for _ in 0..18 {
        drive(
            &mut rig,
            &mut state,
            Message::Shortcut(ShortcutMessage::FocusNext),
        );
    }
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::selection_bar::fetch())
    );

    state
        .operation_interlock
        .try_acquire(OperationOwner::BulkFetch)
        .expect("the interlock starts idle");
    assert_eq!(focused_id(&mut rig, &state), None);

    // Unlike "Check now" (whose own neighbours, History and Command
    // palette, stay enabled while it disables), "Check for updates"'s
    // own siblings (Get latest safely, Save release point, Switch
    // work area) share the *same* `operation_interlock` gate, so all
    // three go disabled in the same step too — they are not
    // themselves `reserved` (their own press is not what disabled
    // them, so Amendment A2 §3's own rule does not name them). With
    // nothing left enabled after "Check for updates" anywhere on the
    // page, Tab correctly wraps to the page's own first control
    // (Amendment A1) rather than landing on a sibling that is just as
    // unavailable. Amendment A2: that first control is `nav_dashboard`
    // now, never disabled, not `nav_history`.
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::nav_dashboard()),
        "with every selection-bar action disabled, Tab must wrap to the page's own first \
         control, not stop on an equally-disabled sibling"
    );
}

/// Amendment A2 §4's own new row: a reorder where the **count** of
/// tracked ids does not change at all — the old, hand-maintained-key
/// design (A1) would have had no reason to "stand aside" here either,
/// so this guards the *new* id-based mechanism specifically, not the
/// count mismatch A1's own tests already covered.
///
/// **Rewritten, Amendment A1:** the original version
/// of this test switched to `NameAscending` and trusted that this
/// *must* reorder two unclassified projects — but `Recommended`'s own
/// tiebreak for same-tier projects already falls back to the same
/// identity compare `NameAscending` uses directly (`state/
/// dashboard.rs::sort_entries`), so for two projects with nothing
/// else to distinguish them, the switch was a no-op: both sorts
/// already agreed, confirmed directly by a probe in a scratch
/// worktree (removed afterward). The review's own point: a test that
/// does not know whether its own setup changed anything proves
/// nothing either way. This version uses two projects whose
/// `Recommended` order is forced *apart* from `NameAscending`'s own
/// (`Recommended` ranks a `NeedsHelp` project by its own cause first,
/// name second — `cause_rank`/`sort_entries`) — Zed with a real
/// conflict (`cause_rank` 0) outranks Alpha's own
/// `ReadUnavailable` (`cause_rank` 4) under `Recommended`, regardless
/// of name, but loses to it under `NameAscending`'s pure identity
/// compare — and asserts the order genuinely flipped before asserting
/// focus stayed, so a future setup that stops reordering fails loudly
/// here rather than passing for the wrong reason.
#[test]
fn a_same_count_reorder_by_sort_still_follows_the_id() {
    let mut state = AppState::new(AppConfig::default());
    let zed = Project::new("Zed", "/tmp");
    let alpha = Project::new("Alpha", "/tmp");
    let (zed_id, alpha_id) = (zed.id.clone(), alpha.id.clone());
    state.workspace = Some(Workspace {
        projects: vec![zed.clone(), alpha],
        ..Workspace::new("Main")
    });
    state.load_phase = crate::state::LoadPhase::Ready;
    // Zed: a real conflict — `Recommended`'s own `cause_rank` 0, so it
    // ranks first regardless of name. Alpha: a real read error —
    // `ReadUnavailable` (`cause_rank` 4) — RFC-073 A8 handoff D21
    // moved "no status entry at all" to its own `Loading` tier, which
    // ranks *before* `NeedsHelp`, so a project with no entry can no
    // longer stand in for "some other NeedsHelp cause" here.
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![
            ProjectStatus {
                project_id: zed_id.clone(),
                identity: RepositoryIdentity {
                    path: "/tmp".into(),
                    vcs_kind: VcsKind::Git,
                },
                context: None,
                remote: Default::default(),
                working_tree: WorkingTreeStatus::default(),
                conflict: knotra_vcs::model::status::ConflictStatus {
                    has_conflict: true,
                    conflict_count: None,
                    detection_unavailable: false,
                },
                refreshed_at: jiff::Timestamp::now(),
                read_error: None,
            },
            ProjectStatus {
                project_id: alpha_id.clone(),
                identity: RepositoryIdentity {
                    path: "/tmp".into(),
                    vcs_kind: VcsKind::Git,
                },
                context: None,
                remote: Default::default(),
                working_tree: WorkingTreeStatus::default(),
                conflict: knotra_vcs::model::status::ConflictStatus::default(),
                refreshed_at: jiff::Timestamp::now(),
                read_error: Some("read failed".to_owned()),
            },
        ],
        last_refresh: None,
    });
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::ArrowDown),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&zed_id)),
        "sanity: under Recommended, Zed's own conflict ranks it before Alpha's \
         own ReadUnavailable, so ↓ must focus Zed first"
    );

    // The order genuinely changes — checked directly against
    // `build_dashboard_display`'s own `ordered_selectable_ids`, not
    // through focus navigation (which would test the very mechanism
    // this is trying to independently verify). `Recommended`: Zed
    // (conflict) before Alpha (ReadUnavailable). `NameAscending`: Alpha
    // before Zed, by name alone.
    let projects = &state.workspace.as_ref().unwrap().projects;
    let recommended = crate::state::dashboard::build_dashboard_display(
        projects,
        state.workspace_status.as_ref(),
        &state.missing_projects,
        &state.filter,
        crate::state::dashboard::DashboardDisplayOptions {
            grouping: crate::config::DashboardGrouping::Attention,
            sort: crate::config::DashboardSort::Recommended,
            in_progress_collapsed: false,
            all_set_collapsed: false,
        },
    );
    assert_eq!(
        recommended.ordered_selectable_ids,
        vec![zed_id.clone(), alpha_id.clone()],
        "sanity: Recommended must rank Zed's own conflict before Alpha's \
         own ReadUnavailable"
    );
    let name_ascending = crate::state::dashboard::build_dashboard_display(
        projects,
        state.workspace_status.as_ref(),
        &state.missing_projects,
        &state.filter,
        crate::state::dashboard::DashboardDisplayOptions {
            grouping: crate::config::DashboardGrouping::Attention,
            sort: crate::config::DashboardSort::NameAscending,
            in_progress_collapsed: false,
            all_set_collapsed: false,
        },
    );
    assert_eq!(
        name_ascending.ordered_selectable_ids,
        vec![alpha_id.clone(), zed_id.clone()],
        "the order must have genuinely changed under NameAscending: Alpha's own \
         name sorts before Zed's — proving this reorder is real, not a same-order \
         no-op (the original version of this test never checked this)"
    );

    // Now drive the real sort change and confirm focus follows: with
    // the order confirmed reversed above, Zed's own id staying
    // focused here can only be the id-based mechanism at work, never
    // a same-position coincidence.
    drive(
        &mut rig,
        &mut state,
        Message::Dashboard(crate::message::DashboardMessage::SortChanged(
            crate::config::DashboardSort::NameAscending,
        )),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&zed_id)),
        "the same project's own name must still be focused after a genuine, \
         confirmed reorder — the id, not the position"
    );
}

/// Amendment A2 §2/§4: "the page's root is covered" — a chip press
/// adding "Clear filters" to the toolbar must not disturb a focus
/// that has nothing to do with it, proving the wrap really spans the
/// whole page body (not only the rows, as A1's own narrower wrap did).
#[test]
fn select_stays_focused_when_a_chip_press_adds_clear_filters() {
    let mut state = one_project_state();
    let mut rig = Rig::new(SIZE);

    // Shell (5, Amendment A2: neither nav tab disables) + chips (5) +
    // Arrange + search = 12 presses; the 13th reaches "Select" (no
    // filter active yet, so "Clear filters" is not drawn).
    for _ in 0..13 {
        drive(
            &mut rig,
            &mut state,
            Message::Shortcut(ShortcutMessage::FocusNext),
        );
    }
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::select_mode())
    );

    drive(
        &mut rig,
        &mut state,
        Message::Filter(crate::message::FilterMessage::StatusFilterToggled(
            crate::message::StatusFilter::NeedsHelp,
        )),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::select_mode()),
        "\"Select\" must still be focused once a chip press reveals \"Clear filters\" \
         right next to it"
    );
}

/// The same guarantee, the other direction: a chip stays focused when
/// *it* is the one pressed, revealing the Arrange panel below it.
#[test]
fn a_chip_stays_focused_when_the_arrange_panel_opens() {
    let mut state = one_project_state();
    let mut rig = Rig::new(SIZE);

    // Shell (5, Amendment A2: neither nav tab disables); the 6th
    // reaches the first chip.
    for _ in 0..6 {
        drive(
            &mut rig,
            &mut state,
            Message::Shortcut(ShortcutMessage::FocusNext),
        );
    }
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::filter_needs_help())
    );

    drive(
        &mut rig,
        &mut state,
        Message::Dashboard(crate::message::DashboardMessage::ArrangeToggled),
    );
    assert!(
        state.dashboard_arrange_open,
        "sanity: the panel must now be open"
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::filter_needs_help()),
        "the chip must still be focused once the Arrange panel appears below the toolbar"
    );
}

/// Amendment A2 §2/§4's own last row: the header gains a new leading
/// control (the workspace switcher) once a second workspace exists —
/// a focus on the header's own last control must survive it, proving
/// the wrap reaches the header too, not only the body.
#[test]
fn settings_stays_focused_when_the_switcher_appears() {
    let mut state = one_project_state();
    let mut rig = Rig::new(SIZE);

    // Shell: nav_dashboard, nav_history, refresh, palette, settings
    // (Amendment A2: neither nav tab is ever disabled any more) — the
    // 5th Tab reaches "Settings".
    for _ in 0..5 {
        drive(
            &mut rig,
            &mut state,
            Message::Shortcut(ShortcutMessage::FocusNext),
        );
    }
    assert_eq!(focused_id(&mut rig, &state), Some(ids::shell::settings()));

    state.all_workspaces = vec![
        knotra_vcs::Workspace::new("Main"),
        knotra_vcs::Workspace::new("Second"),
    ];
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::shell::settings()),
        "\"Settings\" must still be focused once the workspace switcher appears before it"
    );
}

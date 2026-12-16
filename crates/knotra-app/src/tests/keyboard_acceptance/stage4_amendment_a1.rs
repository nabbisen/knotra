use super::{Rig, SIZE, drive, drive_new_messages, focused_id, key, type_text};
use crate::config::AppConfig;
use crate::message::{BackgroundMessage, Message, ShortcutMessage};
use crate::state::AppState;
use crate::view::ids;
use iced::advanced::widget::operation;
use iced::advanced::widget::{Id, Operation};
use iced::keyboard::key::Named;
use iced::{Rectangle, mouse};
use knotra_vcs::model::status::{ConflictStatus, RepositoryIdentity, VcsKind, WorkingTreeStatus};
use knotra_vcs::{Project, ProjectId, ProjectStatus, Workspace, WorkspaceStatus};

/// Both projects' own folders are marked missing — RFC-073 A8 handoff
/// D21 moved "no status entry at all" to its own calm `Loading` tier
/// (no row action), so a genuine `NeedsHelp` cause is needed for both
/// to keep "two needs help projects" literally true, with a real
/// `.action` id on each row for the tests that tab to it.
fn two_needs_help_projects(a: &str, b: &str) -> (AppState, ProjectId, ProjectId) {
    let mut state = AppState::new(AppConfig::default());
    let pa = Project::new(a, "/tmp");
    let pb = Project::new(b, "/tmp");
    let (a_id, b_id) = (pa.id.clone(), pb.id.clone());
    state.workspace = Some(Workspace {
        projects: vec![pa, pb],
        ..Workspace::new("Main")
    });
    state.missing_projects.insert(a_id.clone());
    state.missing_projects.insert(b_id.clone());
    state.load_phase = crate::state::LoadPhase::Ready;
    state.config.dashboard_sort = crate::config::DashboardSort::NameAscending;
    (state, a_id, b_id)
}

fn needs_help_status(id: ProjectId, has_conflict: bool) -> ProjectStatus {
    ProjectStatus {
        project_id: id,
        identity: RepositoryIdentity {
            path: "/tmp".into(),
            vcs_kind: VcsKind::Git,
        },
        context: None,
        remote: Default::default(),
        working_tree: WorkingTreeStatus::default(),
        conflict: ConflictStatus {
            has_conflict,
            conflict_count: None,
            detection_unavailable: false,
        },
        refreshed_at: jiff::Timestamp::now(),
        read_error: None,
    }
}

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

/// Row 1 — Review 305's own probe, reproduced directly: Beta and
/// Gamma, both `NeedsHelp`/`MissingPath`, `NameAscending` so Beta
/// sorts before Gamma; ↓ twice reaches Gamma. Alpha is then added —
/// sorting first — the insertion itself, matching the review's own
/// repro exactly (not the "Alpha added and sorted first" sentence
/// paraphrased, the actual case).
///
/// **Seen failing first**, before the fix: real focus landed on
/// Alpha's own name (the control that slid into Gamma's old,
/// position-0-of-2 tree slot once it became position-1-of-3) —
/// confirmed directly by temporarily reverting `focus_belongs_to_
/// reader` to its pre-amendment shape (`Some(now.clone())`
/// unconditionally) and re-running this test, then restoring.
#[test]
fn review_305_probe_alpha_added_and_sorted_first_focus_stays_on_gamma() {
    let (mut state, _beta_id, gamma_id) = two_needs_help_projects("Beta", "Gamma");
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::ArrowDown),
    );
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::ArrowDown),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&gamma_id)),
        "sanity: two ↓ presses under NameAscending must reach Gamma (Beta, then Gamma)"
    );

    state
        .workspace
        .as_mut()
        .unwrap()
        .projects
        .insert(0, Project::new("Alpha", "/tmp"));
    // A no-op message, just to drive one more rebuild/redraw through
    // `Rig`, the same convention every other reorder/removal test in
    // this file uses.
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
        Some(ids::row::name(&gamma_id)),
        "focus must stay on Gamma's own name — not on whatever project now sits where \
         Gamma's row used to be"
    );
}

/// Row 2 — a refresh moves a *different* project into a section
/// above the focused one: Alpha starts `InProgress` (focused), Beta
/// starts `AllSet` (below, collapsed away); a real `BackgroundMessage`
/// then gives Beta a conflict, moving it to `NeedsHelp` — above
/// Alpha's own section. Alpha's own row slides down to make room.
#[test]
fn a_project_inserted_above_the_focused_row_by_a_refresh_leaves_focus_on_its_own_project() {
    let (mut state, alpha_id, beta_id) = two_needs_help_projects("Alpha", "Beta");
    // Both own statuses below, so neither project's folder is
    // actually missing — clear the helper's default, or `path_missing`
    // (checked before status in `classify`) would override them back
    // to `NeedsHelp`/`MissingPath`.
    state.missing_projects.clear();
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![
            in_progress_status(alpha_id.clone()),
            needs_help_status(beta_id.clone(), false),
        ],
        last_refresh: None,
    });
    // Beta: no conflict yet, but `in_progress_status` for Alpha alone
    // leaves Beta with a real, non-conflicted status entry, so it
    // classifies cleanly as `AllSet` instead — matching `AllSet`'s own
    // "clean, no counts" rule (`focus_follows_its_id::in_progress_
    // status`'s own doc comment), not `Loading` (RFC-073 A8 handoff
    // D21's own tier for a project with no status entry at all).
    state.workspace_status.as_mut().unwrap().projects[1] = ProjectStatus {
        project_id: beta_id.clone(),
        identity: RepositoryIdentity {
            path: "/tmp".into(),
            vcs_kind: VcsKind::Git,
        },
        context: None,
        remote: Default::default(),
        working_tree: WorkingTreeStatus::default(),
        conflict: Default::default(),
        refreshed_at: jiff::Timestamp::now(),
        read_error: None,
    };
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::ArrowDown),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&alpha_id)),
        "sanity: with Beta clean (AllSet) and Alpha InProgress, ↓ must focus Alpha, \
         the only NeedsHelp/InProgress row above AllSet's own collapsed section"
    );

    // The refresh lands: Beta now has a real conflict, moving it to
    // NeedsHelp — a section above Alpha's own InProgress.
    drive(
        &mut rig,
        &mut state,
        Message::Background(BackgroundMessage::WorkspaceStatusRefreshed(
            WorkspaceStatus {
                projects: vec![
                    in_progress_status(alpha_id.clone()),
                    needs_help_status(beta_id.clone(), true),
                ],
                last_refresh: None,
            },
        )),
    );

    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&alpha_id)),
        "focus must stay on Alpha's own name, now with Beta's row inserted into a \
         section above it — not on whatever control now sits where Alpha's own row \
         used to be"
    );
}

/// Row 3 — the project above the focused one removed outright: Beta
/// (`NeedsHelp`, above) and Alpha (`InProgress`, focused, below).
/// Removing Beta's own project entirely must leave focus on Alpha.
#[test]
fn the_project_above_the_focused_one_removed_leaves_focus_on_its_own_project() {
    let (mut state, alpha_id, beta_id) = two_needs_help_projects("Alpha", "Beta");
    // Both own statuses below, so neither project's folder is
    // actually missing — clear the helper's default, or Alpha's real
    // `in_progress_status` would be overridden back to `NeedsHelp` by
    // `path_missing` (checked before status in `classify`).
    state.missing_projects.clear();
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![
            in_progress_status(alpha_id.clone()),
            needs_help_status(beta_id.clone(), true),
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
        Some(ids::row::name(&beta_id)),
        "sanity: Beta's own conflict puts it in NeedsHelp, the first section — ↓ must \
         focus Beta first"
    );
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::ArrowDown),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&alpha_id)),
        "sanity: a second ↓ must reach Alpha, the only row in InProgress, the next \
         section after NeedsHelp"
    );

    state
        .workspace
        .as_mut()
        .unwrap()
        .projects
        .retain(|p| p.id != beta_id);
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
        Some(ids::row::name(&alpha_id)),
        "focus must stay on Alpha's own name once Beta — the project that was above \
         it — is gone outright"
    );
}

/// Row 5 — typing in the search box, so the rows change with every
/// key: focus never leaves the field.
#[test]
fn typing_in_the_search_box_never_leaves_the_field() {
    let (mut state, _a_id, _b_id) = two_needs_help_projects("Alpha", "Banana");
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusSearchBare),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::search()),
        "sanity: the bare search shortcut must focus the search field"
    );

    for ch in "Al".chars() {
        state.filter.search_text.push(ch);
        let typed_so_far = state.filter.search_text.clone();
        drive(
            &mut rig,
            &mut state,
            Message::Filter(crate::message::FilterMessage::SearchChanged(
                typed_so_far.clone(),
            )),
        );
        assert_eq!(
            focused_id(&mut rig, &state),
            Some(ids::toolbar::search()),
            "focus must still be in the search field after narrowing the rows to {:?}",
            typed_so_far
        );
    }
}

struct FindBounds {
    target: Id,
    bounds: Option<Rectangle>,
}

impl Operation for FindBounds {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _state: &mut dyn operation::Focusable,
    ) {
        if id == Some(&self.target) {
            self.bounds = Some(bounds);
        }
    }
}

/// A real mouse click, by id — unlike every other interaction in this
/// file, which drives a `Message` or a key, this delivers raw
/// `Event::Mouse` presses directly through `UserInterface::update`,
/// **never through `operate()`** — the one way to reach a text
/// field's own click-to-focus path (`Widget::update`'s own mouse
/// handling) without also setting `FollowsId`'s own `explained` flag,
/// which only a real `operate()`-driven focus change ever sets
/// (`keyed.rs::FollowsId::operate`'s own before/after survey). Row 6
/// needs exactly this: a click that focuses a field *without* an
/// operation explaining it, so only `was_handed_across`'s own
/// position check — not `explained` — can be what keeps it focused.
fn click_id(rig: &mut Rig, state: &mut AppState, target: &Id) {
    let mut ui = super::rebuild(rig, state);
    let mut find = FindBounds {
        target: target.clone(),
        bounds: None,
    };
    ui.operate(&rig.renderer, &mut find);
    let bounds = find
        .bounds
        .unwrap_or_else(|| panic!("{target:?} must be in the tree to click it"));
    rig.cursor = mouse::Cursor::Available(bounds.center());
    let events = [
        iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ];
    let _ = ui.update(
        &events,
        rig.cursor,
        &mut rig.renderer,
        &mut super::clipboard::Null,
        &mut rig.messages,
    );
    super::redraw(rig, &mut ui);
    rig.cache = ui.into_cache();
}

/// Row 6 — a click into the search field (focus without an
/// operation), then a refresh changes the rows: focus stays in the
/// field.
#[test]
fn a_click_into_the_search_field_then_a_refresh_leaves_focus_in_the_field() {
    let (mut state, alpha_id, beta_id) = two_needs_help_projects("Alpha", "Beta");
    let mut rig = Rig::new(SIZE);

    click_id(&mut rig, &mut state, &ids::toolbar::search());
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::search()),
        "sanity: the click must land real focus on the search field, with no \
         `operate()`-driven operation involved at all"
    );

    // A refresh that reorders both projects — Beta gains a conflict
    // (NeedsHelp, now above Alpha's own continuing MissingPath
    // NeedsHelp row, by cause rank) — changing the rows under the
    // still-focused search field.
    drive(
        &mut rig,
        &mut state,
        Message::Background(BackgroundMessage::WorkspaceStatusRefreshed(
            WorkspaceStatus {
                projects: vec![needs_help_status(beta_id.clone(), true)],
                last_refresh: None,
            },
        )),
    );
    let _ = alpha_id;

    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::search()),
        "focus must stay in the search field once the refresh changes the rows \
         beneath it"
    );
}

/// Row 7 — Tab in the same step an insertion also happens: focus is
/// wherever Tab put it, not pulled back by the insertion's own
/// reconciliation in the same redraw.
#[test]
fn tab_in_the_same_step_as_an_insertion_lands_where_tab_put_it() {
    let (mut state, alpha_id, _beta_id) = two_needs_help_projects("Alpha", "Beta");
    let mut rig = Rig::new(SIZE);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::ArrowDown),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::name(&alpha_id)),
        "sanity: ↓ must focus Alpha's own name first"
    );

    // Both take effect in the one redraw this single `drive` step
    // settles: the insertion first (mutated directly on `state`, no
    // message of its own), then Tab, matching `focus_follows_its_id::
    // a_tab_in_the_exact_same_step_a_reorder_happens_is_not_undone_
    // either`'s own established pattern for a reorder.
    state
        .workspace
        .as_mut()
        .unwrap()
        .projects
        .insert(0, Project::new("Aaa", "/tmp"));
    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusNext),
    );

    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::row::action(&alpha_id)),
        "Tab's own move, in the very same step a new project was also inserted \
         above it, must stand — Tab's own real target (Alpha's action, the next \
         tracked id after Alpha's name), not pulled back to Alpha's name by the \
         insertion's own reconciliation"
    );
}

/// RFC-073 A8 handoff Amendment A3 §3 (Review 372 R5): the
/// `a2-crossing/` live captures never actually crossed (the strip said
/// "1 done", shorter than a failed result, and the list kept its own
/// scrollbar below the toolbar throughout) — replaced here by a real
/// `Rig`-driven test, which is stronger than a screenshot: Amendment
/// A2 §3b's own scene (the Demo fixture's six projects, selection
/// mode, `mobile-app` selected, the activity strip's failed result —
/// the same scene `squeeze_guard.rs::scrolling_mode_crosses_mid_
/// typing_at_a_pinned_point` already measures numerically), at
/// 800×600, typing `m`, `o`, `b` one key at a time and then pressing
/// Backspace three times. At every one of the seven steps (focus,
/// then three keystrokes, then three backspaces) this asserts the
/// field's own text, that Search still holds focus, and the scrolling
/// mode — off while the field is empty, on at every non-empty length,
/// since `mobile-app` is the only one of the six project names
/// containing `m`, so the one-row list `squeeze_guard.rs` already
/// measured at `"m"` (578.00 needed over 548.00 available) stays
/// exactly that one row through `"mo"` and `"mob"` too.
///
/// RFC-073 A8 handoff Amendment A4 §1 (Review 373 §3): this test used
/// to send `Message::Filter(FilterMessage::SearchChanged(..))`
/// directly into `app::update`, which exercises message handling, not
/// the field's own key handling (which key produces which character,
/// where the cursor sits) — the "real keystrokes" the doc comment
/// above (and report 241) claimed was not what ran. Every step below
/// now goes through `type_text`/`key`, with each resulting `Message`
/// then run through `drive` exactly as a live frame would —
/// `type_text`/`key` only *produce* the message (`ui.update`);
/// `app::update` is what actually changes `state`. (Amendment A5 §3,
/// Review 374: `typing_in_the_search_box_never_leaves_the_field` above
/// is not itself an example of this raw-event path — it still sends
/// `Message::Filter(FilterMessage::SearchChanged(..))` directly, the
/// same shape this test used to and no longer does.)
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
              Linux CI runner (Task 108 A1 §4)"
)]
fn typing_across_the_a2_section_3b_crossing_keeps_focus_and_flips_the_mode_both_ways() {
    use crate::state::{LatestOpState, RetryAvailability, RetryUnavailableReason};
    use knotra_vcs::model::operation::{
        OperationKind, OperationLog, OperationResult, ProjectOperationOutcome,
        ProjectOperationResult,
    };

    fn demo_fixture_selection_failed_scene() -> AppState {
        let mut state = AppState::new(AppConfig::default());
        let names = [
            "api-gateway",
            "billing-service",
            "docs-site",
            "mobile-app",
            "shared-ui",
            "web-frontend",
        ];
        let mut workspace = Workspace::new("Main");
        workspace.projects = names.iter().map(|n| Project::new(*n, "/tmp")).collect();
        let mobile_app_id = workspace
            .projects
            .iter()
            .find(|p| p.name == "mobile-app")
            .expect("named just above")
            .id
            .clone();
        state.all_workspaces = vec![workspace.clone()];
        state.active_workspace_idx = 0;
        state.workspace = Some(workspace);
        state.load_phase = crate::state::LoadPhase::Ready;
        state.selection.selected_ids.insert(mobile_app_id);
        state.selection_mode = true;
        state.activity.latest = LatestOpState::Completed {
            log: OperationLog {
                result: OperationResult {
                    operation_id: knotra_vcs::OperationId::new(),
                    kind: OperationKind::SmartPull,
                    started_at: jiff::Timestamp::now(),
                    finished_at: jiff::Timestamp::now(),
                    per_project: vec![ProjectOperationResult {
                        project_id: knotra_vcs::ProjectId::new(),
                        project_name: None,
                        outcome: ProjectOperationOutcome::Failed,
                        success: false,
                        skip_reason: None,
                        commands_executed: Vec::new(),
                        stdout: String::new(),
                        stderr: String::new(),
                        exit_code: Some(1),
                        error_message: Some("failed".to_owned()),
                    }],
                    rollback_attempted: false,
                    rollback_succeeded: None,
                },
                recovery_hints: Vec::new(),
            },
            retry: RetryAvailability::Unavailable(RetryUnavailableReason::NoEligibleTargets),
        };
        state
    }

    fn is_scrolling(state: &AppState, logical: iced_test::core::Size) -> bool {
        let mut ui = crate::tests::headless::simulator(crate::view::app_view(state), logical);
        ui.find(ids::body::body_scroll()).is_ok()
    }

    let logical = crate::tests::headless::logical_size_at_zoom(
        iced_test::core::Size::new(800.0, 600.0),
        100.0,
    );
    let mut state = demo_fixture_selection_failed_scene();
    crate::tests::headless::resize(&mut state, logical);
    let mut rig = Rig::new(logical);

    drive(
        &mut rig,
        &mut state,
        Message::Shortcut(ShortcutMessage::FocusSearchBare),
    );
    assert_eq!(
        focused_id(&mut rig, &state),
        Some(ids::toolbar::search()),
        "sanity: the bare search shortcut must focus the search field"
    );
    assert!(
        !is_scrolling(&state, logical),
        "sanity: all six projects visible, empty search, must not be scrolling yet"
    );

    enum Step {
        Type(&'static str),
        Backspace,
    }
    let steps: &[(Step, &str)] = &[
        (Step::Type("m"), "m"),
        (Step::Type("o"), "mo"),
        (Step::Type("b"), "mob"),
        (Step::Backspace, "mo"),
        (Step::Backspace, "m"),
        (Step::Backspace, ""),
    ];
    for (step, expect_text) in steps {
        let before = rig.messages().len();
        match step {
            Step::Type(ch) => type_text(&mut rig, &state, ch),
            Step::Backspace => key(&mut rig, &state, Named::Backspace),
        }
        drive_new_messages(&mut rig, &mut state, before);

        assert_eq!(
            state.filter.search_text, *expect_text,
            "the field's own text must read exactly what was typed/backspaced to"
        );
        assert_eq!(
            focused_id(&mut rig, &state),
            Some(ids::toolbar::search()),
            "focus must still be in the search field at {expect_text:?}"
        );
        let expect_scrolling = !expect_text.is_empty();
        assert_eq!(
            is_scrolling(&state, logical),
            expect_scrolling,
            "at {expect_text:?}, scrolling must be {} — off only while the field is \
             empty, on at every non-empty length (mobile-app is the only match \
             throughout, so the list never regains a second row)",
            expect_scrolling
        );
    }
}

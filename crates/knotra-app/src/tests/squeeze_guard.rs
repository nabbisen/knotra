//! RFC-033 Amendment A6, K2: "a control is never drawn smaller than its own
//! natural size. When room runs out, the scrollable area gives way: the
//! project list, a dialog's body. Controls never shrink."
//!
//! **The gap this closes.** `label_overflow_guard.rs` and
//! `dialog_footer_guard.rs` both already check that a control's bounds lie
//! *wholly inside* the window — but a control iced's own flex layout has
//! compressed below its natural size, rather than pushed off an edge,
//! still reports bounds wholly inside the window (Review 364 K2's own
//! finding: at 1280×720/150%/Japanese, in selection mode after a failed
//! check, the dashboard's own toolbar — the search field, 選択 — squashed
//! to a few px tall while the project list vanished, and separately a
//! filtered dashboard's own 絞り込みを解除 rendered at half height). Both
//! are "inside the window" by that check's own arithmetic; neither is the
//! control's natural size. This is the other half: a control's rendered
//! size, not only its position, must match what it would draw given all
//! the room it wants.
//!
//! **Why it happened (the cause, found live through `gui-session.sh`,
//! reproduced here headlessly to check it directly).** `view.rs::app_view`
//! used to nest `dashboard::view`'s own `Length::Fill` column as one
//! `Shrink`-competing sibling of the selection bar and the activity strip,
//! inside an outer `Length::Fill` column of its own. `iced_core::layout::
//! flex::resolve`'s own first pass lays out every non-fluid (`Shrink`)
//! sibling with `max_main` bounded by whatever is still `available` in the
//! *current* container's own budget, each one in turn — so the selection
//! bar and the activity strip, both `Shrink` at the outer column, each
//! claimed their full natural height from that outer budget before the
//! dashboard's own inner `Length::Fill` column was even measured, which
//! then had to split whatever was left, in its own second, nested
//! `flex::resolve` call, among its own header/toolbar/status — none of
//! which ever has a chance to ask for its natural size once that nested
//! budget runs short, because the nested call's own `Limits::max` is
//! already capped to it. RFC-079's × going to width 0 (Review 358 G1) was
//! the same mechanism, one row over: "two fixes of one symptom mean a
//! class" ([`crate::label_overflow_guard`]'s own Task 122/124 precedent,
//! restated by Review 364 K2 itself).
//!
//! `view/dashboard/mod.rs`'s `view_children` plus `view.rs::app_view`'s own
//! Dashboard branch fix this by flattening: the dashboard's own chrome,
//! the selection bar and the activity strip all become siblings of **one**
//! `flex::resolve` call, with the one scrollable project list as its only
//! `Length::Fill` child — every `Shrink` sibling's own natural height is
//! now measured against the *whole* window's budget, in order, exactly
//! once; only the list ever gives way, down to zero, scrolling.
//!
//! **The guard.** For each [`Scene`] below (a `build: fn() -> AppState`,
//! reached only through types `app::update` itself would produce — never
//! a state no real sequence of messages could reach — plus the set of
//! control ids Review 364 K2 and this amendment's own evidence section
//! name): render the scene once in a window large enough that nothing is
//! constrained (3000×3000 logical) and record each listed control's own
//! natural `(width, height)`; then render the same scene again at every
//! combination of 800×600/1280×720, 100%/150%, en/ja, and require every
//! one of those same controls, if still present at all, to still measure
//! within 0.5px of its own natural size there, and to still lie wholly
//! inside the window (the two checks are independent — a control could
//! pass one and fail the other).
//!
//! **Scenes**, each the fullest state Amendment A6 §2 names:
//! - the dashboard in selection mode, every selection-bar reason showing
//!   at once, after a failed check whose retry is unavailable;
//! - the dashboard with a filter applied and no matches;
//! - the RFC-079 banner in case b (`ConfigRead::Unreadable`), with details
//!   open;
//! - every dialog case `dialog_footer_guard.rs` already builds
//!   ([`crate::tests::dialog_footer_guard::cases_for_squeeze_check`]), so this
//!   guard's own scene list never drifts out of sync with that file's by
//!   keeping a second, hand-written copy.
#![cfg(test)]

use std::collections::HashMap;

use iced::widget::Id;
use iced_test::core::{Rectangle, Size};

use crate::config::AppConfig;
use crate::state::AppState;

struct Scene {
    name: String,
    build: Box<dyn Fn() -> AppState>,
    ids: Vec<Id>,
}

/// RFC-033 Amendment A1's own search-text filter, applied to a dashboard
/// with real projects, so that two of three (named so the filter's
/// substring match keeps exactly those two) are visible and selected,
/// and the third is selected but filtered out — `hidden_count_line`'s own
/// reachable cause, never a selection the view could not otherwise reach.
fn dashboard_selection_scene() -> AppState {
    use crate::state::{LatestOpState, RetryAvailability, RetryUnavailableReason};
    use knotra_vcs::model::operation::{
        OperationKind, OperationLog, OperationResult, ProjectOperationOutcome,
        ProjectOperationResult,
    };
    use knotra_vcs::model::status::{RemoteStatus, RepositoryIdentity, VcsKind};
    use knotra_vcs::{Project, ProjectStatus, Workspace, WorkspaceStatus};

    let mut state = AppState::new(AppConfig::default());

    let keep1 = Project::new("Keep Alpha", "/tmp");
    let keep2 = Project::new("Keep Beta", "/tmp");
    let hide3 = Project::new("Hide Gamma", "/tmp");
    let (keep1_id, keep2_id, hide3_id) = (keep1.id.clone(), keep2.id.clone(), hide3.id.clone());

    let mut workspace = Workspace::new("Main");
    workspace.projects = vec![keep1, keep2, hide3];
    state.all_workspaces = vec![workspace.clone()];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);

    let status_for = |id: knotra_vcs::ProjectId| ProjectStatus {
        project_id: id,
        identity: RepositoryIdentity {
            path: "/tmp".into(),
            vcs_kind: VcsKind::Git,
        },
        context: None,
        remote: RemoteStatus::default(),
        working_tree: Default::default(),
        conflict: Default::default(),
        refreshed_at: jiff::Timestamp::now(),
        read_error: None,
    };
    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![
            status_for(keep1_id.clone()),
            status_for(keep2_id.clone()),
            status_for(hide3_id.clone()),
        ],
        last_refresh: Some(jiff::Timestamp::now()),
    });
    state.load_phase = crate::state::LoadPhase::Ready;
    state.config.dashboard_in_progress_collapsed = false;
    state.config.dashboard_all_set_collapsed = false;

    // Keep1/Keep2 visible and selected; Hide3 selected but filtered out —
    // `hidden_count_line` shows.
    state.filter.search_text = "Keep".to_owned();
    state.selection.selected_ids.insert(keep1_id.clone());
    state.selection.selected_ids.insert(keep2_id.clone());
    state.selection.selected_ids.insert(hide3_id);
    state.selection_mode = true;

    // Neither visible selected project is fetchable, and neither has an
    // upstream — "check for updates: none fetchable" and "get latest: no
    // upstream" both show. Two visible selected (not one) — "change work
    // area: choose one" shows too. All three contextual reasons at once,
    // plus the hidden-count line above: every selection-bar reason this
    // state can show at the same time.
    state.missing_projects.insert(keep1_id);
    state.missing_projects.insert(keep2_id);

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

/// A real search with no match at all — `no_matches`'s own reachable
/// cause (never a dashboard with projects but no filter, which would
/// never reach this branch at all).
fn dashboard_no_matches_scene() -> AppState {
    use knotra_vcs::{Project, Workspace};

    let mut state = AppState::new(AppConfig::default());
    let mut workspace = Workspace::new("Main");
    workspace.projects = vec![Project::new("Anything", "/tmp")];
    state.all_workspaces = vec![workspace.clone()];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);
    state.load_phase = crate::state::LoadPhase::Ready;
    state.filter.search_text = "zzz-matches-nothing".to_owned();

    state
}

/// `dashboard_no_matches_scene` above, with its one project selected and
/// (by the filter) hidden, in selection mode — A10 §2's own point 2/4
/// scene, and Amendment A2 §3c's new squeeze-guard scene: an empty block
/// still drawn, now with the selection bar beside it.
fn dashboard_no_matches_selection_scene() -> AppState {
    let mut state = dashboard_no_matches_scene();
    let project_id = state.workspace.as_ref().expect("built just above").projects[0]
        .id
        .clone();
    state.selection.selected_ids.insert(project_id);
    state.selection_mode = true;
    state
}

/// RFC-033 Amendment A11 §2 (Review 369 P1): a workspace with zero
/// projects — `empty_workspace`'s own reachable cause, the second of the
/// four empty blocks `check_empty_block_position` exercises (the first,
/// `dashboard_no_matches_scene` above, is `no_matches`'s own cause).
fn dashboard_empty_workspace_scene() -> AppState {
    use knotra_vcs::Workspace;

    let mut state = AppState::new(AppConfig::default());
    let workspace = Workspace::new("Main");
    state.all_workspaces = vec![workspace.clone()];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);
    state.load_phase = crate::state::LoadPhase::Ready;

    state
}

/// RFC-033 Amendment A8 §2's fourth pinned point: selection mode with
/// nothing to report — one project, visible, fetchable, with an
/// upstream, selected alone — so the selection bar draws only its
/// command row and the four actions (no hidden-count line, no group
/// reason, no contextual reason: `count == 1`, not busy, fetchable,
/// has an upstream), and the strip is absent entirely (`recent_change`
/// is `None`, `activity.latest` is its own default `Idle`). Returns the
/// project's own id too, since the pinned-point test checks that the
/// list still shows it as a real row.
fn dashboard_selection_no_reasons_scene_with_id() -> (AppState, knotra_vcs::ProjectId) {
    use knotra_vcs::model::status::{RemoteStatus, RepositoryIdentity, VcsKind};
    use knotra_vcs::{Project, ProjectStatus, Workspace, WorkspaceStatus};

    let mut state = AppState::new(AppConfig::default());
    let project = Project::new("Solo", "/tmp");
    let project_id = project.id.clone();

    let mut workspace = Workspace::new("Main");
    workspace.projects = vec![project];
    state.all_workspaces = vec![workspace.clone()];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);

    state.workspace_status = Some(WorkspaceStatus {
        projects: vec![ProjectStatus {
            project_id: project_id.clone(),
            identity: RepositoryIdentity {
                path: "/tmp".into(),
                vcs_kind: VcsKind::Git,
            },
            context: None,
            remote: RemoteStatus {
                ahead: 0,
                behind: 0,
                upstream: Some("origin/main".to_owned()),
            },
            working_tree: Default::default(),
            conflict: Default::default(),
            refreshed_at: jiff::Timestamp::now(),
            read_error: None,
        }],
        last_refresh: Some(jiff::Timestamp::now()),
    });
    state.load_phase = crate::state::LoadPhase::Ready;
    // A clean status (no conflict, no relevant counts, an upstream)
    // classifies `AllSet` — collapsed by default
    // (`AppConfig::default()`'s own `dashboard_all_set_collapsed: true`).
    // Collapsed means not in `visible_project_ids()`, which would make
    // the one selected project count as *hidden* instead of selected —
    // `hidden_count_line` and the busy/choose-one group reason would
    // both show, defeating this scene's own point. Expanded here the
    // same way `dashboard_selection_scene` above already is.
    state.config.dashboard_all_set_collapsed = false;
    state.selection.selected_ids.insert(project_id.clone());
    state.selection_mode = true;

    (state, project_id)
}

fn dashboard_selection_no_reasons_scene() -> AppState {
    dashboard_selection_no_reasons_scene_with_id().0
}

/// RFC-079's own case b (`ConfigRead::Unreadable`), details open — the one
/// state that draws every one of the banner's own actions at once (Show
/// details toggled to "Hide details", Read again, Use default settings,
/// Dismiss).
fn startup_banner_case_b_scene() -> AppState {
    let mut state = AppState::new(AppConfig::default());
    state.config_read = crate::config::ConfigRead::Unreadable("parse error at line 3".to_owned());
    state.startup_banner_details_open = true;
    state
}

fn scenes() -> Vec<Scene> {
    use crate::view::ids;

    let mut scenes = vec![
        Scene {
            name: "dashboard selection mode, every reason, failed check".to_owned(),
            build: Box::new(dashboard_selection_scene),
            ids: vec![
                ids::toolbar::search(),
                ids::toolbar::select_mode(),
                ids::selection_bar::exit(),
                ids::selection_bar::tag(),
            ],
        },
        Scene {
            name: "dashboard, filter applied, no matches".to_owned(),
            build: Box::new(dashboard_no_matches_scene),
            ids: vec![ids::toolbar::search(), ids::toolbar::clear_filters()],
        },
        Scene {
            name: "dashboard, filter applied, no matches, selection mode".to_owned(),
            build: Box::new(dashboard_no_matches_selection_scene),
            ids: vec![
                ids::toolbar::search(),
                ids::toolbar::clear_filters(),
                ids::selection_bar::exit(),
            ],
        },
        Scene {
            name: "dashboard, workspace with no projects".to_owned(),
            build: Box::new(dashboard_empty_workspace_scene),
            ids: vec![ids::empty::add_first_project()],
        },
        Scene {
            name: "dashboard selection mode, no reasons, no strip".to_owned(),
            build: Box::new(dashboard_selection_no_reasons_scene),
            ids: vec![
                ids::toolbar::search(),
                ids::selection_bar::exit(),
                ids::selection_bar::fetch(),
                ids::selection_bar::pull(),
                ids::selection_bar::tag(),
                ids::selection_bar::switch(),
            ],
        },
        Scene {
            name: "startup banner, case b, details open".to_owned(),
            build: Box::new(startup_banner_case_b_scene),
            ids: vec![
                ids::startup_banner::show_details(),
                ids::startup_banner::read_again(),
                ids::startup_banner::use_defaults(),
                ids::startup_banner::dismiss(),
            ],
        },
    ];

    for (name, build, ids) in crate::tests::dialog_footer_guard::cases_for_squeeze_check() {
        scenes.push(Scene {
            name: format!("dialog: {name}"),
            build: Box::new(build),
            ids,
        });
    }

    scenes
}

/// Per-locale: a label's own natural width depends on its language, so
/// "natural" only means anything compared against the same language's own
/// render — comparing a Japanese real render against an English natural
/// one is not a squeeze, it is two different strings.
fn natural_sizes(scene: &Scene, locale: knotra_ui::i18n::Locale) -> HashMap<Id, Size> {
    let natural = Size::new(3000.0, 3000.0);
    let mut state = (scene.build)();
    state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
    state.width_mode = crate::view::dashboard::WidthMode::from_width(natural.width);
    state.window_width = natural.width;
    state.window_height = natural.height;

    let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), natural);
    scene
        .ids
        .iter()
        .filter_map(|id| {
            ui.find(id.clone())
                .ok()
                .map(|target| (id.clone(), target.bounds().size()))
        })
        .collect()
}

/// RFC-033 Amendment A8 §2 rule 1: the real measurement the mode decision
/// is built on, for one point of the matrix — the same
/// [`crate::view::dashboard::Piece`] closures `view.rs::app_view` itself
/// probes (`dashboard::pieces`, plus `selection_bar::view`/
/// `activity_strip::view`/`shell::view`, the three pieces outside that
/// module), each measured independently here through
/// `crate::tests::headless::simulator` — the project's own known-good harness,
/// not the production widget's own internal probing code — so a bug
/// shared between the two could not silently agree with itself.
///
/// RFC-033 Amendment A9 §1 (Review 367 L1): `fixed_sum` is a plain sum of
/// the pieces' own natural heights, kept only for the `Display` line below
/// — it is *not* what `expected_scrolling` is computed from, because the
/// real column puts `dashboard::BODY_SPACING` between every child and a
/// plain sum leaves that out. `combined` is the real decision input: the
/// fixed pieces and the list's own minimum, laid out as one probe column
/// with that same named spacing constant, then measured as a whole — the
/// amendment's own "preferred" method, so nothing drawn is left out of the
/// sum by construction rather than by a hand-added `spacing × (n − 1)`.
struct ScrollMeasurement {
    shell: f32,
    header: f32,
    banner: f32,
    toolbar: f32,
    selection_bar: f32,
    activity_strip: f32,
    status: f32,
    list_min: f32,
    available: f32,
    fixed_sum: f32,
    combined: f32,
    expected_scrolling: bool,
}

impl std::fmt::Display for ScrollMeasurement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "shell={:.2} header={:.2} banner={:.2} toolbar={:.2} selection_bar={:.2} \
             activity_strip={:.2} status={:.2} list_min={:.2} fixed_sum={:.2} combined={:.2} \
             available={:.2} expected_scrolling={}",
            self.shell,
            self.header,
            self.banner,
            self.toolbar,
            self.selection_bar,
            self.activity_strip,
            self.status,
            self.list_min,
            self.fixed_sum,
            self.combined,
            self.available,
            self.expected_scrolling
        )
    }
}

/// `piece_height`'s own probe window height — tall enough that no real
/// piece's natural height comes close to it, so a piece that measures
/// this tall (or near it) was not measuring its own content at all (see
/// `check_no_piece_fills_its_probe`, just below).
const PROBE_HEIGHT: f32 = 6000.0;

/// A piece's own natural height at a real width, through
/// `crate::tests::headless::simulator` — wrapped in a throwaway `container`
/// only so the measurement has an `Id` of its own to read the bounds
/// back from; the container's own padding is zero, so this adds nothing
/// to the number.
fn piece_height(element: iced::Element<'_, crate::message::Message>, width: f32) -> f32 {
    let probe = Id::new("squeeze_guard.piece_probe");
    let boxed: iced::Element<'_, crate::message::Message> = iced::widget::container(element)
        .id(probe.clone())
        .width(iced::Length::Fixed(width))
        .into();
    let mut ui = crate::tests::headless::simulator(boxed, Size::new(width, PROBE_HEIGHT));
    ui.find(probe)
        .expect("a freshly-wrapped container is always findable by its own id")
        .bounds()
        .height
}

/// RFC-033 Amendment A10 §1 (Review 368 N1): a class guard, not a check
/// for any one piece — every probe `measure_scroll_decision` takes goes
/// through `piece_height`, above, at a fixed `PROBE_HEIGHT`-tall window.
/// A piece that reports (within 0.5px of) that same height was not
/// measuring its own content; it was measuring the probe window itself
/// (N1's own empty-list blocks did exactly this, before Amendment A10's
/// fix — probed with an unbounded height in production and this bounded-
/// but-huge one here, a `Length::Fill` block just reports back whatever
/// height it was offered). Checked generally, across every piece this
/// function measures, so a different piece doing the same thing in the
/// future is caught the same way, not only the one case already found.
fn check_no_piece_fills_its_probe(m: &ScrollMeasurement) -> Vec<String> {
    [
        ("header", m.header),
        ("banner", m.banner),
        ("toolbar", m.toolbar),
        ("selection_bar", m.selection_bar),
        ("activity_strip", m.activity_strip),
        ("status", m.status),
        ("list_min", m.list_min),
        ("combined", m.combined),
    ]
    .into_iter()
    .filter(|(_, height)| *height + 0.5 >= PROBE_HEIGHT)
    .map(|(name, height)| {
        format!(
            "{name} measured {height:.2}, as tall as its own {PROBE_HEIGHT:.0}px probe window \
             — it was probably measuring that window, not its own content"
        )
    })
    .collect()
}

/// RFC-033 Amendment A8 §2 rule 1, computed fresh for one `state` at one
/// window size: whether the dashboard body *should* scroll, by the same
/// rule `view.rs::app_view` itself applies — fixed parts' natural heights
/// plus the list's own minimum, against the body's own available height
/// (the window, minus the shell bar, measured here rather than assumed).
fn measure_scroll_decision(
    state: &AppState,
    mode: crate::view::dashboard::WidthMode,
    window_width: f32,
    window_height: f32,
) -> ScrollMeasurement {
    let p = crate::view::dashboard::pieces(state, mode);
    let header = piece_height((p.header)(), window_width);
    let banner = p
        .banner
        .as_ref()
        .map(|piece| piece_height(piece(), window_width))
        .unwrap_or(0.0);
    let toolbar = p
        .toolbar
        .as_ref()
        .map(|piece| piece_height(piece(), window_width))
        .unwrap_or(0.0);
    let status = p
        .status
        .as_ref()
        .map(|piece| piece_height(piece(), window_width))
        .unwrap_or(0.0);
    let list_min = piece_height((p.list_min)(), window_width);
    let selection_bar = crate::view::selection_bar::view(state, mode)
        .map(|el| piece_height(el, window_width))
        .unwrap_or(0.0);
    let activity_strip = crate::view::activity_strip::view(state)
        .map(|el| piece_height(el, window_width))
        .unwrap_or(0.0);
    let shell = piece_height(crate::view::shell::view(state), window_width);

    let available = window_height - shell;
    // Kept only for the `Display` line — not what `expected_scrolling` is
    // computed from. See the struct's own doc comment (Review 367 L1).
    let fixed_sum = header + banner + toolbar + selection_bar + activity_strip + status;

    // RFC-033 Amendment A9 §1: one probe column, the list's minimum plus
    // every fixed piece, built with `dashboard::BODY_SPACING` — the same
    // named constant `view.rs::app_view`'s own real column uses — then
    // measured as a whole. Rebuilding each piece here (rather than
    // reusing the ones already measured individually above) costs
    // nothing but a second render and keeps this probe a real,
    // independently-laid-out column rather than a borrowed `Element`.
    let mut probe_children: Vec<iced::Element<'_, crate::message::Message>> =
        vec![(p.list_min)(), (p.header)()];
    if let Some(piece) = &p.banner {
        probe_children.push(piece());
    }
    if let Some(piece) = &p.toolbar {
        probe_children.push(piece());
    }
    if let Some(el) = crate::view::selection_bar::view(state, mode) {
        probe_children.push(el);
    }
    if let Some(el) = crate::view::activity_strip::view(state) {
        probe_children.push(el);
    }
    if let Some(piece) = &p.status {
        probe_children.push(piece());
    }
    let combined = piece_height(
        iced::widget::column(probe_children)
            .spacing(crate::view::dashboard::BODY_SPACING)
            .into(),
        window_width,
    );

    ScrollMeasurement {
        shell,
        header,
        banner,
        toolbar,
        selection_bar,
        activity_strip,
        status,
        list_min,
        available,
        fixed_sum,
        combined,
        expected_scrolling: combined > available,
    }
}

/// Review 364 K2: a control must keep its own natural size at every real
/// window the handoff's own matrix names, not only stay inside it.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the Linux \
              CI runner (Task 108 A1 §4) — the widths this guard measures would be some other \
              font's on macOS/Windows"
)]
fn no_control_is_drawn_smaller_than_its_natural_size() {
    let mut failures: Vec<String> = Vec::new();
    let mut mode_failures: Vec<String> = Vec::new();
    let mut checked = 0usize;
    let mut scenes_with_at_least_one_control = 0usize;

    for scene in scenes() {
        let mut scene_had_a_control = false;

        for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            let natural = natural_sizes(&scene, locale);
            if !natural.is_empty() {
                scene_had_a_control = true;
            }

            for &zoom in &[100.0_f32, 150.0_f32] {
                for &(physical_w, physical_h) in &[(800.0_f32, 600.0_f32), (1280.0_f32, 720.0_f32)]
                {
                    let mut state = (scene.build)();
                    state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
                    let logical = crate::tests::headless::logical_size_at_zoom(
                        Size::new(physical_w, physical_h),
                        zoom,
                    );
                    state.width_mode = crate::view::dashboard::WidthMode::from_width(logical.width);
                    state.window_width = logical.width;
                    state.window_height = logical.height;

                    let context = format!(
                        "{}: locale={locale:?} zoom={zoom}% physical={physical_w}x{physical_h} \
                         logical={logical:?}",
                        scene.name
                    );

                    let mut ui =
                        crate::tests::headless::simulator(crate::view::app_view(&state), logical);

                    let has_list_scroll = ui.find(crate::view::ids::body::list_scroll()).is_ok();
                    let has_body_scroll = ui.find(crate::view::ids::body::body_scroll()).is_ok();
                    let scrolling = has_body_scroll;

                    // RFC-033 Amendment A9 §2 (Review 367 L2): exactly one
                    // of the body's two mutually-exclusive scrollables
                    // exists at a time — on every screen, not only the
                    // dashboard, since `ids::body` never applies outside
                    // it either way and this is cheap to check everywhere.
                    if has_list_scroll == has_body_scroll {
                        mode_failures.push(format!(
                            "{context}: list_scroll present={has_list_scroll} body_scroll \
                             present={has_body_scroll} — exactly one must exist"
                        ));
                    }

                    // RFC-033 Amendment A8 §2 rule 1: the dashboard body's
                    // scrolling mode must be on if and only if the real
                    // measurement says it does not fit — checked for
                    // every scene, dashboard-screen ones only (a dialog
                    // case's own underlying screen may not be the
                    // dashboard at all, in which case this mechanism
                    // never engages on either side, nothing to compare).
                    if matches!(state.screen, crate::state::Screen::Dashboard) {
                        let measurement = measure_scroll_decision(
                            &state,
                            state.width_mode,
                            logical.width,
                            logical.height,
                        );
                        if measurement.expected_scrolling != scrolling {
                            mode_failures.push(format!(
                                "{context}: observed scrolling={scrolling}, expected \
                                 {}  ({measurement})",
                                measurement.expected_scrolling
                            ));
                        }

                        // RFC-033 Amendment A10 §1 (Review 368 N1): at
                        // this same matrix point, no piece the decision
                        // above was computed from may itself have been
                        // measured as tall as its own probe window.
                        for failure in check_no_piece_fills_its_probe(&measurement) {
                            mode_failures.push(format!("{context}: {failure}"));
                        }

                        // RFC-033 Amendment A9 §1 (Review 367 L1): not
                        // scrolling must mean the list kept at least its
                        // own minimum — read from the real, rendered
                        // `list_scroll` here, never recomputed, so a
                        // formula that agrees with itself on both sides
                        // cannot hide a real squeeze (A7 §2 rule 2).
                        if !scrolling {
                            match ui.find(crate::view::ids::body::list_scroll()) {
                                Ok(target) => {
                                    let height = target.bounds().height;
                                    if height + 0.5 < measurement.list_min {
                                        mode_failures.push(format!(
                                            "{context}: not scrolling, but list_scroll's \
                                             rendered height {height:.2} is below its own \
                                             minimum {:.2} ({measurement})",
                                            measurement.list_min
                                        ));
                                    }
                                }
                                Err(_) => mode_failures.push(format!(
                                    "{context}: not scrolling, but list_scroll was not found \
                                     at all"
                                )),
                            }
                        }

                        // RFC-033 Amendment A11 §2 (Review 369 P1): any
                        // empty block drawn at this point must have its
                        // button (`add_first_project`; RFC-073 A8 handoff
                        // §4 removed the no-matches block's own
                        // `clear_filters` — the welcome/placeholder/
                        // no-matches blocks have no button of their own
                        // and are simply not found below) horizontally
                        // centred in the full window width, in either
                        // mode — checked by the button's own id alone,
                        // independent of whether the block's own
                        // `ids::empty::block()` wrapper (added by this
                        // same amendment, so a check against an *older*
                        // commit's code, which never sets that id, must
                        // still be able to run this half) is found at
                        // all.
                        for button_id in [crate::view::ids::empty::add_first_project()] {
                            let Ok(target) = ui.find(button_id.clone()) else {
                                continue;
                            };
                            let b = target.bounds();
                            let button_center_x = b.x + b.width / 2.0;
                            let window_center_x = logical.width / 2.0;
                            if (button_center_x - window_center_x).abs() > 0.5 {
                                mode_failures.push(format!(
                                    "{context}: empty block's button {button_id:?} centre x \
                                     {button_center_x:.2} is not the window's own centre x \
                                     {window_center_x:.2} (bounds {b:?})"
                                ));
                            }
                        }

                        // Amendment A2 §3c (Review 371 Q2): the no-matches
                        // block lost its own button (RFC-073 A8 handoff
                        // §4, W6), so the button-only check above no
                        // longer reaches it at all — on a deliberate
                        // mutation setting its own `align_x(Start)`, the
                        // sentence moved 248px to the left edge and no
                        // other check failed. Read the block's own
                        // `ids::empty::block()` wrapper instead, in both
                        // modes, for every empty block that is drawn —
                        // this is the check that catches that regression.
                        if let Ok(block) = ui.find(crate::view::ids::empty::block()) {
                            let b = block.bounds();
                            let block_center_x = b.x + b.width / 2.0;
                            let window_center_x = logical.width / 2.0;
                            if (block_center_x - window_center_x).abs() > 0.5 {
                                mode_failures.push(format!(
                                    "{context}: empty block centre x {block_center_x:.2} is \
                                     not the window's own centre x {window_center_x:.2} \
                                     (bounds {b:?}, scrolling={scrolling})"
                                ));
                            }
                        }

                        // Not scrolling, the *block itself* (not just its
                        // button — the text above the button is not
                        // necessarily the same width) must also be
                        // vertically centred in the list's own area
                        // (`list_scroll`'s own rendered bounds).
                        // Scrolling, the block must lie wholly inside the
                        // scrollable's own content width (never drawn
                        // outside it horizontally). Both need the block's
                        // own `ids::empty::block()` wrapper to find the
                        // whole block, not only its button.
                        if let Ok(block) = ui.find(crate::view::ids::empty::block()) {
                            let block_bounds = block.bounds();

                            if scrolling {
                                if block_bounds.x < -0.5
                                    || block_bounds.x + block_bounds.width > logical.width + 0.5
                                {
                                    mode_failures.push(format!(
                                        "{context}: empty block bounds {block_bounds:?} lie \
                                         outside the scrollable's own content width 0..{:.2}",
                                        logical.width
                                    ));
                                }
                            } else if let Ok(list) = ui.find(crate::view::ids::body::list_scroll())
                            {
                                let list_bounds = list.bounds();
                                let block_center_y = block_bounds.y + block_bounds.height / 2.0;
                                let list_center_y = list_bounds.y + list_bounds.height / 2.0;
                                if (block_center_y - list_center_y).abs() > 0.5 {
                                    mode_failures.push(format!(
                                        "{context}: empty block centre y {block_center_y:.2} \
                                         is not list_scroll's own centre y {list_center_y:.2} \
                                         (block {block_bounds:?}, list_scroll {list_bounds:?})"
                                    ));
                                }
                            }
                        }
                    }

                    for id in &scene.ids {
                        let Some(&expected) = natural.get(id) else {
                            // Not every id exists in every scene (a dialog
                            // case's own leading action, say) — nothing to
                            // compare it against, and nothing wrong either.
                            continue;
                        };
                        let Ok(target) = ui.find(id.clone()) else {
                            // A disabled `*_maybe` control is not
                            // findable by its own `Id` at all (this
                            // crate's own `make_control` doc comment,
                            // `dialog_footer_guard.rs`'s module doc) —
                            // "every control that is still present"
                            // (Amendment A6 §2) does not reach one that
                            // was never a Tab stop to begin with.
                            continue;
                        };
                        checked += 1;
                        let b: Rectangle = target.bounds();

                        if (b.width - expected.width).abs() > 0.5
                            || (b.height - expected.height).abs() > 0.5
                        {
                            failures.push(format!(
                                "{context} id={id:?}: natural {expected:?} vs rendered \
                                 {:.2}x{:.2} (squeezed)",
                                b.width, b.height
                            ));
                        }

                        // A7 §3's placement rule: not scrolling, wholly
                        // inside the window as before; scrolling, wholly
                        // inside the scrollable's own content bounds (no
                        // upper bound on y — the content, by definition,
                        // extends however far it needs to and the window
                        // only ever shows a slice of it) and still wholly
                        // inside the window's own width.
                        let fits = b.x >= -0.5
                            && b.y >= -0.5
                            && b.x + b.width <= logical.width + 0.5
                            && (scrolling || b.y + b.height <= logical.height + 0.5);
                        if !fits {
                            failures.push(format!(
                                "{context} id={id:?}: bounds {b:?} (scrolling={scrolling}) do \
                                 not lie wholly inside the window"
                            ));
                        }
                    }
                }
            }
        }

        assert!(
            scene_had_a_control,
            "{}: not one of its own named controls was found at the natural (3000×3000) size \
             in either language — the scene itself is unreachable, or every id named for it \
             is wrong",
            scene.name
        );
        scenes_with_at_least_one_control += 1;
    }

    assert!(
        scenes_with_at_least_one_control > 0,
        "the matrix must check at least one scene"
    );
    assert!(checked > 0, "the matrix must check at least one control");
    eprintln!(
        "squeeze_guard: checked {checked} controls across {scenes_with_at_least_one_control} \
         scenes"
    );
    assert!(
        failures.is_empty(),
        "{} of {checked} checks failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert!(
        mode_failures.is_empty(),
        "{} scrolling-mode mismatches:\n{}",
        mode_failures.len(),
        mode_failures.join("\n")
    );
}

/// RFC-033 Amendment A8 §2's own four pinned points — each found by
/// instrument below, not assumed, so a probe wrong in the same way on
/// both sides of a comparison could not still agree with itself (A8 §2's
/// own reasoning for pinning these at all; A7 §3's own "853×480: off"
/// was exactly that kind of agreement, found wrong by Review 366).
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the Linux \
              CI runner (Task 108 A1 §4)"
)]
fn scrolling_mode_matches_the_four_pinned_points() {
    /// `list_scroll_height` is `Some` only when `list_scroll` was found —
    /// RFC-033 Amendment A9 §1/§2 (Review 367 L1/L2): every call site
    /// below checks it, rather than only the four points the handoff's
    /// own prose names, since the instrument is already in hand here.
    struct Rendered {
        observed_scrolling: bool,
        has_list_scroll: bool,
        list_scroll_height: Option<f32>,
        measurement: ScrollMeasurement,
        logical: Size,
    }

    fn render_and_measure(mut state: AppState, physical: Size, zoom: f32) -> Rendered {
        let logical = crate::tests::headless::logical_size_at_zoom(physical, zoom);
        state.width_mode = crate::view::dashboard::WidthMode::from_width(logical.width);
        state.window_width = logical.width;
        state.window_height = logical.height;
        let measurement =
            measure_scroll_decision(&state, state.width_mode, logical.width, logical.height);
        let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), logical);
        let observed_scrolling = ui.find(crate::view::ids::body::body_scroll()).is_ok();
        let list_scroll = ui.find(crate::view::ids::body::list_scroll()).ok();
        Rendered {
            observed_scrolling,
            has_list_scroll: list_scroll.is_some(),
            list_scroll_height: list_scroll.map(|t| t.bounds().height),
            measurement,
            logical,
        }
    }

    /// RFC-033 Amendment A9 §1/§2, checked at every pinned point: exactly
    /// one of `list_scroll`/`body_scroll` exists, and when not scrolling,
    /// `list_scroll`'s own rendered height is at least the list's minimum.
    fn check_shape(label: &str, r: &Rendered, mismatches: &mut Vec<String>) {
        if r.has_list_scroll == r.observed_scrolling {
            mismatches.push(format!(
                "{label}: list_scroll present={} body_scroll present={} — exactly one must \
                 exist",
                r.has_list_scroll, r.observed_scrolling
            ));
        }
        if !r.observed_scrolling {
            match r.list_scroll_height {
                Some(height) if height + 0.5 >= r.measurement.list_min => {}
                Some(height) => mismatches.push(format!(
                    "{label}: not scrolling, but list_scroll's rendered height {height:.2} is \
                     below its own minimum {:.2}",
                    r.measurement.list_min
                )),
                None => mismatches.push(format!(
                    "{label}: not scrolling, but list_scroll was not found at all"
                )),
            }
        }
    }

    let mut mismatches: Vec<String> = Vec::new();

    // Points 1 and 2: the full selection-bar scene, at 533×400 and
    // 853×480 — both pinned "on".
    for &(label, physical, zoom) in &[
        (
            "full selection bar, 533x400 (800x600 @150%)",
            Size::new(800.0, 600.0),
            150.0_f32,
        ),
        (
            "full selection bar, 853x480 (1280x720 @150%)",
            Size::new(1280.0, 720.0),
            150.0_f32,
        ),
    ] {
        let r = render_and_measure(dashboard_selection_scene(), physical, zoom);
        eprintln!(
            "PINNED {label}: logical={:?} observed={} {}",
            r.logical, r.observed_scrolling, r.measurement
        );
        if !r.measurement.expected_scrolling || !r.observed_scrolling {
            mismatches.push(format!(
                "{label}: expected on, measured expected_scrolling={}, observed={} \
                 ({})",
                r.measurement.expected_scrolling, r.observed_scrolling, r.measurement
            ));
        }
        check_shape(label, &r, &mut mismatches);
    }

    // Point 3: the full selection-bar scene, 1280×720 @100%, both
    // languages — pinned "off".
    for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let mut state = dashboard_selection_scene();
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        let label = format!("full selection bar, 1280x720 @100% locale={locale:?}");
        let r = render_and_measure(state, Size::new(1280.0, 720.0), 100.0);
        eprintln!(
            "PINNED {label}: logical={:?} observed={} {}",
            r.logical, r.observed_scrolling, r.measurement
        );
        if r.measurement.expected_scrolling || r.observed_scrolling {
            mismatches.push(format!(
                "{label}: expected off, measured expected_scrolling={}, observed={} ({})",
                r.measurement.expected_scrolling, r.observed_scrolling, r.measurement
            ));
        }
        check_shape(&label, &r, &mut mismatches);
    }

    // Point 4: selection mode, no selection-bar reasons, no strip,
    // 853×480 — pinned "off", with the list keeping at least its one
    // real row as a Tab stop.
    {
        let label = "no reasons, no strip, 853x480";
        let (mut state, project_id) = dashboard_selection_no_reasons_scene_with_id();
        let logical = crate::tests::headless::logical_size_at_zoom(Size::new(1280.0, 720.0), 150.0);
        state.width_mode = crate::view::dashboard::WidthMode::from_width(logical.width);
        state.window_width = logical.width;
        state.window_height = logical.height;
        let measurement =
            measure_scroll_decision(&state, state.width_mode, logical.width, logical.height);
        let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), logical);
        let observed_scrolling = ui.find(crate::view::ids::body::body_scroll()).is_ok();
        let list_scroll = ui.find(crate::view::ids::body::list_scroll()).ok();
        let r = Rendered {
            observed_scrolling,
            has_list_scroll: list_scroll.is_some(),
            list_scroll_height: list_scroll.map(|t| t.bounds().height),
            measurement,
            logical,
        };

        eprintln!(
            "PINNED {label}: logical={:?} observed={} {}",
            r.logical, r.observed_scrolling, r.measurement
        );
        if r.measurement.expected_scrolling || r.observed_scrolling {
            mismatches.push(format!(
                "{label}: expected off, measured expected_scrolling={}, observed={} ({})",
                r.measurement.expected_scrolling, r.observed_scrolling, r.measurement
            ));
        }
        check_shape(label, &r, &mut mismatches);

        if ui.find(crate::view::ids::row::name(&project_id)).is_err() {
            mismatches.push(format!(
                "{label}: the list's one real row is not a Tab stop — Amendment A8 §2's own \
                 'keeping at least one row' did not hold"
            ));
        }
    }

    assert!(
        mismatches.is_empty(),
        "{} of 4 pinned points disagree with instrument measurement:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

/// RFC-033 Amendment A8 §2 rule 3: "the threshold comes from the numbers,
/// not a round number you pick" — the threshold here is computed from
/// the full selection-bar scene's own real measurement at a fixed width
/// (853.33, the same width as the second pinned point above), then
/// checked 2px below (on) and 2px above (off).
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the Linux \
              CI runner (Task 108 A1 §4)"
)]
fn scrolling_mode_flips_at_its_own_measured_threshold() {
    let width = 853.3333_f32;
    let mode = crate::view::dashboard::WidthMode::from_width(width);
    let probe_state = {
        let mut s = dashboard_selection_scene();
        s.width_mode = mode;
        s
    };
    // `window_height` only feeds `available`/`expected_scrolling` below —
    // every other field is height-independent, so any placeholder works
    // here; the threshold is derived from `shell`/`combined` directly,
    // not from this call's own `expected_scrolling`.
    //
    // RFC-033 Amendment A9 §1 (Review 367 L1, L3): `m.combined` already
    // counts the real column's own spacing (`measure_scroll_decision`'s
    // own probe column) — `m.fixed_sum + m.list_min` alone, this test's
    // own prior formula, left it out, by the same amount production's
    // decision did, so the two self-consistently agreed on a threshold
    // 16px too low to tell this amendment's own 15px point apart (below).
    let m = measure_scroll_decision(&probe_state, mode, width, 10_000.0);
    let threshold_height = m.shell + m.combined;
    eprintln!("TRANSITION width={width} threshold_height={threshold_height} ({m})");

    // RFC-033 Amendment A9 §1: `threshold_height` above is already the
    // *corrected* threshold — the one that counts `dashboard::BODY_SPACING
    // * (children - 1)` (4px × 4 gaps = 16px for this scene). `1114527`'s
    // own uncorrected formula (`m.fixed_sum + m.list_min`, no gaps) sits
    // exactly 16px below it — so a window 15px below *this* threshold is
    // still 1px short of that uncorrected one: on `1114527`'s own
    // production code, such a window reads "fits" (not scrolling) while
    // the list is still squeezed below its own minimum — "today's gap
    // band" Review 367 L1 found. -2px (inside the same band) was already
    // checked; -15px checks the band's far edge, 1px short of safe on the
    // unfixed code.
    for &(delta, expect) in &[
        (-15.0_f32, true),
        (-2.0_f32, true),
        (1.0_f32, false),
        (2.0_f32, false),
    ] {
        let height = threshold_height + delta;
        let mut state = dashboard_selection_scene();
        state.width_mode = mode;
        state.window_width = width;
        state.window_height = height;
        let logical = Size::new(width, height);
        let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), logical);
        let observed_scrolling = ui.find(crate::view::ids::body::body_scroll()).is_ok();
        let list_scroll = ui.find(crate::view::ids::body::list_scroll()).ok();
        let has_list_scroll = list_scroll.is_some();
        eprintln!(
            "TRANSITION height={height:.2} (threshold{delta:+.1}) observed={observed_scrolling}"
        );
        assert_eq!(
            observed_scrolling, expect,
            "at width={width}, height={height:.2} (the measured threshold \
             {threshold_height:.2} {delta:+.1}px), scrolling mode should be {expect}"
        );

        // RFC-033 Amendment A9 §2 (Review 367 L2): exactly one of the two
        // scrollables, at every point on this transition, not only the
        // two pinned ends.
        assert_ne!(
            has_list_scroll, observed_scrolling,
            "at height={height:.2} (threshold{delta:+.1}), list_scroll present={has_list_scroll} \
             and body_scroll present={observed_scrolling} — exactly one must exist"
        );

        // RFC-033 Amendment A9 §1 (Review 367 L1): not scrolling must
        // mean the list kept at least its own minimum, read from the
        // real rendered `list_scroll` — the defect this amendment fixes
        // showed up exactly here, at the 15px point, on `1114527`.
        if !observed_scrolling {
            let list_scroll_height = list_scroll.expect("checked present above").bounds().height;
            assert!(
                list_scroll_height + 0.5 >= m.list_min,
                "at height={height:.2} (threshold{delta:+.1}), not scrolling, but list_scroll's \
                 rendered height {list_scroll_height:.2} is below its own minimum {:.2}",
                m.list_min
            );
        }
    }
}

/// RFC-033 Amendment A10 §1 (Review 368 N1): three new pinned points,
/// each found with this same instrument before being pinned here (the
/// amendment's own requirement — none of these were guessed). Points 1
/// and 2 cover the two emptying-scene cases the amendment names, both
/// pinned "off" by the amendment's own prose; point 3's expected value
/// was deliberately left open ("whatever the numbers say; paste them")
/// — pinned here to exactly what this instrument measured against the
/// fix, so a future regression is still caught even though no one
/// predicted the number by hand.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the Linux \
              CI runner (Task 108 A1 §4)"
)]
fn scrolling_mode_matches_the_a10_pinned_points() {
    fn render_and_measure(
        mut state: AppState,
        physical: Size,
        zoom: f32,
    ) -> (bool, ScrollMeasurement) {
        let logical = crate::tests::headless::logical_size_at_zoom(physical, zoom);
        state.width_mode = crate::view::dashboard::WidthMode::from_width(logical.width);
        state.window_width = logical.width;
        state.window_height = logical.height;
        let measurement =
            measure_scroll_decision(&state, state.width_mode, logical.width, logical.height);
        let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), logical);
        let observed_scrolling = ui.find(crate::view::ids::body::body_scroll()).is_ok();
        (observed_scrolling, measurement)
    }

    fn check_off(label: &str, r: (bool, ScrollMeasurement), mismatches: &mut Vec<String>) {
        let (observed, m) = r;
        eprintln!("PINNED {label}: observed={observed} {m}");
        if m.expected_scrolling || observed {
            mismatches.push(format!(
                "{label}: expected off, measured expected_scrolling={}, observed={observed} \
                 ({m})",
                m.expected_scrolling
            ));
        }
    }

    let mut mismatches: Vec<String> = Vec::new();

    // Point 1: filter matches nothing, no selection mode, 1280x720 @100%,
    // both languages.
    for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let mut state = dashboard_no_matches_scene();
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        let r = render_and_measure(state, Size::new(1280.0, 720.0), 100.0);
        check_off(
            &format!("A10 point 1, no matches, 1280x720 @100%, locale={locale:?}"),
            r,
            &mut mismatches,
        );
    }

    // Point 2: the same scene, in selection mode, with the one project
    // selected and (by the filter) hidden, 1280x720 @100%.
    {
        let r = render_and_measure(
            dashboard_no_matches_selection_scene(),
            Size::new(1280.0, 720.0),
            100.0,
        );
        check_off(
            "A10 point 2, no matches, selection mode, selected hidden, 1280x720 @100%",
            r,
            &mut mismatches,
        );
    }

    // Point 3: filter matches nothing, 800x600 @150% (logical 533.33x400)
    // — RFC-073 A8 handoff §4 (W6) removed the block's own Clear filters
    // button; Amendment A2 §3a confirmed this moved the point from "on"
    // to "off": measured here as 284.60 needed over 348.00 available.
    {
        let label = "A10 point 3, no matches, 800x600 @150%";
        let state = dashboard_no_matches_scene();
        let r = render_and_measure(state, Size::new(800.0, 600.0), 150.0);
        check_off(label, r, &mut mismatches);
    }

    // Point 4 (Amendment A2 §3a): point 2's scene, at 800x600 @150% — an
    // empty block is still pinned while scrolling. Measured 503.40 needed
    // over 348.00 available.
    {
        let label = "A10 point 4, no matches, selection mode, selected hidden, 800x600 @150%";
        let (observed, m) = render_and_measure(
            dashboard_no_matches_selection_scene(),
            Size::new(800.0, 600.0),
            150.0,
        );
        eprintln!("PINNED {label}: observed={observed} {m}");
        if !m.expected_scrolling || !observed {
            mismatches.push(format!(
                "{label}: expected on (as measured), measured expected_scrolling={}, \
                 observed={observed} ({m})",
                m.expected_scrolling
            ));
        }
    }

    assert!(
        mismatches.is_empty(),
        "{} of 4 A10 pinned points disagree with instrument measurement:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

/// RFC-033 Amendment A10 §2 (Review 368 N2), rewritten by Amendment A2
/// §3b: the old no-selection-mode crossing stopped crossing once W6
/// turned the no-matches point itself "off" (stop-report 238; Review 371
/// Q1) — pinning `("mobile-apx", false)` there would leave a test named
/// "crosses" in which nothing crosses. This crossing instead comes from
/// the Demo fixture's six projects at 800x600 @100% (not 150%), in
/// selection mode with `mobile-app` selected, with the activity strip
/// showing the same failed result `dashboard_selection_scene` shows
/// (Amendment A2's own words): search text empty leaves every project
/// visible (not scrolling, 529.00 needed over 548.00 available);
/// typing `m` narrows the list to matches and the mode flips on (578.00
/// needed over 548.00 available). Both values are asserted, and so is
/// that the two search texts actually land on different modes — the
/// live capture (evidence, not this test) types `mob` then backspaces it
/// through `gui-session.sh`, in this same scene and window, and checks
/// focus and text survive the crossing both ways.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the Linux \
              CI runner (Task 108 A1 §4)"
)]
fn scrolling_mode_crosses_mid_typing_at_a_pinned_point() {
    use crate::state::{LatestOpState, RetryAvailability, RetryUnavailableReason};
    use knotra_vcs::model::operation::{
        OperationKind, OperationLog, OperationResult, ProjectOperationOutcome,
        ProjectOperationResult,
    };
    use knotra_vcs::{Project, Workspace};

    fn demo_fixture_scene() -> AppState {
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
        state.all_workspaces = vec![workspace.clone()];
        state.active_workspace_idx = 0;
        state.workspace = Some(workspace);
        state.load_phase = crate::state::LoadPhase::Ready;
        state
    }

    /// Amendment A2 §3b: selection mode, `mobile-app` selected, and the
    /// activity strip's failed result — copied from
    /// `dashboard_selection_scene` above, the only other scene that
    /// builds this exact `LatestOpState`.
    fn demo_fixture_selection_failed_scene() -> AppState {
        let mut state = demo_fixture_scene();
        let mobile_app_id = state
            .workspace
            .as_ref()
            .expect("built just above")
            .projects
            .iter()
            .find(|p| p.name == "mobile-app")
            .expect("demo_fixture_scene always names mobile-app")
            .id
            .clone();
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

    let mut mismatches: Vec<String> = Vec::new();

    for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let mut observed_by_text: HashMap<&str, bool> = HashMap::new();

        for (search_text, expect_scrolling) in [("", false), ("m", true)] {
            let mut state = demo_fixture_selection_failed_scene();
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            state.filter.search_text = search_text.to_owned();
            let logical =
                crate::tests::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 100.0);
            state.width_mode = crate::view::dashboard::WidthMode::from_width(logical.width);
            state.window_width = logical.width;
            state.window_height = logical.height;
            let m =
                measure_scroll_decision(&state, state.width_mode, logical.width, logical.height);
            let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), logical);
            let observed = ui.find(crate::view::ids::body::body_scroll()).is_ok();
            eprintln!(
                "A10 crossing locale={locale:?} search={search_text:?}: observed={observed} {m}"
            );
            observed_by_text.insert(search_text, observed);
            if m.expected_scrolling != expect_scrolling || observed != expect_scrolling {
                mismatches.push(format!(
                    "locale={locale:?} search={search_text:?}: expected {expect_scrolling}, \
                     measured expected_scrolling={}, observed={observed} ({m})",
                    m.expected_scrolling
                ));
            }
        }

        if observed_by_text.get("") == observed_by_text.get("m") {
            mismatches.push(format!(
                "locale={locale:?}: the two search texts did not cross — both observed \
                 scrolling={:?}",
                observed_by_text.get("")
            ));
        }
    }

    assert!(
        mismatches.is_empty(),
        "{} mismatch(es) at the A10 §2 crossing point:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

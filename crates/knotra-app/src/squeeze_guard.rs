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
//!   ([`crate::dialog_footer_guard::cases_for_squeeze_check`]), so this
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
            ids: vec![ids::toolbar::search(), ids::empty::clear_filters()],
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

    for (name, build, ids) in crate::dialog_footer_guard::cases_for_squeeze_check() {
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

    let mut ui = crate::headless::simulator(crate::view::app_view(&state), natural);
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
/// `crate::headless::simulator` — the project's own known-good harness,
/// not the production widget's own internal probing code — so a bug
/// shared between the two could not silently agree with itself.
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
    expected_scrolling: bool,
}

impl std::fmt::Display for ScrollMeasurement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "shell={:.2} header={:.2} banner={:.2} toolbar={:.2} selection_bar={:.2} \
             activity_strip={:.2} status={:.2} list_min={:.2} fixed_sum={:.2} available={:.2} \
             expected_scrolling={}",
            self.shell,
            self.header,
            self.banner,
            self.toolbar,
            self.selection_bar,
            self.activity_strip,
            self.status,
            self.list_min,
            self.fixed_sum,
            self.available,
            self.expected_scrolling
        )
    }
}

/// A piece's own natural height at a real width, through
/// `crate::headless::simulator` — wrapped in a throwaway `container`
/// only so the measurement has an `Id` of its own to read the bounds
/// back from; the container's own padding is zero, so this adds nothing
/// to the number.
fn piece_height(element: iced::Element<'_, crate::message::Message>, width: f32) -> f32 {
    let probe = Id::new("squeeze_guard.piece_probe");
    let boxed: iced::Element<'_, crate::message::Message> = iced::widget::container(element)
        .id(probe.clone())
        .width(iced::Length::Fixed(width))
        .into();
    let mut ui = crate::headless::simulator(boxed, Size::new(width, 6000.0));
    ui.find(probe)
        .expect("a freshly-wrapped container is always findable by its own id")
        .bounds()
        .height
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
    let fixed_sum = header + banner + toolbar + selection_bar + activity_strip + status;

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
        expected_scrolling: fixed_sum + list_min > available,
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
                    let logical = crate::headless::logical_size_at_zoom(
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

                    let mut ui = crate::headless::simulator(crate::view::app_view(&state), logical);

                    let scrolling = ui.find(crate::view::ids::body::body_scroll()).is_ok();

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
    fn render_and_measure(
        mut state: AppState,
        physical: Size,
        zoom: f32,
    ) -> (bool, ScrollMeasurement, Size) {
        let logical = crate::headless::logical_size_at_zoom(physical, zoom);
        state.width_mode = crate::view::dashboard::WidthMode::from_width(logical.width);
        state.window_width = logical.width;
        state.window_height = logical.height;
        let measurement =
            measure_scroll_decision(&state, state.width_mode, logical.width, logical.height);
        let mut ui = crate::headless::simulator(crate::view::app_view(&state), logical);
        let observed = ui.find(crate::view::ids::body::body_scroll()).is_ok();
        (observed, measurement, logical)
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
        let (observed, measurement, logical) =
            render_and_measure(dashboard_selection_scene(), physical, zoom);
        eprintln!("PINNED {label}: logical={logical:?} observed={observed} {measurement}");
        if !measurement.expected_scrolling || !observed {
            mismatches.push(format!(
                "{label}: expected on, measured expected_scrolling={}, observed={observed} \
                 ({measurement})",
                measurement.expected_scrolling
            ));
        }
    }

    // Point 3: the full selection-bar scene, 1280×720 @100%, both
    // languages — pinned "off".
    for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let mut state = dashboard_selection_scene();
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        let (observed, measurement, logical) =
            render_and_measure(state, Size::new(1280.0, 720.0), 100.0);
        eprintln!(
            "PINNED full selection bar, 1280x720 @100% locale={locale:?}: logical={logical:?} \
             observed={observed} {measurement}"
        );
        if measurement.expected_scrolling || observed {
            mismatches.push(format!(
                "full selection bar, 1280x720 @100% locale={locale:?}: expected off, measured \
                 expected_scrolling={}, observed={observed} ({measurement})",
                measurement.expected_scrolling
            ));
        }
    }

    // Point 4: selection mode, no selection-bar reasons, no strip,
    // 853×480 — pinned "off", with the list keeping at least its one
    // real row as a Tab stop.
    {
        let (mut state, project_id) = dashboard_selection_no_reasons_scene_with_id();
        let logical = crate::headless::logical_size_at_zoom(Size::new(1280.0, 720.0), 150.0);
        state.width_mode = crate::view::dashboard::WidthMode::from_width(logical.width);
        state.window_width = logical.width;
        state.window_height = logical.height;

        let measurement =
            measure_scroll_decision(&state, state.width_mode, logical.width, logical.height);
        let mut ui = crate::headless::simulator(crate::view::app_view(&state), logical);
        let observed = ui.find(crate::view::ids::body::body_scroll()).is_ok();

        eprintln!(
            "PINNED no reasons, no strip, 853x480: logical={logical:?} observed={observed} \
             {measurement}"
        );
        if measurement.expected_scrolling || observed {
            mismatches.push(format!(
                "no reasons, no strip, 853x480: expected off, measured expected_scrolling={}, \
                 observed={observed} ({measurement})",
                measurement.expected_scrolling
            ));
        }

        if ui.find(crate::view::ids::row::name(&project_id)).is_err() {
            mismatches.push(
                "no reasons, no strip, 853x480: the list's one real row is not a Tab stop — \
                 Amendment A8 §2's own 'keeping at least one row' did not hold"
                    .to_owned(),
            );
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
    // here; the threshold is derived from `shell`/`fixed_sum`/`list_min`
    // directly, not from this call's own `expected_scrolling`.
    let m = measure_scroll_decision(&probe_state, mode, width, 10_000.0);
    let threshold_height = m.shell + m.fixed_sum + m.list_min;
    eprintln!("TRANSITION width={width} threshold_height={threshold_height} ({m})");

    for &(delta, expect) in &[(-2.0_f32, true), (2.0_f32, false)] {
        let height = threshold_height + delta;
        let mut state = dashboard_selection_scene();
        state.width_mode = mode;
        state.window_width = width;
        state.window_height = height;
        let logical = Size::new(width, height);
        let mut ui = crate::headless::simulator(crate::view::app_view(&state), logical);
        let observed = ui.find(crate::view::ids::body::body_scroll()).is_ok();
        eprintln!("TRANSITION height={height:.2} (threshold{delta:+.1}) observed={observed}");
        assert_eq!(
            observed, expect,
            "at width={width}, height={height:.2} (the measured threshold {threshold_height:.2} \
             {delta:+.1}px), scrolling mode should be {expect}"
        );
    }
}

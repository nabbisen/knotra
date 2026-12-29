//! RFC-033 Amendment A2 §1's own test requirements that
//! [`super::tests`]'s generic natural-size/containment walk does not
//! itself check: the *shown string* at specific points of its own
//! measured table — plus, RFC-033 Amendment A3 §3, the full
//! no-exclusions matrix a later review found an earlier verification
//! pass of this same amendment had quietly left one case out of.

#![cfg(test)]

use std::collections::HashMap;

use iced_test::core::Size;
use knotra_ui::i18n::Locale;

use crate::config::AppConfig;
use crate::state::AppState;
use crate::view::dashboard::WidthMode;
use crate::view::ids;
use crate::view::shell::status_shown_and_tooltip;

fn with_locale(mut state: AppState, locale: Locale) -> AppState {
    state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
    state
}

fn one_workspace(name: &str) -> AppState {
    use knotra_vcs::Workspace;

    let mut state = AppState::new(AppConfig::default());
    let workspace = Workspace::new(name);
    state.all_workspaces = vec![workspace.clone()];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);
    state.load_phase = crate::state::LoadPhase::Ready;
    state
}

fn two_workspaces(name: &str) -> AppState {
    use knotra_vcs::Workspace;

    let mut state = AppState::new(AppConfig::default());
    let workspace = Workspace::new(name);
    let other = Workspace::new("Other");
    state.all_workspaces = vec![workspace.clone(), other];
    state.active_workspace_idx = 0;
    state.workspace = Some(workspace);
    state.load_phase = crate::state::LoadPhase::Ready;
    state
}

/// RFC-033 Amendment A2 §1's own measured table, rows 1-2: `customer-
/// projects`, with room to spare at 1280×720 — shown in full, never cut,
/// in either interface language. The old heuristic cut this to
/// `customer…`/`custo…` even with about 700px of the header still empty
/// (the defect this amendment's own table names) — checked by instrument
/// (`ui.find`, an *exact* text match — `iced_selector`'s own `Selector`
/// impl for `&str`), not merely by reading the fixed name back.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the Linux \
              CI runner"
)]
fn customer_projects_shows_in_full_at_1280x720_100_percent() {
    for &locale in &[Locale::En, Locale::Ja] {
        let mut state = with_locale(one_workspace("customer-projects"), locale);
        let logical = Size::new(1280.0, 720.0);
        crate::tests::headless::resize(&mut state, logical);

        let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), logical);
        assert!(
            ui.find("customer-projects").is_ok(),
            "locale={locale:?}: `customer-projects` must show in full at 1280x720/100% -- there \
             is room for all of it"
        );
    }
}

/// As [`customer_projects_shows_in_full_at_1280x720_100_percent`], for
/// Amendment A2 §1's own CJK stress row (`請求書発行システム一覧`), two
/// workspaces (the button variant) — the same name the table's own
/// 800×600/150% row shows correctly cut; at 1280×720/100% there is
/// enough room for it to show whole instead.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the Linux \
              CI runner"
)]
fn japanese_project_list_name_shows_in_full_at_1280x720_100_percent() {
    for &locale in &[Locale::En, Locale::Ja] {
        let mut state = with_locale(two_workspaces("請求書発行システム一覧"), locale);
        let logical = Size::new(1280.0, 720.0);
        crate::tests::headless::resize(&mut state, logical);

        let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), logical);
        assert!(
            ui.find("請求書発行システム一覧").is_ok(),
            "locale={locale:?}: `請求書発行システム一覧` must show in full at 1280x720/100% -- \
             there is room for all of it"
        );
    }
}

/// RFC-033 Amendment A3 §3's own test names, in letters: a short name
/// (`Main`), the table's own named prose name, the 60-letter stress case,
/// and the CJK stress case — every one of them, this time, not just the
/// ones a prior pass happened to pick.
fn amendment_a3_names() -> Vec<String> {
    vec![
        "Main".to_owned(),
        "customer-projects".to_owned(),
        "W".repeat(60),
        "請求書発行システム一覧".to_owned(),
    ]
}

/// RFC-033 Amendment A3 §3's own window/zoom matrix: 800×600, 1100×720,
/// 1280×720; all four zoom steps.
fn amendment_a3_physical_sizes() -> [Size; 3] {
    [
        Size::new(800.0, 600.0),
        Size::new(1100.0, 720.0),
        Size::new(1280.0, 720.0),
    ]
}

const AMENDMENT_A3_ZOOMS: [f32; 4] = [100.0, 115.0, 130.0, 150.0];

/// Dashboard, History, Refresh, Palette and Settings's own width at
/// 3000px — always the Wide band, so every one of them (Dashboard/
/// History unconditionally; Refresh/Palette/Settings only there) renders
/// its full icon+label form. Built once per language and reused across
/// every matrix point below: `shell.rs`'s own header does not depend on
/// the workspace name or count for these five ids' own widths, so
/// re-measuring per case would cost the same answer every time.
fn header_natural_widths(locale: Locale) -> HashMap<iced::widget::Id, f32> {
    let natural = Size::new(3000.0, 3000.0);
    let mut state = with_locale(two_workspaces("natural-width-probe"), locale);
    crate::tests::headless::resize(&mut state, natural);

    let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), natural);
    [
        ids::shell::nav_dashboard(),
        ids::shell::nav_history(),
        ids::shell::refresh(),
        ids::shell::palette(),
        ids::shell::settings(),
    ]
    .into_iter()
    .filter_map(|id| {
        ui.find(id.clone())
            .ok()
            .map(|target| (id, target.bounds().width))
    })
    .collect()
}

/// Every header control but the workspace name/switcher has a known,
/// exact width at any given point: 44px (`BUTTON_HEIGHT`, the compact
/// icon button's own fixed width) for Refresh/Palette/Settings in the
/// compact band, else its own width at 3000px (`natural_widths`,
/// `header_natural_widths`'s own return value) — Dashboard and History
/// always the latter, since they have no compact form at all. A width
/// outside that, either way, is a squeeze. Replaces the former "at least
/// as wide as tall" proxy, which passed a button squeezed to less than
/// half its own natural width as long as it was not squeezed below a
/// square. Returns the failure message instead of asserting directly,
/// so a caller can collect every failing case across its own matrix into
/// one list, rather than stopping at the first.
fn assert_not_squeezed(
    id: &iced::widget::Id,
    target_bounds: iced::Rectangle,
    natural_widths: &HashMap<iced::widget::Id, f32>,
    width_mode: WidthMode,
    context: &str,
) -> Option<String> {
    let width = target_bounds.width;
    let is_header_cluster_button = *id == ids::shell::refresh()
        || *id == ids::shell::palette()
        || *id == ids::shell::settings();
    let expected_width = if is_header_cluster_button && width_mode == WidthMode::Compact {
        knotra_ui::widget::BUTTON_HEIGHT
    } else {
        *natural_widths
            .get(id)
            .unwrap_or_else(|| panic!("{context}: no natural width cached for id={id:?}"))
    };
    ((width - expected_width).abs() > 0.5).then(|| {
        format!("{context}: id={id:?} rendered width {width:.2}, expected {expected_width:.2} -- squeezed")
    })
}

/// RFC-033 Amendment A3 §3, case (a) and (c) together: "every header
/// control keeps its natural size" (fails against the unfixed A2 code —
/// Settings squeezed to 6-28px wide while refreshing, at 800×600/150%,
/// either language) and "the name shown is identical whether refreshing
/// or not" (rule 1). Both are checked at every point of the handoff's own
/// window × zoom × locale × workspace-count × name matrix, refreshing and
/// not, with no point left out the way an earlier, narrower matrix did.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the Linux \
              CI runner"
)]
fn every_header_control_keeps_natural_size_and_the_name_never_changes_with_refresh() {
    let mut failures: Vec<String> = Vec::new();
    for &locale in &[Locale::En, Locale::Ja] {
        let natural_widths = header_natural_widths(locale);
        for name in amendment_a3_names() {
            for &workspace_count in &[1usize, 2usize] {
                for &physical in &amendment_a3_physical_sizes() {
                    for &zoom in &AMENDMENT_A3_ZOOMS {
                        let logical = crate::tests::headless::logical_size_at_zoom(physical, zoom);
                        let width_mode = WidthMode::from_width(logical.width);
                        let name_id = if workspace_count > 1 {
                            ids::shell::workspace_switcher()
                        } else {
                            ids::shell::workspace_name()
                        };

                        let mut bounds_by_refreshing = [None; 2];
                        for (slot, &refreshing) in [false, true].iter().enumerate() {
                            let mut state = with_locale(
                                if workspace_count > 1 {
                                    two_workspaces(&name)
                                } else {
                                    one_workspace(&name)
                                },
                                locale,
                            );
                            state.is_refreshing = refreshing;
                            crate::tests::headless::resize(&mut state, logical);

                            let mut ui = crate::tests::headless::simulator(
                                crate::view::app_view(&state),
                                logical,
                            );
                            let context = format!(
                                "name={name:?} workspaces={workspace_count} locale={locale:?} \
                                 physical={physical:?} zoom={zoom} refreshing={refreshing}"
                            );

                            for id in [
                                ids::shell::nav_dashboard(),
                                ids::shell::nav_history(),
                                ids::shell::palette(),
                                ids::shell::settings(),
                            ] {
                                let target = ui.find(id.clone()).unwrap_or_else(|e| {
                                    panic!("{context}: id={id:?} not found: {e}")
                                });
                                if let Some(failure) = assert_not_squeezed(
                                    &id,
                                    target.bounds(),
                                    &natural_widths,
                                    width_mode,
                                    &context,
                                ) {
                                    failures.push(failure);
                                }
                            }
                            // `shell.refresh` is left out while refreshing: it is
                            // disabled then (`on_press == None`), and `ui.find`
                            // cannot locate a *disabled* control by its own `Id`
                            // at all (`dialog_footer_guard.rs`'s own doc comment
                            // already names this `iced_test` constraint).
                            if !refreshing {
                                let id = ids::shell::refresh();
                                let target = ui.find(id.clone()).unwrap_or_else(|e| {
                                    panic!("{context}: id={id:?} not found: {e}")
                                });
                                if let Some(failure) = assert_not_squeezed(
                                    &id,
                                    target.bounds(),
                                    &natural_widths,
                                    width_mode,
                                    &context,
                                ) {
                                    failures.push(failure);
                                }
                            }

                            let name_target = ui.find(name_id.clone()).unwrap_or_else(|e| {
                                panic!("{context}: id={name_id:?} not found: {e}")
                            });
                            bounds_by_refreshing[slot] = Some(name_target.bounds());
                        }

                        let (Some(not_refreshing), Some(refreshing)) =
                            (bounds_by_refreshing[0], bounds_by_refreshing[1])
                        else {
                            unreachable!("both slots are always filled above");
                        };
                        assert!(
                            (not_refreshing.x - refreshing.x).abs() < 0.01
                                && (not_refreshing.y - refreshing.y).abs() < 0.01
                                && (not_refreshing.width - refreshing.width).abs() < 0.01
                                && (not_refreshing.height - refreshing.height).abs() < 0.01,
                            "name={name:?} workspaces={workspace_count} locale={locale:?} \
                             physical={physical:?} zoom={zoom}: the name's own id rendered at \
                             {not_refreshing:?} while not refreshing but {refreshing:?} while \
                             refreshing -- rule 1 requires these to be identical (the name's own \
                             budget must never read the status text's width)"
                        );
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} squeeze failure(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// RFC-033 Amendment A3 §3, case (b) / Amendment A4 §2 "The first
/// frame": the same "no control is squeezed" check, starting from a
/// freshly-constructed `AppState` that has never received a
/// `Message::WindowResized` at all — a non-100% saved zoom squeezes the
/// very first frame, before `main.rs`'s own `.scale_factor` hook or any
/// resize message has had a chance to divide the zoom back out.
///
/// **Amendment A4's own correction:** the predecessor of this test drew
/// the page at `state.window_width`/`window_height` — the very value
/// `AppState::new_with_paths`'s own fix is meant to seed correctly. On
/// unfixed code that value is simply the raw, un-zoom-divided
/// `INITIAL_WINDOW_SIZE` default (1100×720 regardless of zoom) — wide,
/// with ample room, so the predecessor test could never fail whether or
/// not the fix was present: an incorrectly-seeded value that is too
/// *generous* can never produce a squeeze. Fixed by computing the
/// expected logical size independently
/// ([`crate::tests::headless::logical_size_at_zoom`], the same formula
/// `AppState::new_with_paths`'s own fix and the real `main.rs`
/// scale-factor hook both use) for every zoom step, and checking two
/// things: (1) that `AppState::new`'s own seeded
/// `window_width`/`window_height`/`width_mode` really do equal that
/// independently-computed value — a direct, non-tautological check of
/// the fix itself, which fails immediately against unfixed code at
/// every zoom but 100% — and (2) that the header, drawn at that
/// independently-computed size (never at `state.window_width`), is not
/// squeezed.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the Linux \
              CI runner"
)]
fn first_frame_before_any_resize_is_not_squeezed_at_any_saved_zoom() {
    use knotra_vcs::Workspace;

    let mut failures: Vec<String> = Vec::new();
    for &locale in &[Locale::En, Locale::Ja] {
        let natural_widths = header_natural_widths(locale);
        for &zoom in &AMENDMENT_A3_ZOOMS {
            let config = AppConfig {
                zoom_percent: zoom as u16,
                ..AppConfig::default()
            };
            let mut state = AppState::new(config);
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            let workspace = Workspace::new("customer-projects");
            let other = Workspace::new("Other");
            state.all_workspaces = vec![workspace.clone(), other];
            state.active_workspace_idx = 0;
            state.workspace = Some(workspace);
            state.load_phase = crate::state::LoadPhase::Ready;
            // Deliberately no `headless::resize` call: this state's own
            // `window_width`/`window_height`/`width_mode` are exactly
            // what `AppState::new` seeded them to, nothing more.

            let expected_logical = crate::tests::headless::logical_size_at_zoom(
                crate::state::INITIAL_WINDOW_SIZE,
                zoom,
            );
            let context = format!("locale={locale:?} zoom={zoom}% first frame, no resize yet");

            // The direct check: does `AppState::new`'s own seeding really
            // compute the zoom-divided size, rather than something this
            // test merely assumes? Fails against unfixed code (raw,
            // un-zoom-divided `INITIAL_WINDOW_SIZE`) at every zoom but
            // 100%.
            assert!(
                (state.window_width - expected_logical.width).abs() < 0.01
                    && (state.window_height - expected_logical.height).abs() < 0.01,
                "{context}: AppState::new seeded window_width/window_height as \
                 {:?}x{:?}, expected {expected_logical:?} (INITIAL_WINDOW_SIZE divided by the \
                 saved zoom, computed independently here, never read off `state` itself)",
                state.window_width,
                state.window_height
            );
            assert_eq!(
                state.width_mode,
                crate::view::dashboard::WidthMode::from_width(expected_logical.width),
                "{context}: width_mode must be seeded from the same, independently-computed \
                 logical width"
            );

            // The rendering check: draw the header at the independently-
            // computed size — never at `state.window_width`, which is
            // the very value checked above and not a trustworthy render
            // target in its own right.
            let mut ui =
                crate::tests::headless::simulator(crate::view::app_view(&state), expected_logical);

            for id in [
                ids::shell::workspace_switcher(),
                ids::shell::nav_dashboard(),
                ids::shell::nav_history(),
                ids::shell::refresh(),
                ids::shell::palette(),
                ids::shell::settings(),
            ] {
                let target = ui
                    .find(id.clone())
                    .unwrap_or_else(|e| panic!("{context}: id={id:?} not found: {e}"));
                if id == ids::shell::workspace_switcher() {
                    continue; // the name's own width is allowed to truncate; see precedent above.
                }
                if let Some(failure) = assert_not_squeezed(
                    &id,
                    target.bounds(),
                    &natural_widths,
                    crate::view::dashboard::WidthMode::from_width(expected_logical.width),
                    &context,
                ) {
                    failures.push(failure);
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} squeeze failure(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// RFC-033 Amendment A3 §3, case (d): where "Refreshing…" has no room to
/// show as the header's own status text, the refresh button's own
/// tooltip carries the same message instead — never simply dropped.
/// Exercised directly against [`status_shown_and_tooltip`] (pulled out of
/// `shell.rs`'s own `view` for exactly this), with hand-picked numbers,
/// rather than needing to simulate a real tooltip hover.
#[test]
fn refresh_tooltip_carries_the_checking_label_when_status_text_has_no_room() {
    // Plenty of leftover slack: the status text shows, the button's own
    // tooltip is left at its usual text.
    assert_eq!(
        status_shown_and_tooltip(true, 80.0, 200.0),
        (true, false),
        "status text fits in the leftover slack -- it should show, and the refresh button's own \
         tooltip should not be overridden"
    );
    // No leftover slack at all: the status text cannot show, so the
    // refresh button's own tooltip must carry the same message instead.
    assert_eq!(
        status_shown_and_tooltip(true, 80.0, 10.0),
        (false, true),
        "status text does not fit in the leftover slack -- it must not show, and the refresh \
         button's own tooltip must carry the same message instead"
    );
    // Not refreshing at all: neither the status text nor the tooltip
    // override ever appear, regardless of leftover slack.
    assert_eq!(
        status_shown_and_tooltip(false, 80.0, 10.0),
        (false, false),
        "not refreshing -- the status text must not show and the refresh button's own tooltip \
         must not be overridden, regardless of leftover slack"
    );
    assert_eq!(
        status_shown_and_tooltip(false, 80.0, 200.0),
        (false, false),
        "not refreshing -- the status text must not show and the refresh button's own tooltip \
         must not be overridden, even with plenty of leftover slack"
    );
    // The exact boundary: leftover slack equal to the candidate's own
    // width still counts as fitting ("left, its gap included -- never
    // cut", rule 2's own wording, read as "fits" meaning "at least as
    // wide as", not "strictly wider than").
    assert_eq!(
        status_shown_and_tooltip(true, 80.0, 80.0),
        (true, false),
        "leftover slack exactly equal to the candidate's own width still counts as fitting"
    );
}

/// RFC-033 Amendment A3 rule 5: "the number of texts measured must not
/// grow with the name's length" — a 300-letter name must not cost
/// meaningfully more `measure()` calls than a 4-letter one. Counted, per
/// the handoff's own instruction, never timed.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the Linux \
              CI runner"
)]
fn texts_measured_does_not_grow_with_the_name_s_length() {
    let count_for = |name: &str| -> usize {
        let mut state = with_locale(two_workspaces(name), Locale::En);
        let logical = Size::new(1100.0, 720.0);
        crate::tests::headless::resize(&mut state, logical);

        crate::view::measured_responsive::reset_measure_count();
        let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), logical);
        // Force the layout pass this instrument counts through, the same
        // way every other test in this file already does by calling
        // `find` right after constructing the simulator.
        let _ = ui.find(ids::shell::settings());
        crate::view::measured_responsive::measure_count()
    };

    let short = count_for("Main");
    let long = count_for(&"W".repeat(300));
    assert!(
        long <= short + 15,
        "measuring a 300-letter name cost {long} measure() calls vs {short} for a 4-letter one \
         -- rule 5 requires this to stay roughly flat (halving the search range each round), \
         never growing with the name's own length"
    );
    assert!(
        long <= 30,
        "a 300-letter name cost {long} measure() calls -- expected at most about two dozen (the \
         nine fixed sibling probes, plus roughly a dozen adaptive name candidates from the \
         binary search), never one call per candidate letter the way probing every `keep` up \
         front did"
    );
}

/// RFC-033 Amendment A4 §2 "The name": the handoff's own named
/// regression pins (§1's own table) — before this amendment, each of
/// these cut the name just to spell out a full (icon+label) cluster it
/// should never have gotten in the compact band; now passing once rule
/// 4 is decided by `WidthMode` alone.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the Linux \
              CI runner"
)]
fn the_name_shows_in_full_at_the_handoffs_own_table_widths() {
    // (physical, zoom, name, workspace_count) -- the handoff's own
    // table: 1100x720@150% -> 733px header, "Main"/2 workspaces; 800x600
    // @115% -> 696px, "customer-projects"/1; 800x600@100% -> 800px,
    // "customer-projects"/2.
    let cases: [(Size, f32, &str, usize); 3] = [
        (Size::new(1100.0, 720.0), 150.0, "Main", 2),
        (Size::new(800.0, 600.0), 115.0, "customer-projects", 1),
        (Size::new(800.0, 600.0), 100.0, "customer-projects", 2),
    ];

    for &(physical, zoom, name, workspace_count) in &cases {
        let logical = crate::tests::headless::logical_size_at_zoom(physical, zoom);
        let mut state = if workspace_count > 1 {
            two_workspaces(name)
        } else {
            one_workspace(name)
        };
        crate::tests::headless::resize(&mut state, logical);

        let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), logical);
        assert!(
            ui.find(name).is_ok(),
            "name={name:?} workspaces={workspace_count} physical={physical:?} zoom={zoom}% \
             logical={logical:?}: must show in full now that rule 4 is decided by WidthMode \
             alone, never by the name's own length"
        );
    }
}

/// RFC-033 Amendment A5 §2: a window narrower than `knotra` asks for
/// (800×600 at least — a tiling window manager may ignore that) must
/// still draw a header, not panic. At 300px even the name's own bare "…"
/// candidate may not fit its budget; rule 5's binary search still ends
/// at `keep = 0` rather than looping or asserting (see `view/shell.rs`'s
/// own comment on the binary search).
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the Linux \
              CI runner"
)]
fn the_header_is_drawn_at_300px_without_a_panic() {
    let logical = Size::new(300.0, 600.0);
    for &locale in &[Locale::En, Locale::Ja] {
        for &workspace_count in &[1usize, 2usize] {
            let mut state = with_locale(
                if workspace_count > 1 {
                    two_workspaces("customer-projects")
                } else {
                    one_workspace("customer-projects")
                },
                locale,
            );
            crate::tests::headless::resize(&mut state, logical);
            let _ = crate::tests::headless::simulator(crate::view::app_view(&state), logical);
        }
    }
}

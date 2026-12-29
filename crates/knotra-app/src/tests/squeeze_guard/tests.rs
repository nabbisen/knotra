use std::collections::HashMap;

use iced_test::core::{Rectangle, Size};

use crate::config::AppConfig;
use crate::state::AppState;

use super::fixtures::{
    Scene, ScrollMeasurement, check_no_piece_fills_its_probe,
    dashboard_empty_workspace_theme_open_scene, dashboard_no_matches_scene,
    dashboard_no_matches_selection_scene, dashboard_selection_no_reasons_scene_with_id,
    dashboard_selection_scene, fits_in_window_or_scroll, measure_scroll_decision, natural_sizes,
    scenes,
};

/// RFC-087 stage 2 §4: the welcome screen's own Theme list, open — one
/// extra scene for this guard's own named-id check alone, deliberately
/// not part of [`scenes`]'s own list (see
/// `dashboard_empty_workspace_theme_open_scene`'s own doc comment for
/// why `tab_stop_guard.rs` must not walk it).
fn theme_open_scene() -> Scene {
    Scene {
        name: "dashboard, workspace with no projects, theme list open".to_owned(),
        build: Box::new(dashboard_empty_workspace_theme_open_scene),
        ids: vec![
            crate::view::ids::empty::add_first_project(),
            crate::view::ids::empty::theme(),
        ],
    }
}

/// A control must keep its own natural size at every real
/// window the handoff's own matrix names, not only stay inside it.
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the Linux \
              CI runner — the widths this guard measures would be some other \
              font's on macOS/Windows"
)]
fn no_control_is_drawn_smaller_than_its_natural_size() {
    let mut failures: Vec<String> = Vec::new();
    let mut mode_failures: Vec<String> = Vec::new();
    let mut checked = 0usize;
    let mut scenes_with_at_least_one_control = 0usize;

    for scene in scenes()
        .into_iter()
        .chain(std::iter::once(theme_open_scene()))
    {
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

                    // RFC-033 Amendment A9 §2: exactly one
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

                        // RFC-033 Amendment A10 §1: at
                        // this same matrix point, no piece the decision
                        // above was computed from may itself have been
                        // measured as tall as its own probe window.
                        for failure in check_no_piece_fills_its_probe(&measurement) {
                            mode_failures.push(format!("{context}: {failure}"));
                        }

                        // RFC-033 Amendment A9 §1: not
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

                        // RFC-033 Amendment A11 §2: any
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

                        // Amendment A2 §3c: the no-matches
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
                            // (RFC-033 Amendment A6 §2) does not reach one that
                            // was never a Tab stop to begin with.
                            continue;
                        };
                        checked += 1;
                        let b: Rectangle = target.bounds();

                        // RFC-033 Amendment A2 §1: the workspace name
                        // (plain text or the switcher button around it) is
                        // the one header control allowed, by design, to
                        // render narrower than its own "natural" (3000px
                        // window) width — it is the control that "gives
                        // way" when the header has no room for all of it.
                        let checks_width = *id != crate::view::ids::shell::workspace_name()
                            && *id != crate::view::ids::shell::workspace_switcher();

                        // RFC-033 Amendment A4 §2 "Natural size": refresh/
                        // palette/settings have a second, legitimate
                        // reason a rendered width can differ from the
                        // "natural" (3000px, abundant-room) one this
                        // scene's own `natural` map holds — a real, narrow
                        // window falls back to the compact (icon-only)
                        // form instead of the full (icon+label) one
                        // `natural` always measured (3000px is always the
                        // Wide band). That is a real content change (rule
                        // 4 itself), not a squeeze — but it has a known,
                        // exact expected width of its own (`BUTTON_HEIGHT`,
                        // the compact icon button's own fixed width), not
                        // "any width at all." Amendment A3's own version
                        // skipped the width check for these three ids
                        // outright, which is exactly what let a button
                        // squeezed to half its own width (or less) pass
                        // silently — the defect this amendment's own
                        // review found.
                        let is_header_cluster_button = *id == crate::view::ids::shell::refresh()
                            || *id == crate::view::ids::shell::palette()
                            || *id == crate::view::ids::shell::settings();
                        let in_compact_band =
                            crate::view::dashboard::WidthMode::from_width(logical.width)
                                == crate::view::dashboard::WidthMode::Compact;
                        let expected_width = if is_header_cluster_button && in_compact_band {
                            knotra_ui::widget::BUTTON_HEIGHT
                        } else {
                            expected.width
                        };

                        if (checks_width && (b.width - expected_width).abs() > 0.5)
                            || (b.height - expected.height).abs() > 0.5
                        {
                            failures.push(format!(
                                "{context} id={id:?}: natural {expected:?} (expected width \
                                 {expected_width:.2}) vs rendered {:.2}x{:.2} (squeezed)",
                                b.width, b.height
                            ));
                        }

                        // RFC-033 Amendment A7 §3's placement rule: not scrolling, wholly
                        // inside the window as before; scrolling, wholly
                        // inside the scrollable's own content bounds (no
                        // upper bound on y — the content, by definition,
                        // extends however far it needs to and the window
                        // only ever shows a slice of it) and still wholly
                        // inside the window's own width.
                        let fits = fits_in_window_or_scroll(b, scrolling, logical);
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
/// was exactly that kind of agreement, later found wrong).
#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the Linux \
              CI runner"
)]
fn scrolling_mode_matches_the_four_pinned_points() {
    /// `list_scroll_height` is `Some` only when `list_scroll` was found —
    /// RFC-033 Amendment A9 §1/§2: every call site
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
              CI runner"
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
    // RFC-033 Amendment A9 §1: `m.combined` already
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
    // band". -2px (inside the same band) was already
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

        // RFC-033 Amendment A9 §2: exactly one of the two
        // scrollables, at every point on this transition, not only the
        // two pinned ends.
        assert_ne!(
            has_list_scroll, observed_scrolling,
            "at height={height:.2} (threshold{delta:+.1}), list_scroll present={has_list_scroll} \
             and body_scroll present={observed_scrolling} — exactly one must exist"
        );

        // RFC-033 Amendment A9 §1: not scrolling must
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

/// RFC-033 Amendment A10 §1: three new pinned points,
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
              CI runner"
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

    // Point 4 (RFC-073 A8 handoff Amendment A2 §3a): point 2's scene, at 800x600 @150% — an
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

/// RFC-033 Amendment A10 §2, rewritten by Amendment A2
/// §3b: the old no-selection-mode crossing stopped crossing once W6
/// turned the no-matches point itself "off" — pinning `("mobile-apx", false)` there would leave a test named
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
              CI runner"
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

    /// RFC-073 A8 handoff Amendment A2 §3b: selection mode, `mobile-app` selected, and the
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

use super::*;
use crate::config::AppConfig;
use crate::state::AppState;
use iced_test::core::Size;
use knotra_vcs::{Project, ProjectId, Workspace};

/// The bar is not rendered while `selection_mode` is false, so none of
/// its five controls can be a Tab stop then either — true by
/// construction now (RFC-075: nothing declares an order any more),
/// checked here the same way every other "not drawn" case is: `view`
/// returns `None`.
#[test]
fn view_is_none_when_not_in_selection_mode() {
    let state = AppState::new(AppConfig::default());
    assert!(!state.selection_mode);
    assert!(view(&state, WidthMode::Standard).is_none());
}

/// Selection mode with nothing selected still draws the bar — Exit
/// selection is reachable either way; the four bulk actions become
/// disabled controls (RFC-075 D4 b: not Tab stops at all, unlike
/// knotra's own retired "still a Tab stop, activation is a no-op"
/// rule) rather than being removed from the tree. The disabled-is-not-
/// a-Tab-stop behaviour itself is `*_control`'s own, covered by
/// `knotra-ui`'s primitive tests, not re-tested per view here.
#[test]
fn view_still_renders_with_nothing_selected() {
    let mut state = AppState::new(AppConfig::default());
    state.selection_mode = true;
    assert!(view(&state, WidthMode::Standard).is_some());
}

/// The exact text of `hidden_count_line`, in both
/// languages, at a few counts — the colon and the space after it are
/// ASCII in both, the brackets in Japanese are full-width, copied byte
/// for byte from the owner's own approved text.
///
/// **Seen failing first**, confirmed directly: changing one character
/// of `plain.selection.hidden_label`'s Japanese value (「選択中で非表示」
/// to 「選択中が非表示」) failed this test with a mismatch on every
/// Japanese case, as expected; reverted before this test was committed.
#[test]
fn hidden_count_line_is_exact_in_both_languages() {
    let cases: &[(knotra_ui::i18n::Locale, usize, &str)] = &[
        (
            knotra_ui::i18n::Locale::En,
            1,
            "Selected but not shown: 1 (not included)",
        ),
        (
            knotra_ui::i18n::Locale::En,
            2,
            "Selected but not shown: 2 (not included)",
        ),
        (
            knotra_ui::i18n::Locale::En,
            12,
            "Selected but not shown: 12 (not included)",
        ),
        (
            knotra_ui::i18n::Locale::Ja,
            1,
            "選択中で非表示: 1 件（対象外）",
        ),
        (
            knotra_ui::i18n::Locale::Ja,
            2,
            "選択中で非表示: 2 件（対象外）",
        ),
        (
            knotra_ui::i18n::Locale::Ja,
            12,
            "選択中で非表示: 12 件（対象外）",
        ),
    ];

    for &(locale, n, expected) in cases {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        assert_eq!(
            hidden_count_line(&state, n),
            expected,
            "locale={locale:?} n={n}"
        );
    }
}

/// RFC-073 A8 handoff §1 W9, via Amendment A3 §1: the
/// selected-count label, one space each side of the number, same shape
/// as `hidden_count_line_is_exact_in_both_languages` above checks for
/// the hidden-count line.
///
/// **Seen failing first**, against the old `"✓  {}  {}"` (two spaces
/// each side): every case below read `"✓  2  selected"` /
/// 「✓  2  件選択中」 instead.
///
/// RFC-089 D6: no leading "✓" — the sign moved out into a `status_badge`
/// the view draws beside this text, so this returns the words alone.
#[test]
fn selected_count_line_is_exact_in_both_languages() {
    let cases: &[(knotra_ui::i18n::Locale, usize, &str)] = &[
        (knotra_ui::i18n::Locale::En, 1, "1 selected"),
        (knotra_ui::i18n::Locale::En, 2, "2 selected"),
        (knotra_ui::i18n::Locale::En, 12, "12 selected"),
        (knotra_ui::i18n::Locale::Ja, 1, "1 件選択中"),
        (knotra_ui::i18n::Locale::Ja, 2, "2 件選択中"),
        (knotra_ui::i18n::Locale::Ja, 12, "12 件選択中"),
    ];

    for &(locale, n, expected) in cases {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        assert_eq!(
            selected_count_line(&state, n),
            expected,
            "locale={locale:?} n={n}"
        );
    }
}

/// RFC-033 Amendment A2 D1, through `app::update`: tick one project,
/// then filter it out. The bar's first line must become the hidden-count
/// line, and `plain.selection.none` ("No projects selected") must not
/// appear anywhere in the bar — read together, "No projects selected"
/// directly above "Selected but not shown: 1 (not included)" is exactly
/// the contradiction D1 exists to remove.
///
/// **Seen failing first**, confirmed directly: against the baseline (`git
/// show 8f69fae:crates/knotra-app/src/view/selection_bar.rs`), `label` was
/// unconditionally `plain.selection.none` whenever the shown count was
/// zero, so this exact case rendered both lines at once; reverting this
/// commit's `view` function alone (keeping everything else) reproduces
/// that failure.
#[test]
fn ticking_a_project_then_filtering_it_out_shows_only_the_hidden_line() {
    for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        let project = Project::new("Alpha", "/tmp/alpha");
        let project_id = project.id.clone();
        state.workspace = Some(Workspace {
            projects: vec![project],
            ..Workspace::new("Main")
        });
        state.load_phase = crate::state::LoadPhase::Ready;

        let _ = crate::app::update(
            &mut state,
            Message::Selection(SelectionMessage::Toggled(project_id)),
        );
        assert!(
            state.selection_mode,
            "locale={locale:?}: ticking must enter selection mode"
        );
        assert_eq!(state.selection.selected_ids.len(), 1, "locale={locale:?}");

        let _ = crate::app::update(
            &mut state,
            Message::Filter(crate::message::FilterMessage::SearchChanged(
                "no such project".to_owned(),
            )),
        );
        assert_eq!(
            state.selection_summary().selected_count,
            0,
            "locale={locale:?}: the filter must hide Alpha's own row"
        );

        let bar = view(&state, WidthMode::Standard).expect("the bar still renders");
        let mut ui = crate::tests::headless::simulator(bar, Size::new(1200.0, 400.0));
        ui.find(hidden_count_line(&state, 1).as_str())
            .unwrap_or_else(|e| panic!("locale={locale:?}: the hidden line must be drawn: {e}"));
        assert!(
            ui.find(state.t("plain.selection.none")).is_err(),
            "locale={locale:?}: \"No projects selected\" must not be drawn once the hidden \
             line already says there is a selection"
        );
    }
}

/// RFC-033 A2's own Amendment A1 §2: the D1 state (one project ticked,
/// then filtered out, so the first line is the hidden-count line, drawn
/// with `Wrapping::None` beside Exit selection) checked at every case the
/// D3 matrix already covers — both locales, both zoom levels, the real
/// window's minimum and a generous size. A non-wrapping line beside a
/// button has pushed controls out of windows before this amendment; this
/// is the one case the D3 matrix itself did not reach, since it never put
/// the bar in this particular state.
#[test]
fn hidden_count_first_line_fits_beside_exit_selection_at_every_zoom_and_size() {
    let mut failures: Vec<String> = Vec::new();
    let mut boxes: Vec<String> = Vec::new();

    for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        for &zoom in &[100.0_f32, 150.0_f32] {
            for &(physical_w, physical_h) in &[(1280.0_f32, 720.0_f32), (800.0_f32, 600.0_f32)] {
                let mut state = AppState::new(AppConfig::default());
                state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
                let project = Project::new("Alpha", "/tmp/alpha");
                let project_id = project.id.clone();
                state.workspace = Some(Workspace {
                    projects: vec![project],
                    ..Workspace::new("Main")
                });
                state.load_phase = crate::state::LoadPhase::Ready;

                let _ = crate::app::update(
                    &mut state,
                    Message::Selection(SelectionMessage::Toggled(project_id)),
                );
                let _ = crate::app::update(
                    &mut state,
                    Message::Filter(crate::message::FilterMessage::SearchChanged(
                        "no such project".to_owned(),
                    )),
                );
                assert_eq!(
                    state.selection_summary().selected_count,
                    0,
                    "locale={locale:?}: sanity: the filter must hide Alpha's own row"
                );

                let logical = crate::tests::headless::logical_size_at_zoom(
                    Size::new(physical_w, physical_h),
                    zoom,
                );
                let mode = WidthMode::from_width(logical.width);
                let context = format!(
                    "locale={locale:?} zoom={zoom}% physical={physical_w}x{physical_h} \
                     mode={mode:?}"
                );

                let bar = view(&state, mode).expect("the bar still renders");
                let mut ui = crate::tests::headless::simulator(bar, logical);

                let exit = ui
                    .find(state.t("plain.exit_selection"))
                    .unwrap_or_else(|e| panic!("{context}: Exit selection not found: {e}"))
                    .bounds();
                let hidden = ui
                    .find(hidden_count_line(&state, 1).as_str())
                    .unwrap_or_else(|e| panic!("{context}: the hidden line not found: {e}"))
                    .bounds();

                for (label, b) in [("exit", exit), ("hidden_line", hidden)] {
                    let fits = b.x >= -0.5
                        && b.y >= -0.5
                        && b.x + b.width <= logical.width + 0.5
                        && b.y + b.height <= logical.height + 0.5;
                    if !fits {
                        failures.push(format!(
                            "{context}: {label} bounds {b:?} do not lie wholly inside the window"
                        ));
                    }
                }

                let overlaps = exit.x < hidden.x + hidden.width
                    && hidden.x < exit.x + exit.width
                    && exit.y < hidden.y + hidden.height
                    && hidden.y < exit.y + exit.height;
                if overlaps {
                    failures.push(format!(
                        "{context}: the hidden-count line {hidden:?} overlaps Exit selection \
                         {exit:?}"
                    ));
                }

                boxes.push(format!("{context}: exit={exit:?} hidden_line={hidden:?}"));
            }
        }
    }

    eprintln!(
        "hidden_count_first_line_fits_beside_exit_selection:\n{}",
        boxes.join("\n")
    );
    assert!(
        failures.is_empty(),
        "{} of the matrix's own cases failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// RFC-033 Amendment A2 D2/D3, across the handoff's own matrix: a state
/// with all three action-specific reasons true at once (two projects
/// selected, neither fetchable, neither with an upstream — `AppState::
/// selection_summary`'s own fields) — checked at both locales, both
/// zoom levels, and both the real window's minimum and a generous size,
/// in both the four-wide (Standard/Wide) and the two-by-two (Compact)
/// layouts the two window widths below land on.
fn three_reason_state(locale: knotra_ui::i18n::Locale) -> (AppState, Vec<ProjectId>) {
    let mut state = AppState::new(AppConfig::default());
    state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
    let alpha = Project::new("Alpha", "/tmp/alpha");
    let beta = Project::new("Beta", "/tmp/beta");
    let ids = vec![alpha.id.clone(), beta.id.clone()];
    state.workspace = Some(Workspace {
        projects: vec![alpha, beta],
        ..Workspace::new("Main")
    });
    state.load_phase = crate::state::LoadPhase::Ready;
    state.selection_mode = true;
    for id in &ids {
        state.selection.toggle(id.clone());
        // Neither project is fetchable (RFC-074 Amendment A1's own
        // `missing_projects`), and with no `workspace_status` at all,
        // `has_upstream` is false too — the handoff's own "none of them
        // checkable, none with a shared source".
        state.missing_projects.insert(id.clone());
    }
    (state, ids)
}

/// **Seen failing first**, confirmed directly by temporarily reverting
/// `selection_bar.rs` to `8f69fae` (`fetch_btn`/`pull_btn`/`switch_btn`
/// on `secondary_control_maybe`, with the old flat `contextual_reasons`
/// loop below `actions`) and re-running this exact test: it panicked
/// immediately, at the very first `find`, because the old reason text is
/// always prefixed with its action's own name — `find("None of the
/// selected projects can be checked for updates right now.")` (the bare
/// key's own text, no prefix) matched nothing; only `"Check for updates:
/// None of the selected projects can be checked for updates right
/// now."` (the prefixed text) exists there. Measuring the three old
/// reasons by their prefixed text directly, at 1280×720/100%/en, found
/// them stacked at y=106.00, 134.40, 162.80 (28.4px apart: one line
/// plus the same 6px spacing), a combined band of 79.20px — against
/// this test's own 50.80px for the fixed layout at the same case
/// (spacing plus the tallest reason alone, not the three summed).
/// Reverted before this test was committed.
#[test]
fn each_actions_reason_sits_under_that_action_at_every_zoom_and_size() {
    let mut failures: Vec<String> = Vec::new();
    let mut heights: Vec<String> = Vec::new();

    for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        for &zoom in &[100.0_f32, 150.0_f32] {
            for &(physical_w, physical_h) in &[(1280.0_f32, 720.0_f32), (800.0_f32, 600.0_f32)] {
                let (state, _ids) = three_reason_state(locale);
                let logical = crate::tests::headless::logical_size_at_zoom(
                    Size::new(physical_w, physical_h),
                    zoom,
                );
                let mode = WidthMode::from_width(logical.width);
                let context = format!(
                    "locale={locale:?} zoom={zoom}% physical={physical_w}x{physical_h} \
                     mode={mode:?}"
                );

                let bar = view(&state, mode).expect("the bar renders with two selected");
                let mut ui = crate::tests::headless::simulator(bar, logical);

                let find = |ui: &mut iced_test::Simulator<'_, Message>, label: &str| {
                    ui.find(label)
                        .unwrap_or_else(|e| panic!("{context}: {label:?} not found: {e}"))
                        .bounds()
                };

                let fetch = find(&mut ui, state.t("plain.check_for_updates"));
                let pull = find(&mut ui, state.t("plain.get_latest"));
                let tag = find(&mut ui, state.t("plain.save_release_point"));
                let switch = find(&mut ui, state.t("plain.change_work_area"));

                let fetch_reason = find(&mut ui, state.t("plain.selection.none_fetchable"));
                let pull_reason = find(&mut ui, state.t("plain.disabled.no_upstream"));
                let switch_reason = find(&mut ui, state.t("plain.selection.choose_one_work_area"));

                // Every control, and every reason, lies wholly inside
                // the window.
                for (label, b) in [
                    ("fetch", fetch),
                    ("pull", pull),
                    ("tag", tag),
                    ("switch", switch),
                    ("fetch_reason", fetch_reason),
                    ("pull_reason", pull_reason),
                    ("switch_reason", switch_reason),
                ] {
                    let fits = b.x >= -0.5
                        && b.y >= -0.5
                        && b.x + b.width <= logical.width + 0.5
                        && b.y + b.height <= logical.height + 0.5;
                    if !fits {
                        failures.push(format!(
                            "{context}: {label} bounds {b:?} do not lie wholly inside the window"
                        ));
                    }
                }

                // The handoff's own checks, grouped by the two rows
                // Compact actually draws (fetch+pull, then tag+switch),
                // or the single row Standard/Wide draws: within a row,
                // the buttons share a top edge, and so — RFC-033
                // Amendment A2 D3 — does each present reason, each at
                // its own button's shared bottom plus one spacing gap
                // (`reasoned_control_maybe`'s own `REASON_SPACING`, 6px)
                // — never stacked one after another below the whole row.
                const REASON_SPACING: f32 = 6.0;
                type Row<'a> = &'a [(
                    &'a str,
                    iced_test::core::Rectangle,
                    Option<iced_test::core::Rectangle>,
                )];
                let rows: &[Row<'_>] = match mode {
                    WidthMode::Compact => &[
                        &[
                            ("fetch", fetch, Some(fetch_reason)),
                            ("pull", pull, Some(pull_reason)),
                        ],
                        &[("tag", tag, None), ("switch", switch, Some(switch_reason))],
                    ],
                    WidthMode::Standard | WidthMode::Wide => &[&[
                        ("fetch", fetch, Some(fetch_reason)),
                        ("pull", pull, Some(pull_reason)),
                        ("tag", tag, None),
                        ("switch", switch, Some(switch_reason)),
                    ]],
                };

                for row in rows {
                    let buttons_top = row[0].1.y;
                    let buttons_bottom = row[0].1.y + row[0].1.height;
                    for &(label, b, _) in row.iter().skip(1) {
                        if (b.y - buttons_top).abs() > 1.0 {
                            failures.push(format!(
                                "{context}: {label} does not share its row's top edge: \
                                 {:.2} vs {buttons_top:.2}",
                                b.y
                            ));
                        }
                    }

                    let reasons: Vec<(&str, iced_test::core::Rectangle)> = row
                        .iter()
                        .filter_map(|&(label, _, r)| r.map(|r| (label, r)))
                        .collect();
                    if reasons.is_empty() {
                        continue;
                    }
                    let reason_top = reasons[0].1.y;
                    for &(label, r) in reasons.iter().skip(1) {
                        if (r.y - reason_top).abs() > 1.0 {
                            failures.push(format!(
                                "{context}: {label}'s own reason top {:.2} != {}'s {reason_top:.2} \
                                 -- reasons are stacked, not parallel under their own actions",
                                r.y, reasons[0].0
                            ));
                        }
                    }

                    let tallest_reason = reasons
                        .iter()
                        .map(|(_, r)| r.height)
                        .fold(0.0_f32, f32::max);
                    let sum_of_reasons: f32 = reasons.iter().map(|(_, r)| r.height).sum();
                    let reasons_bottom = reasons
                        .iter()
                        .map(|(_, r)| r.y + r.height)
                        .fold(0.0_f32, f32::max);
                    let band_height = reasons_bottom - buttons_bottom;
                    let expected = REASON_SPACING + tallest_reason;
                    heights.push(format!(
                        "{context} row={:?}: band_height={band_height:.2} expected={expected:.2} \
                         (spacing {REASON_SPACING:.2} + tallest {tallest_reason:.2}) \
                         sum={sum_of_reasons:.2}",
                        row.iter().map(|&(l, ..)| l).collect::<Vec<_>>()
                    ));
                    if (band_height - expected).abs() > 1.0 {
                        failures.push(format!(
                            "{context}: the row's own reason band is {band_height:.2}px tall, \
                             not within 1px of spacing + tallest ({expected:.2}px) -- {} \
                             suggests they are stacked instead",
                            if sum_of_reasons - tallest_reason > 1.0 {
                                "closer to their sum"
                            } else {
                                "neither"
                            }
                        ));
                    }
                }
            }
        }
    }

    eprintln!(
        "each_actions_reason_sits_under_that_action: {}",
        heights.join("\n")
    );
    assert!(
        failures.is_empty(),
        "{} of the matrix's own cases failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

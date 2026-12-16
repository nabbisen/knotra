use super::fixtures::{case_get_latest_safely_plan, case_get_latest_safely_plan_busy, cases};
use iced::widget::Id;
use iced_test::core::{Rectangle, Size};

/// The four zoom/window combinations Task 143 §3 names, and the footer
/// action's own bounds must lie wholly inside the window in every one of
/// them — not merely its intersection with the window, which `bounds()`
/// would still report as finite even for a control pushed mostly off the
/// bottom edge.
///
/// RFC-033 Amendment A1 R3 adds the locale axis (en/ja — a wider Japanese
/// label is this guard's own way of pushing closer to the edge) and
/// Cancel, wherever a case has one, to what is checked for containment.
#[test]
fn every_dialogs_footer_action_stays_inside_the_window_at_every_zoom_and_size() {
    let mut failures: Vec<String> = Vec::new();

    for case in cases() {
        for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            for &zoom in &[100.0_f32, 150.0_f32] {
                for &(physical_w, physical_h) in &[(800.0_f32, 600.0_f32), (1280.0_f32, 720.0_f32)]
                {
                    let mut state = (case.build)();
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
                        case.name
                    );

                    let mut ui =
                        crate::tests::headless::simulator(crate::view::app_view(&state), logical);
                    let mut check = |label: &str, id: Id, failures: &mut Vec<String>| {
                        match ui.find(id) {
                            Ok(target) => {
                                let b = target.bounds();
                                // Task 145 §2 (F2): a degenerate zero-size
                                // bounds (the Dialog host's own centering
                                // reported exactly this, `height: 0.0`,
                                // for the old pre-fix shape in one real
                                // configuration) must fail here, not pass
                                // the "fits" check below vacuously —
                                // asserted first and separately so its own
                                // failure message names the real defect,
                                // not a coordinate mismatch.
                                let non_degenerate = b.width > 0.0 && b.height > 0.0;
                                if !non_degenerate {
                                    failures.push(format!(
                                        "{context}: {label} bounds {b:?} are degenerate \
                                         (zero width or height)"
                                    ));
                                    return;
                                }
                                let fits = b.x >= -0.5
                                    && b.y >= -0.5
                                    && b.x + b.width <= logical.width + 0.5
                                    && b.y + b.height <= logical.height + 0.5;
                                if !fits {
                                    failures.push(format!(
                                        "{context}: {label} bounds {b:?} do not lie wholly \
                                         inside the window"
                                    ));
                                }
                            }
                            Err(e) => {
                                failures.push(format!("{context}: {label} id not found: {e}"))
                            }
                        }
                    };
                    check("action", case.action_id.clone(), &mut failures);
                    if let Some(cancel_id) = case.cancel_id.clone() {
                        check("cancel", cancel_id, &mut failures);
                    }
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} of the matrix's own cases failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// RFC-033 Amendment A1 R3, restated by Amendment A3 §2: Cancel and the
/// one primary action in a footer sit together on the right, Cancel
/// first. They share their top edge within 1px — unless `right`'s own
/// `.wrap()` puts them on two separate lines at the dialog's own
/// narrowest real width (A3's second bullet, legitimate there), in which
/// case Cancel is on the upper line and Primary strictly on the lower
/// one, checked here across the same locale/zoom/size matrix above.
#[test]
fn cancel_and_primary_share_a_top_edge_at_every_zoom_and_size() {
    let mut failures: Vec<String> = Vec::new();

    for case in cases() {
        let Some(cancel_id) = case.cancel_id.clone() else {
            continue;
        };
        for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            for &zoom in &[100.0_f32, 150.0_f32] {
                for &(physical_w, physical_h) in &[(800.0_f32, 600.0_f32), (1280.0_f32, 720.0_f32)]
                {
                    let mut state = (case.build)();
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
                        case.name
                    );

                    let mut ui =
                        crate::tests::headless::simulator(crate::view::app_view(&state), logical);
                    let primary = ui.find(case.action_id.clone());
                    let cancel = ui.find(cancel_id.clone());
                    match (primary, cancel) {
                        (Ok(primary), Ok(cancel)) => {
                            let (py, cy) = (primary.bounds().y, cancel.bounds().y);
                            // Within 1px: same line, nothing further to
                            // check here. Otherwise: wrapped onto two
                            // lines (A3's second bullet), so Cancel must
                            // be the upper one.
                            if (py - cy).abs() > 1.0 && cy >= py {
                                failures.push(format!(
                                    "{context}: wrapped onto two lines, Cancel (top={cy}) must \
                                     be on the upper line and Primary (top={py}) on the lower"
                                ));
                            }
                        }
                        (primary, cancel) => failures.push(format!(
                            "{context}: could not find both controls (primary={primary:?}, \
                             cancel={cancel:?})"
                        )),
                    }
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} of the matrix's own cases failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// RFC-033 Amendment A1 R3's own regression shape, checked directly:
/// `ui.find` cannot locate a *disabled* control by its own `Id` (see the
/// module doc comment, and `case_save_release_point`'s), but it can still
/// find a disabled button's own label by its visible text — confirmed
/// directly before writing this test (a throwaway probe against a
/// disabled Create button returned real, non-degenerate bounds by text,
/// where the `Id` lookup does not). Comparing Cancel's and the primary's
/// own *label* top edges
/// this way is what the pre-fix `reasoned_control_maybe`-wrapped-around-
/// one-button shape (`task-142/a/06`-`a/09`) actually broke: a reasoned
/// primary became a taller column than Cancel, and the row's own
/// `Alignment::Center` then centred Cancel's label lower than the
/// primary's.
///
/// `smart_pull`'s "Start getting latest" is this test's own case, not
/// `workspace_manager`'s "Create workspace" — that label is also this
/// dialog's own title (`workspace.create.title` shares the exact string
/// with `workspace.create.confirm`, in both locales), and text search
/// matches the title first, so it cannot stand in for the button here.
#[test]
fn a_reasoned_disabled_primarys_label_shares_a_top_edge_with_cancel() {
    // Label keys, not literal strings, so this reads the same catalog
    // value the view itself does in each locale.
    let name = "smart_pull AwaitingConfirm, busy";
    let cancel_key = "action.cancel";
    let primary_key = "plain.get_latest.start";

    let mut failures: Vec<String> = Vec::new();

    for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
        for &zoom in &[100.0_f32, 150.0_f32] {
            for &(physical_w, physical_h) in &[(800.0_f32, 600.0_f32), (1280.0_f32, 720.0_f32)] {
                let mut state = case_get_latest_safely_plan_busy();
                state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
                let logical = crate::tests::headless::logical_size_at_zoom(
                    Size::new(physical_w, physical_h),
                    zoom,
                );
                state.width_mode = crate::view::dashboard::WidthMode::from_width(logical.width);
                state.window_width = logical.width;
                state.window_height = logical.height;

                let context = format!(
                    "{name}: locale={locale:?} zoom={zoom}% physical={physical_w}x{physical_h} \
                         logical={logical:?}"
                );

                let cancel_label = state.t(cancel_key).to_owned();
                let primary_label = state.t(primary_key).to_owned();
                let mut ui =
                    crate::tests::headless::simulator(crate::view::app_view(&state), logical);
                let cancel = ui.find(cancel_label.as_str());
                let primary = ui.find(primary_label.as_str());
                match (cancel, primary) {
                    (Ok(cancel), Ok(primary)) => {
                        let (cy, py) = (cancel.bounds().y, primary.bounds().y);
                        if (cy - py).abs() > 1.0 {
                            failures.push(format!(
                                "{context}: cancel label top={cy} primary label top={py} \
                                     differ by more than 1px"
                            ));
                        }
                    }
                    (cancel, primary) => failures.push(format!(
                        "{context}: could not find both labels (cancel={cancel:?}, \
                             primary={primary:?})"
                    )),
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} of the matrix's own cases failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Task 143 §3's own named case, standing alone, at the one combination
/// Review 347 W2 actually reports: "Get latest safely's plan" at 150%
/// zoom in an 800×600 window.
///
/// **Task 145 §2 (F2):** before this task, this test (and the matrix test
/// above) passed against both the fix and a reverted pre-fix `overlay.rs`,
/// because neither checked for a degenerate zero-size result — the Dialog
/// host's own centering measured this exact button at `height: 0.0` in this
/// exact configuration during the original investigation, and a zero-height
/// box at any position still satisfies "inside the window" vacuously. Both
/// tests now assert non-degenerate bounds (`width > 0.0 && height > 0.0`)
/// before the "inside the window" check, so that failure mode fails here
/// directly. Confirmed in a temporary, reverted-and-restored `overlay.rs`
/// edit (never `git stash`/`reset` in this shared checkout): with the old
/// `BODY_MAX_HEIGHT`/no-outer-bound shape restored, this test now fails on
/// the non-degenerate assertion rather than passing; with this task's fix,
/// it passes on real, non-zero bounds. See the review request for both
/// transcripts.
#[test]
fn get_latest_safely_plan_start_button_stays_inside_the_window_at_150_percent_800x600() {
    let mut state = case_get_latest_safely_plan();
    let logical = crate::tests::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 150.0);
    state.width_mode = crate::view::dashboard::WidthMode::from_width(logical.width);
    state.window_width = logical.width;
    state.window_height = logical.height;

    let mut ui = crate::tests::headless::simulator(crate::view::app_view(&state), logical);
    let bounds = ui
        .find(crate::view::ids::smart_pull::start())
        .expect("the button must still exist in the tree")
        .bounds();
    // Task 145 §2 (F2): non-degenerate first, so a `height: 0.0` result (as
    // this exact case produced pre-fix, per the doc comment above) fails
    // here rather than passing the "inside the window" check vacuously.
    assert!(
        bounds.width > 0.0 && bounds.height > 0.0,
        "\"Start getting latest\" must have real, non-degenerate bounds at \
         150% zoom in an 800x600 window (logical {logical:?}), bounds={bounds:?}"
    );
    assert!(
        bounds.y >= -0.5
            && bounds.x >= -0.5
            && bounds.y + bounds.height <= logical.height + 0.5
            && bounds.x + bounds.width <= logical.width + 0.5,
        "\"Start getting latest\" must lie wholly inside the window at 150% \
         zoom in an 800x600 window (logical {logical:?}), bounds={bounds:?}"
    );
}

/// RFC-033 Amendment A2, H1: `[Cancel] [Primary]` really sits on the
/// right of every real dialog's own card — not just a synthetic
/// `knotra-ui` surface (Review 360 H1 found every real dialog's Cancel
/// flush against the card's *left* padding instead, while the one
/// `knotra-ui` unit test checking this kept passing anyway, by the
/// accident of its own chosen widths rather than any real right-alignment
/// — see `overlay.rs`'s own `dialog_footer` doc comment for the
/// mechanism).
///
/// Every case in [`cases()`] — `dialog_footer_guard`'s original eight
/// plus one for every other `dialog_footer(` call site/state the request
/// enumerates — is checked at 100% and 150% zoom, in both languages, at
/// 800×600 and 1280×720, with a reason line wherever a case's own fields
/// put one there and without wherever they do not (the matrix's existing
/// zoom/locale/size axes already cover both, since several cases carry a
/// reason and several do not).
///
/// RFC-033 Amendment A3: the rule is "`[Cancel] [Primary]` sit together on
/// the right" — not "both lie in the right half of the card", A2's own
/// stand-in, which fails whenever the pair is wider than half a 320px
/// Small card ("Keep" + "Remove from list", "Keep fixing" + "Stop and
/// discard edits") even though those dialogs are flush right, correctly.
/// A3 replaces that check with the rule itself:
///
/// - When Cancel and Primary share a line (top edges within 1px): Primary's
///   right edge sits within 1px of the card's own right edge (measured by
///   [`knotra_ui::widget::overlay::surface_card_id`]; `sized`'s own content
///   carries no padding of its own — confirmed directly, not assumed, by
///   every passing case below sitting flush with it; `raised_card`'s token
///   padding is outside `CARD_ID`'s own bounds, not inside); Cancel's right
///   edge lies left of Primary's left edge with the gap between them equal
///   to the footer's own spacing (within 1px — nothing else sits between
///   them); both lie wholly inside the card.
/// - When they wrap onto two lines (the narrowest real widths): Cancel is
///   on the upper line and Primary on the lower; each one's own right edge
///   sits within 1px of the card's own right edge.
/// - A case with no separate Cancel (`cancel_id: None` — Cancel/Close sits
///   alone, `action_id` names it): that one control's right edge sits
///   within 1px of the card's own right edge.
///
/// Every `leading_ids` entry lies wholly left of whichever control plays
/// Cancel's role here on that control's own line, or on a line above it.
#[test]
fn right_hand_actions_sit_on_the_cards_own_right_edge_at_every_zoom_and_size() {
    const EDGE_TOLERANCE: f32 = 1.0;
    // `dialog_footer`'s own `right = row![cancel].spacing(8)` (overlay.rs).
    const FOOTER_SPACING: f32 = 8.0;

    let mut failures: Vec<String> = Vec::new();

    fn wholly_inside(label: &str, inner: Rectangle, outer: Rectangle, tol: f32) -> Option<String> {
        if inner.x + tol < outer.x
            || inner.y + tol < outer.y
            || inner.x + inner.width > outer.x + outer.width + tol
            || inner.y + inner.height > outer.y + outer.height + tol
        {
            Some(format!(
                "{label}'s bounds ({inner:?}) must lie wholly inside the card's own bounds \
                 ({outer:?})"
            ))
        } else {
            None
        }
    }

    for case in cases() {
        for &locale in &[knotra_ui::i18n::Locale::En, knotra_ui::i18n::Locale::Ja] {
            for &zoom in &[100.0_f32, 150.0_f32] {
                for &(physical_w, physical_h) in &[(800.0_f32, 600.0_f32), (1280.0_f32, 720.0_f32)]
                {
                    let mut state = (case.build)();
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
                        case.name
                    );

                    let mut ui =
                        crate::tests::headless::simulator(crate::view::app_view(&state), logical);

                    let Ok(card) = ui.find(knotra_ui::widget::overlay::surface_card_id()) else {
                        failures.push(format!("{context}: the card itself was not found"));
                        continue;
                    };
                    let card_bounds = card.bounds();
                    // `sized`'s own content carries no padding of its own
                    // (confirmed directly by probe, not assumed — see this
                    // function's own doc comment), so inner right equals
                    // the card's own right edge exactly.
                    let inner_right_edge = card_bounds.x + card_bounds.width;

                    let Ok(action) = ui.find(case.action_id.clone()) else {
                        failures.push(format!("{context}: action_id not found"));
                        continue;
                    };
                    let action_bounds = action.bounds();

                    // The control that plays Cancel's role here: a real,
                    // separate Cancel/Close when there is one, else
                    // `action_id` itself (Cancel/Close sits alone).
                    let (cancel_bounds, primary_bounds) = match case.cancel_id.clone() {
                        Some(cancel_id) => {
                            let Ok(cancel) = ui.find(cancel_id) else {
                                failures.push(format!("{context}: cancel_id not found"));
                                continue;
                            };
                            (cancel.bounds(), Some(action_bounds))
                        }
                        None => (action_bounds, None),
                    };

                    // `right`'s own `.wrap()` (`dialog_footer`'s own doc
                    // comment) can put Cancel and Primary on two different
                    // lines at the dialog's own narrowest real width — the
                    // same-row ordering/midpoint checks below assume one
                    // row, so they apply only when both share a top edge
                    // (same test `cancel_and_primary_share_a_top_edge_at_
                    // every_zoom_and_size` above already uses); wrapped
                    // onto separate lines, each one's own right edge is
                    // checked against the card's right edge independently
                    // instead — `right`'s `align_x(Right)` own guarantee
                    // "flush against the right edge on every line it
                    // wraps to".
                    if let Some(primary_bounds) = primary_bounds
                        && (cancel_bounds.y - primary_bounds.y).abs() <= EDGE_TOLERANCE
                    {
                        // Same line (RFC-033 Amendment A3 §2, first bullet).
                        let primary_right_edge = primary_bounds.x + primary_bounds.width;
                        if (primary_right_edge - inner_right_edge).abs() > EDGE_TOLERANCE {
                            failures.push(format!(
                                "{context}: Primary's right edge ({primary_right_edge}) must sit \
                                 within {EDGE_TOLERANCE}px of the card's own right edge \
                                 ({inner_right_edge}), card={card_bounds:?} \
                                 primary={primary_bounds:?}"
                            ));
                        }
                        let cancel_right_edge = cancel_bounds.x + cancel_bounds.width;
                        let gap = primary_bounds.x - cancel_right_edge;
                        if (gap - FOOTER_SPACING).abs() > EDGE_TOLERANCE {
                            failures.push(format!(
                                "{context}: the gap between Cancel's right edge \
                                 ({cancel_right_edge}) and Primary's left edge ({}) must equal \
                                 the footer's own spacing ({FOOTER_SPACING}px, within \
                                 {EDGE_TOLERANCE}px) — found {gap}px, cancel={cancel_bounds:?} \
                                 primary={primary_bounds:?}",
                                primary_bounds.x
                            ));
                        }
                        if let Some(msg) =
                            wholly_inside("Cancel", cancel_bounds, card_bounds, EDGE_TOLERANCE)
                        {
                            failures.push(format!("{context}: {msg}"));
                        }
                        if let Some(msg) =
                            wholly_inside("Primary", primary_bounds, card_bounds, EDGE_TOLERANCE)
                        {
                            failures.push(format!("{context}: {msg}"));
                        }
                    } else if let Some(primary_bounds) = primary_bounds {
                        // Wrapped onto two lines (RFC-033 Amendment A3 §2,
                        // second bullet): Cancel upper, Primary lower, each
                        // flush with the card's own right edge.
                        if cancel_bounds.y + EDGE_TOLERANCE >= primary_bounds.y {
                            failures.push(format!(
                                "{context}: wrapped onto two lines, Cancel must be on the upper \
                                 line and Primary on the lower, cancel={cancel_bounds:?} \
                                 primary={primary_bounds:?}"
                            ));
                        }
                        let cancel_right_edge = cancel_bounds.x + cancel_bounds.width;
                        let primary_right_edge = primary_bounds.x + primary_bounds.width;
                        if (cancel_right_edge - inner_right_edge).abs() > EDGE_TOLERANCE {
                            failures.push(format!(
                                "{context}: wrapped onto its own line, Cancel's right edge \
                                 ({cancel_right_edge}) must still sit within {EDGE_TOLERANCE}px \
                                 of the card's own right edge ({inner_right_edge}), \
                                 card={card_bounds:?} cancel={cancel_bounds:?}"
                            ));
                        }
                        if (primary_right_edge - inner_right_edge).abs() > EDGE_TOLERANCE {
                            failures.push(format!(
                                "{context}: wrapped onto its own line, Primary's right edge \
                                 ({primary_right_edge}) must still sit within {EDGE_TOLERANCE}px \
                                 of the card's own right edge ({inner_right_edge}), \
                                 card={card_bounds:?} primary={primary_bounds:?}"
                            ));
                        }
                    } else if !case.cancel_is_not_the_right_edge {
                        let edge = cancel_bounds.x + cancel_bounds.width;
                        if (edge - inner_right_edge).abs() > EDGE_TOLERANCE {
                            failures.push(format!(
                                "{context}: the one control's right edge ({edge}) must sit \
                                 within {EDGE_TOLERANCE}px of the card's own right edge \
                                 ({inner_right_edge}), card={card_bounds:?} \
                                 control={cancel_bounds:?}"
                            ));
                        }
                    }

                    for leading_id in &case.leading_ids {
                        let Ok(leading) = ui.find(leading_id.clone()) else {
                            failures.push(format!("{context}: a leading_ids entry was not found"));
                            continue;
                        };
                        let leading_bounds = leading.bounds();
                        // RFC-033 Amendment A3 §2, fourth bullet: wholly
                        // left of Cancel on Cancel's own line, or on a
                        // line above it.
                        let same_line =
                            (leading_bounds.y - cancel_bounds.y).abs() <= EDGE_TOLERANCE;
                        if same_line {
                            if leading_bounds.x + leading_bounds.width
                                > cancel_bounds.x + EDGE_TOLERANCE
                            {
                                failures.push(format!(
                                    "{context}: a leading action's right edge ({}) must lie left \
                                     of Cancel's left edge ({}) on Cancel's own line, \
                                     leading={leading_bounds:?} cancel={cancel_bounds:?}",
                                    leading_bounds.x + leading_bounds.width,
                                    cancel_bounds.x
                                ));
                            }
                        } else if leading_bounds.y + leading_bounds.height
                            > cancel_bounds.y + EDGE_TOLERANCE
                        {
                            failures.push(format!(
                                "{context}: a leading action not on Cancel's own line must sit \
                                 on a line above it, leading={leading_bounds:?} \
                                 cancel={cancel_bounds:?}"
                            ));
                        }
                    }
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} of the matrix's own cases failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

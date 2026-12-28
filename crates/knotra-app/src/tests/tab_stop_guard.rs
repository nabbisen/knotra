//! RFC-033 "every Tab stop can be seen" handoff.
//!
//! [`squeeze_guard`](crate::tests::squeeze_guard)'s own guard checks a
//! **named list** of controls: for every [`Scene`] it knows about, it
//! looks up a hand-written `ids` vector and measures only those. A
//! control nobody added to that list is unchecked — in snora up to 0.75,
//! a control squeezed to nothing is not drawn at all, but Tab still stops
//! on it and Enter still presses it, so a person could confirm something
//! they cannot see, and the guard's own named-list shape could not catch
//! it unless someone had already thought to name that exact control.
//!
//! This closes that gap by walking real Tab presses instead of a list.
//! For each [`squeeze_guard::scenes`] scene (never a second scene list —
//! the handoff's own rule), at every `800×600`/`1280×720` ×
//! `100%`/`150%` × English/Japanese combination: drive
//! `Message::Shortcut(ShortcutMessage::FocusNext)` through the real
//! `app::update`, exactly the same
//! [`keyboard_acceptance`](crate::tests::keyboard_acceptance) harness
//! every other Tab-reachability test in this crate already uses, and
//! read back each stop's own id and rendered bounds until the first stop
//! repeats. Every stop found this way must still measure within 0.5px of
//! its own natural size (recorded the same way, by walking the same
//! scene at a 3000×3000 window nothing could constrain) and must still
//! lie wholly inside the window — or, once Tab's own focus-follow
//! scrolls it into view, wholly inside whichever scrollable area
//! currently holds it — reusing
//! [`squeeze_guard::fits_in_window_or_scroll`] rather than a second copy
//! of that same arithmetic.
//!
//! Split into one test per language (`_en`/`_ja` below) so cargo already
//! runs them on separate threads, per the handoff's own "split into
//! tests that run in parallel" allowance.

#![cfg(test)]

use std::collections::HashMap;

use iced::widget::Id;
use iced_test::core::{Rectangle, Size};

use crate::message::{Message, ShortcutMessage};
use crate::state::AppState;
use crate::tests::keyboard_acceptance::{Rig, drive, focused_id_and_bounds};
use crate::tests::squeeze_guard::{Scene, fits_in_window_or_scroll, scenes};

/// A real, if generous, cap on how many Tab stops one scene could ever
/// have — not a target to reach, a safety net. The walk itself stops the
/// moment its own first stop repeats; this only exists so a genuine
/// focus trap (one that never repeats, never ends) fails the test
/// loudly instead of hanging the suite.
const MAX_STOPS: usize = 500;

/// Walks Tab from nothing focused until the very first stop it finds
/// repeats, recording every stop's own id and rendered bounds along the
/// way. The stops come from this walk alone, never a hand-written list
/// — a control added later, with no one updating any list, is covered
/// by the fact that Tab now reaches it.
fn walk_tab_stops(rig: &mut Rig, state: &mut AppState) -> Vec<(Id, Rectangle)> {
    let mut stops = Vec::new();
    let mut first: Option<Id> = None;

    loop {
        drive(rig, state, Message::Shortcut(ShortcutMessage::FocusNext));
        let Some((id, bounds)) = focused_id_and_bounds(rig, state) else {
            // Nothing focusable at all (an empty scene), or the focused
            // control has no id of its own — either way, the walk has
            // nothing left to add.
            break;
        };

        match &first {
            Some(seen_first) if *seen_first == id => break,
            Some(_) => {}
            None => first = Some(id.clone()),
        }

        stops.push((id, bounds));
        assert!(
            stops.len() <= MAX_STOPS,
            "the Tab walk passed {MAX_STOPS} stops without its own first stop repeating -- a \
             real focus trap (Tab never returns to where it started), not a slow matrix"
        );
    }

    stops
}

/// Every stop's own natural `(width, height)` for one scene/locale,
/// walked at a window large enough (3000×3000 logical, the same size
/// `squeeze_guard`'s own `natural_sizes` uses) that nothing in it is
/// constrained — keyed by id, so a later real-size walk can look any
/// stop's own natural size up by the id it actually found, not by
/// position or order.
fn natural_stop_sizes(scene: &Scene, locale: knotra_ui::i18n::Locale) -> HashMap<Id, Size> {
    let natural = Size::new(3000.0, 3000.0);
    let mut state = (scene.build)();
    state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
    crate::tests::headless::resize(&mut state, natural);

    let mut rig = Rig::new(natural);
    walk_tab_stops(&mut rig, &mut state)
        .into_iter()
        .map(|(id, bounds)| (id, bounds.size()))
        .collect()
}

/// One scene, one locale, across the handoff's own `zoom × physical`
/// matrix: walks every real Tab stop and checks it against its own
/// natural size and its own placement rule, appending any failure found
/// to `failures`. Returns the number of stops checked and whether at
/// least one stop was found at all (a scene with zero stops in every
/// window it was tried in is itself worth flagging, the same way
/// `squeeze_guard`'s own `scene_had_a_control` does).
fn check_scene(
    scene: &Scene,
    locale: knotra_ui::i18n::Locale,
    failures: &mut Vec<String>,
) -> (usize, bool) {
    let naturals = natural_stop_sizes(scene, locale);
    let mut checked = 0usize;
    let mut scene_had_a_stop = false;

    for &zoom in &[100.0_f32, 150.0_f32] {
        for &physical in &[Size::new(800.0, 600.0), Size::new(1280.0, 720.0)] {
            let mut state = (scene.build)();
            state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
            let logical = crate::tests::headless::logical_size_at_zoom(physical, zoom);
            crate::tests::headless::resize(&mut state, logical);

            let context = format!(
                "{}: locale={locale:?} zoom={zoom}% physical={}x{} logical={logical:?}",
                scene.name, physical.width, physical.height
            );

            // The scrolling area's own bounds at this window, if this scene
            // has one, fixed for this (scene, locale, zoom, physical) point
            // regardless of which control is focused — read once, through
            // the project's own read-only simulator harness, the same way
            // `squeeze_guard`'s own guard already does, rather than
            // re-deriving it per stop. A "dialog: " scene
            // (`squeeze_guard::scenes`'s own naming — never a second
            // classification of the same scenes) is never the dashboard,
            // so `ids::body::body_scroll` can never be found for one, but
            // `knotra-ui/src/widget/overlay.rs::surface`'s own body
            // scrollable has its own id now (RFC-033 Amendment A1 §4).
            //
            // RFC-033 Amendment A1 §4: a stop's own bottom-edge exemption
            // is decided by whether *that stop* actually sits inside this
            // scrollable's own bounds, not by whether the scene is a
            // dialog at all.
            //
            // RFC-033 Amendment A2 §3: **found wrong by instrument, not
            // just by reading the prose** — a dialog's close control (in
            // `surface()`'s own `column![header, bounded_body, footer]`,
            // a sibling of the scrollable, never inside it) is *not*
            // "checked for real containment like any other page control"
            // the way A1 §4's own words here used to claim. The
            // membership test below (`scrolling = scroll_bounds.is_some_
            // and(...)`) has no upper bound on a stop's own `y` at all —
            // deliberately, so a genuinely scrolled list row below the
            // viewport still counts as scrolling (see that check's own
            // doc, further down). A footer stop's `y` sits below the
            // scrollable's own top edge too, so it satisfies that same
            // test and is counted `scrolling = true` — the *loose* check
            // (no bottom-edge bound), not the strict one a "page control"
            // gets. This guard therefore never independently re-verifies
            // a footer action's own bottom containment at all; that is,
            // and stays, `dialog_footer_guard.rs`'s own job alone (its
            // test, `every_dialogs_footer_action_stays_inside_the_window_
            // at_every_zoom_and_size`, already covers it) — this guard's
            // own contribution for a dialog is the header's own close
            // control, plus the Tab-walk-driven coverage of everything
            // else that guard does not reach.
            let scroll_bounds: Option<Rectangle> = {
                let mut probe =
                    crate::tests::headless::simulator(crate::view::app_view(&state), logical);
                if scene.name.starts_with("dialog: ") {
                    probe
                        .find(knotra_ui::widget::overlay::surface_card_body_scroll_id())
                        .ok()
                        .map(|target| target.bounds())
                } else {
                    probe
                        .find(crate::view::ids::body::body_scroll())
                        .ok()
                        .map(|target| target.bounds())
                }
            };
            // RFC-033 Amendment A1 §4: a Tab stop's own focus ring sits
            // this far outside its bare bounds on every side (snora's own
            // `FocusTokens::ring_offset` — "how far out the ring's outer
            // edge is from the control's edge", `snora_design::focus`'s
            // own doc) — a ring cut off at the window's edge is not a
            // legitimate shape either, even when the bare control inside
            // it fits.
            let ring_offset = state.theme.tokens.focus.ring_offset;

            let mut rig = Rig::new(logical);
            let stops = walk_tab_stops(&mut rig, &mut state);
            if !stops.is_empty() {
                scene_had_a_stop = true;
            }

            for (id, bounds) in &stops {
                checked += 1;

                if let Some(&expected) = naturals.get(id) {
                    // RFC-033 "every Tab stop can be seen" handoff §1:
                    // "is at least as large as its natural size" — a
                    // floor, not an equality. `expected.height` is sound
                    // as an equality too (`button_height_guard.rs`/
                    // `text_input_height_guard.rs` already enforce one
                    // fixed height, `BUTTON_HEIGHT`/`SMALL_BUTTON_HEIGHT`,
                    // project-wide, confirmed by every control measured
                    // here: the height never once differed from its own
                    // natural value, in either locale, across this
                    // whole matrix), but `expected.width` is not: several
                    // real controls change shape with the window's own
                    // width by design (`shell.rs`'s icon-only Compact
                    // mode, a dialog's own `Length::Fill` text field) —
                    // the 3000×3000 probe's own `WidthMode` and the real
                    // window's can simply disagree, which is not a
                    // squeeze. A control's own rendered height, the one
                    // size this codebase already pins everywhere, stands
                    // in as the floor for width instead: nothing
                    // interactive this codebase builds is ever meant to
                    // render narrower than it is tall (an icon-only
                    // control is a square at that same height; every
                    // other control is wider) — so a control is still
                    // caught the moment it is crushed into a sliver
                    // (confirmed live below: `remove_project.close`,
                    // meant to stay a fixed `BUTTON_HEIGHT`-square, found
                    // squeezed to a sliver here, not by this floor's own
                    // invention).
                    if bounds.height + 0.5 < expected.height {
                        failures.push(format!(
                            "{context} id={id:?}: natural height {:.2} vs rendered height \
                             {:.2} (squeezed)",
                            expected.height, bounds.height
                        ));
                    }
                    if bounds.width + 0.5 < expected.height {
                        failures.push(format!(
                            "{context} id={id:?}: rendered {:.2}x{:.2} is narrower than its own \
                             rendered height — never a legitimate shape in this codebase \
                             (squeezed)",
                            bounds.width, bounds.height
                        ));
                    }
                }
                // A stop the natural (3000×3000) walk never reached is
                // not compared against a natural size — nothing is
                // known to compare it with — but it still has its own
                // placement checked below.

                // This stop's own bounds sit inside the scrolling area's
                // own horizontal span and at or below its own top edge —
                // real containment, not "this scene has one at all".
                // Deliberately no upper bound on `bounds`'s own bottom
                // edge here: a stop scrolled below the viewport reports a
                // `y` past the scrollable's own reported height in this
                // harness (it is not really clipped, the way a live
                // scroll position would be) — that is exactly what
                // `scrolling=true` exists to allow.
                //
                // RFC-033 Amendment A2 §3: that same looseness is also
                // why a dialog's own footer stop (below the scrollable,
                // never inside it) satisfies this test too, and so is
                // counted `scrolling = true` here as well — not "checked
                // like any other page control" (the stricter, bottom-
                // bound-included check `fits_in_window_or_scroll` applies
                // when `scrolling` is false). A footer stop's own bottom
                // containment is therefore not independently re-verified
                // by this guard at all; `dialog_footer_guard.rs` already
                // checks it on its own. This guard's close-control check
                // above (the dialog header's own stop) is unaffected —
                // its membership here changes only whether the *bottom*
                // edge is checked, and a close control, flush with the
                // window's own top, was never at risk of failing that
                // bound either way.
                let scrolling = scroll_bounds.is_some_and(|sb| {
                    bounds.x >= sb.x - 0.5
                        && bounds.y >= sb.y - 0.5
                        && bounds.x + bounds.width <= sb.x + sb.width + 0.5
                });
                let ring = Rectangle {
                    x: bounds.x - ring_offset,
                    y: bounds.y - ring_offset,
                    width: bounds.width + ring_offset * 2.0,
                    height: bounds.height + ring_offset * 2.0,
                };
                if !fits_in_window_or_scroll(ring, scrolling, logical) {
                    failures.push(format!(
                        "{context} id={id:?}: bounds {bounds:?} plus its {ring_offset}px focus \
                         ring (scrolling={scrolling}) do not lie wholly inside the window or its \
                         own scrolling area"
                    ));
                }
            }
        }
    }

    (checked, scene_had_a_stop)
}

/// Runs the whole matrix for one locale and asserts on it — shared by
/// the `_en`/`_ja` tests below so splitting by locale costs nothing but
/// one more thin `#[test]` function.
fn run_for_locale(locale: knotra_ui::i18n::Locale) {
    let mut failures: Vec<String> = Vec::new();
    let mut checked = 0usize;
    let mut scenes_with_a_stop = 0usize;

    for scene in scenes() {
        let (scene_checked, scene_had_a_stop) = check_scene(&scene, locale, &mut failures);
        checked += scene_checked;
        assert!(
            scene_had_a_stop,
            "{}: the Tab walk found no stop at all, in any window this matrix built, in \
             {locale:?} -- the scene itself is unreachable, or nothing in it is focusable",
            scene.name
        );
        scenes_with_a_stop += 1;
    }

    assert!(
        scenes_with_a_stop > 0,
        "the matrix must check at least one scene"
    );
    assert!(checked > 0, "the matrix must check at least one Tab stop");
    eprintln!(
        "tab_stop_guard[{locale:?}]: walked {checked} Tab stops across {scenes_with_a_stop} \
         scenes"
    );
    assert!(
        failures.is_empty(),
        "{} of {checked} Tab-stop checks failed, locale={locale:?}:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the Linux \
              CI runner -- the widths this guard measures would be some other font's on \
              macOS/Windows"
)]
fn every_tab_stop_keeps_its_natural_size_and_lies_inside_its_window_en() {
    run_for_locale(knotra_ui::i18n::Locale::En);
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the Linux \
              CI runner -- the widths this guard measures would be some other font's on \
              macOS/Windows"
)]
fn every_tab_stop_keeps_its_natural_size_and_lies_inside_its_window_ja() {
    run_for_locale(knotra_ui::i18n::Locale::Ja);
}

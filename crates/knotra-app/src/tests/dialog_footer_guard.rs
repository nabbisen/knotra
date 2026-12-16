//! Task 143 §3 (Review 347 W2): every dialog's footer action must stay
//! inside the window, at every zoom/window-size `surface()` can actually
//! be asked to fit into — not only the 100%-zoom, 600px-minimum case the
//! removed `BODY_MAX_HEIGHT` constant assumed.
//!
//! Every `surface()` call site, enumerated by
//! `grep -rn "surface(" crates/knotra-app/src/view/*.rs crates/knotra-app/src/view/overlays/*.rs`
//! (twelve real call sites — a thirteenth match is `overlay.rs`'s own
//! function signature, not a caller):
//!
//! ```text
//! view/add_project_modal.rs:570:        surface(
//! view/command_palette.rs:106:            surface(
//! view/overlays/changelog.rs:183:            surface(
//! view/overlays/conflict.rs:181:                surface(
//! view/overlays/conflict.rs:549:            surface(
//! view/overlays/context_switch.rs:389:            surface(
//! view/overlays/freezer.rs:504:            surface(
//! view/overlays/smart_pull.rs:516:            surface(
//! view/remove_project_dialog.rs:76:            surface(
//! view/shortcuts_overlay.rs:200:            surface(
//! view/workspace_manager.rs:153:            surface(
//! view/workspace_manager.rs:238:            surface(
//! ```
//!
//! Three of the twelve have no footer action for this guard to check, for
//! reasons that are facts about their own layout, not gaps here:
//! - `command_palette`/`shortcuts_overlay`: `surface()`'s own `footer`
//!   argument is literally `Space::new()` in every phase — there is no
//!   action in it that could go missing.
//! - `changelog`: Copy/Close live inside `body`, not in `surface()`'s
//!   footer slot (`changelog_modal`'s own comment explains why) — they
//!   already scroll with the body and so can never be clipped by a
//!   footer-height bug the way a real footer action can.
//!
//! The other nine real footer actions, each case below in its own fullest
//! reachable state, are checked across all four zoom/window combinations
//! the task names. `smart_pull`'s case is "Get latest safely's plan" — the
//! task's own named example.
//!
//! RFC-033 Amendment A1 R3 ("a reason never moves or hides a neighbour")
//! adds two things on top of the above:
//! - every `Case` with a Cancel of its own (`cancel_id: Some(_)`) now also
//!   has its Cancel checked for containment, and for sharing a top edge
//!   with the primary action, by
//!   `cancel_and_primary_share_a_top_edge_at_every_zoom_and_size` below.
//! - `ui.find` cannot locate a *disabled* control by its `Id` (the same
//!   focus-reachability gap `case_save_release_point`'s own doc comment
//!   names above), but it can still find a disabled button's own label
//!   by its visible text — so the actual regression case (a reasoned,
//!   disabled primary) is checked by comparing Cancel's and the
//!   primary's own label top edges this way
//!   (`a_reasoned_disabled_primarys_label_shares_a_top_edge_with_cancel`
//!   below).
#![cfg(test)]

mod fixtures;
mod tests;

pub(crate) use fixtures::cases_for_squeeze_check;

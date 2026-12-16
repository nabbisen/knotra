//! RFC-074 Amendment A1 (D6): no action may read the raw selection
//! (`state.selection.selected_ids`) directly — only ticks that are also
//! shown (`AppState::selection_summary().selected_ids`) may drive what
//! Check for updates, Get latest safely, Save release point, Change work
//! area, Generate notes or the command palette act on. A raw read bypasses
//! that filter silently, exactly the shape RFC-074 Amendment A1 found four
//! times over: `app/sync.rs` (Check for updates; Get latest safely),
//! `app/freezer.rs` (Save release point), and `state/palette.rs` (the
//! palette's availability).
//!
//! **Two files are allowed to contain the literal `selection.selected_ids`:**
//!
//! - `state.rs` — the selection model itself: `SelectionState`'s own
//!   methods, and `AppState::selection_summary()`'s own computation of
//!   "ticked and shown," both have to read the raw field to define it.
//! - `view/selection_bar.rs` — the one legitimate exception. The bar's
//!   "Selected but not shown: n" line (RFC-074 Amendment A1 §3) exists
//!   *only* to report the raw-vs-shown gap, so it alone needs both counts
//!   to subtract.
//!
//! Scans `app/`, `view/`, `state.rs` and `state/` — where a message handler
//! or a view function could read the selection to decide what to act on or
//! display. `tests.rs` and `keyboard_acceptance.rs` (which construct and
//! assert on the raw selection directly, by design, to set up and verify
//! scenarios) are test-only files outside that scope and are not scanned.
//!
//! Text-scanning, not a real parser — same tradeoff every other guard in
//! this project accepts.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped binary.

#[cfg(test)]
mod tests;

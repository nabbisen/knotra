//! RFC-033 Amendment A6, K2: "a control is never drawn smaller than its own
//! natural size. When room runs out, the scrollable area gives way: the
//! project list, a dialog's body. Controls never shrink."
//!
//! **The gap this closes.** `label_overflow_guard.rs` and
//! `dialog_footer_guard.rs` both already check that a control's bounds lie
//! *wholly inside* the window — but a control iced's own flex layout has
//! compressed below its natural size, rather than pushed off an edge,
//! still reports bounds wholly inside the window (found live:
//! at 1280×720/150%/Japanese, in selection mode after a failed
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
//! already capped to it. RFC-079's × going to width 0 was
//! the same mechanism, one row over: "two fixes of one symptom mean a
//! class" ([`crate::label_overflow_guard`]'s own precedent,
//! restated here).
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
//! control ids this amendment's own evidence section
//! names): render the scene once in a window large enough that nothing is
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

mod fixtures;
mod shell_name_budget;
mod tests;

/// RFC-033 "every Tab stop can be seen" handoff: `tab_stop_guard.rs`
/// reuses this guard's own scene list and placement rule rather than
/// keeping a second one of either.
pub(crate) use fixtures::{Scene, fits_in_window_or_scroll, scenes};

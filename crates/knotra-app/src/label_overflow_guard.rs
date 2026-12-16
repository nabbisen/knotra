//! Task 108 Amendment A1 §2, made strict by Task 110 §2 — every visible
//! button/chip label and status count fits inside its own control, with no
//! clamp, across language, zoom, window width and selection mode.
//!
//! **Enumeration, and why this checks a fixed list of catalog keys.**
//! `iced_test`'s public `Simulator` API only exposes `Selector::find()`
//! (stop at the first match) through `Simulator::find`/`click` — never
//! `Selector::find_all()` (`iced_selector`'s own `Finder<All<S>>`), which
//! is a `widget::Operation`, not a `Selector`, and so cannot be passed to
//! `Simulator::find`'s `S: Selector` bound. There is no other public
//! method on `Simulator` that runs an arbitrary `Operation`. A real
//! enumerate-everything probe was written and run to confirm this
//! directly rather than inferred from the type signatures alone; it is
//! not kept here. So this guard checks a fixed list of catalog keys the
//! view actually calls `state.t()` with for a button, chip or count
//! label, per the task's own fallback.
//!
//! **"Fits inside" means not clamped at all — exactly, not approximately.**
//! Task 108 A1's first version of this guard allowed a label to render as
//! little as 90% of its natural (unclamped) width, reasoning that the
//! remaining 10% was ordinary sub-pixel text-shaping variance. Task 110
//! §2 found that reasoning wrong: the Simulator lays out the same text in
//! the same font at a logical size on every call, so nothing about
//! shaping varies between two renders of the same label — any narrowing
//! at all is the clamp itself, just a smaller one. The 90% tolerance
//! passed a real, user-visible defect (Review 280 §2.1): at English,
//! zoom 150%, an 800px window (logical ~533, Compact), "Updates
//! available" rendered at 128.3px against its natural 133.3px (96.2%) —
//! comfortably inside the old 90% margin — because the chip had already
//! lost its own count digit to the clamp, and the "⋯" control for the
//! other two chips was pushed off the visible window entirely. Fixed in
//! the view (`toolbar.rs`'s chip row now wraps, matching the standard
//! composition's own five-chip row); this guard now requires a label's
//! rendered width to be within 0.5px of its natural width and its
//! height to equal its natural height exactly — a margin for float
//! rounding alone, not for anything text shaping could produce.
//!
//! **Beyond the label itself:** each visible chip's own status count
//! (its own `Candidate::Text`, not part of the label string), the
//! Compact composition's "⋯" overflow trigger, and the five
//! selection-mode action-bar buttons (`selection_bar.rs`, shown only
//! while `state.selection_mode`) are all checked the same way, and all
//! must lie inside the viewport — `x + width <= logical width` — since a
//! control can be unclamped and still pushed off-screen entirely (the
//! "⋯" control's own failure mode above), which the clamp check alone
//! does not catch.
//!
//! **Scope.** The dashboard's toolbar chips (`StatusFilter`'s five
//! labels, each with its own status count), the Compact "⋯" trigger,
//! "Arrange" (standard composition only — compact's own trigger is the
//! bare glyph "▾", not a translated label), "Select"
//! (`plain.selection.enter`), one project row's own action button, and
//! the five selection-mode action-bar buttons. A `NeedsHelp` row's
//! action is either "Resolve" (a merge conflict) or "Show details"
//! (every other `NeedsHelp` cause) — both built by the same
//! `row_action_button` (`row.rs`), with only the catalog key and style
//! function differing, so checking the fixture's conflict case exercises
//! the same construction code the other cause would. "Clear filters" and
//! the per-project name/selection-checkbox buttons (whose own label is
//! the project's name, not a catalog string) are out of this guard's
//! scope.

#[cfg(test)]
mod tests;

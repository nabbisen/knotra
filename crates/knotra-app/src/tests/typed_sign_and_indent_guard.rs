//! RFC-089 D6/D7: the view code of `knotra-app` and `knotra-ui` draws every
//! sign through a widget (`checkbox_control`, `status_badge`, an icon from
//! `widget/icon.rs`), and every indent through layout (`Padding`, `Space`),
//! never a character typed into a string literal. This guard keeps that
//! true.
//!
//! **Scope:** every file Git tracks under `crates/knotra-app/src/view/` and
//! `crates/knotra-ui/src/widget/` — production code only; a test file
//! (`tests.rs`, or anything under a `tests/` directory) is ignored, the
//! same split `test_layout_guard.rs` already draws. A comment line is
//! ignored too: a label like the old format string quoted above exists to
//! describe history, not to draw anything.
//!
//! **§1, signs.** A fixed denylist of the glyphs RFC-089 D6's own table
//! named as typed in view code: "⚡", "⎇", "⊞", "✓", "○", "⚠", "☑", "☐".
//! This is deliberately a denylist, not a classifier over every
//! non-text symbol — two glyphs already in view code today,
//! `activity_strip.rs`'s "⟳" and `shortcuts_overlay.rs`'s "↑"/"↓", are
//! outside D6's own named table and are not flagged here; the report on
//! this commit names them for the owner's own attention, as a gap this
//! guard knowingly leaves for a future RFC to close, not an oversight to
//! silently fix on this guard's own authority.
//!
//! **§2, indents.** A string literal whose content starts with two or
//! more ASCII spaces.
//!
//! **The Copy log exception.** `history.rs`'s `export_text` (D7's own
//! named exception, lines 725-744 before this commit) and `summarise_status`
//! (the `glyph` field it reads) are exempt from both checks, by function
//! name — matched structurally (a column-0 `fn <name>` line through its
//! own matching column-0 closing brace), not by file or line range, so it
//! keeps working if either function moves within the file.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped
//! binary.

#[cfg(test)]
mod tests;

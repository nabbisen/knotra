//! RFC-056 Stage 2 D4/R8: catches a raw `.size(<numeric literal>)` re-entering
//! the view tree. RFC-056 Stage 3 D5/R4 adds a second guard beside it: every
//! `body_size(`/`body_small_size(` call must carry a matching
//! `.line_height(...)` — the pairing Stage 3 exists to establish. RFC-071
//! Amendment A3 D14 adds a third: every remaining `body_small` *text* site
//! is pinned by file and count in `EXPECTED_BODY_SMALL_SITES`, the same
//! non-empty, justified-map shape `suppressions_guard.rs` and
//! `text_outside_catalog_guard.rs` use.
//!
//! `crates/knotra-app/src/view/` and `crates/knotra-ui/src/widget/` had 249
//! such call sites before Stage 2 — 159 via the retired `FONT_BODY`/
//! `FONT_SMALL` constants (and their `+ N.0` arithmetic), 90 as bare
//! literals, 38 of those below snora's 12px legibility floor. All 249 now
//! read a size from a `snora::design::style::text::*_size(tokens)` role
//! helper. This is the guard that keeps a literal from quietly coming back —
//! the same shape `suppressions_guard.rs` and `text_outside_catalog_guard.rs`
//! use for their own regressions, widened to a fourth source-scanning guard.
//!
//! **Text-scanning, not a real parser** — same tradeoff every guard in this
//! project accepts. Two things this scan deliberately does *not* count:
//!
//! - **Comment lines** (`//`, `///`, `//!`). A raw `.size(11)` is common
//!   prose when a doc comment explains what a role replaced — two
//!   fixed-width layout constants `detail_panel.rs` once carried (removed
//!   in RFC-071 Amendment A2, once their own guessed fit broke) did exactly
//!   this, describing their original fit. Counting lines like those would
//!   make the guard fail on migration notes, not on live code. A line is
//!   skipped whenever its trimmed text starts with `//` — this cannot be
//!   fooled by a real call site, since Rust syntax never places `.size(`
//!   at the start of a comment-opening line.
//! - **`.size(<identifier>)` calls that are not a bare number** —
//!   `checkbox.rs`'s `.size(BOX_SIZE)` sizes an icon glyph, not text, and a
//!   named constant is not the literal this guard exists to catch. The scan
//!   only flags a `.size(` immediately followed (after optional whitespace)
//!   by an ASCII digit.
//!
//! **Why the pairing check is assertable at all (Stage 3 §3/§4)**: Stage 3
//! applies `body`/`body_small` line-height *uniformly*, not per site judged
//! for whether it might wrap. That is what makes "every `body_size(`/
//! `body_small_size(` call has a paired `.line_height(...)`" a rule with no
//! exceptions to track — unlike `suppressions_guard.rs`'s non-empty
//! `EXPECTED` map, this guard's own map stays empty by design. `label_size(`/
//! `title_size(`/`heading_size(`/`display_size(` are deliberately **not**
//! checked for a pairing — `title` is byte-for-byte iced's own default
//! (1.3), and `label`/`heading` are tighter than default and single-line by
//! construction (RFC-056 Stage 3 §2); pairing them would be a defect this
//! guard would then have to un-invent. Do not widen this check to those four
//! roles without a decision to do so — silently "simplifying" the rule to
//! "every role gets a line-height" is exactly the drift this comment exists
//! to head off.
//!
//! The pairing scan walks the whole (comment-blanked) source as one string,
//! not line-by-line — `cargo fmt` wraps a long `.size(...).line_height(...)`
//! chain across several lines, so a per-line check would miss real pairs.
//! It does not compare the `.size(...)`/`.line_height(...)` call's argument
//! token for equality (e.g. catching a `tokens` paired with a stray
//! `other_tokens`) — every real call site in this codebase passes the same
//! binding to both, and a parser precise enough to compare expressions is
//! more machinery than this guard's stated tradeoff accepts.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped binary.

#[cfg(test)]
mod tests;

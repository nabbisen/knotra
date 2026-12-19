//! RFC-048 D4/R5: catches user-facing text that never reaches the catalog.
//!
//! Every existing guard (`dead_code_guard.rs`, `i18n.rs`'s guards) checks text
//! that already made it to `state.t()` or the catalog maps. None of them can
//! see a file that makes zero `t()` calls and hardcodes its strings directly
//! — `detail_panel.rs` did exactly that, for 21 strings, and every guard in
//! the project passed. This is the guard that closes that gap: it scans
//! `crates/knotra-app/src/view/` for `text("<letter>…")` and
//! `text(format!("<letter>…"))` — a literal string argument to `text(...)`
//! that starts with a letter — and asserts an exact expected map, the same
//! shape `dead_code_guard.rs` uses for its own dead-code suppressions.
//!
//! **What this guard cannot see** (say so, rather than let a reader assume
//! more coverage than exists):
//!
//! - **Bare values assigned to a variable and interpolated later** — the
//!   `"Yes"` / `"Unknown"` / `"No"` shape RFC-048 §1 found in
//!   `detail_panel.rs`, which the RFC's own initial survey (grepping for
//!   `text("…")` only) also missed for this exact reason. Those are not
//!   `text(...)` call arguments at their definition site.
//! - **Literals that do not start with a letter.** A string beginning with a
//!   digit or punctuation (not a glyph — glyphs are excluded on purpose, R8)
//!   would slip past the leading-letter check the same way a glyph does.
//! - **Struct fields populated from a `const` table** — a field access is
//!   not a literal, so no scan of `text(...)` call arguments will ever see
//!   it regardless of pattern. `shortcuts_overlay.rs`'s `BINDINGS: &[Binding]`
//!   was exactly this (its `context`/`desc` fields held real English text,
//!   rendered via `text(b.desc)`) until RFC-049 moved those fields to
//!   catalog keys resolved at render time — fixed now, but the blind spot
//!   itself is permanent: the next `const` table of `&'static str` UI text
//!   would be just as invisible here.
//! - **A literal that starts with a glyph but also carries real text** — the
//!   leading-letter check treats it the same as a pure-glyph string.
//!   `shortcuts_overlay.rs`'s `text("✕  Close")` was exactly this (`✕`
//!   leads, `Close` inside it was untranslated English) until RFC-049
//!   resolved the word through the catalog and kept only the glyph literal
//!   — fixed now, same permanent blind spot: a future glyph+text literal
//!   would slip past this check exactly the same way.
//!
//! Text-scanning, not a real parser — same tradeoff `dead_code_guard.rs` and
//! `i18n.rs`'s guards accept, and the same reason R3-style planted-violation
//! proof matters more than it would for a real parser.
//!
//! **A second scan root.** The `view/`-only scope above missed `workspace.rs`'s
//! `rfd::AsyncFileDialog::new().set_title("Select project folder")` — a
//! user-visible literal, but not a `text(...)` call, and not under `view/`
//! at all (the dialog is built in `app/`). A second scan below covers
//! `crates/knotra-app/src/app/` for a letter-led literal passed to
//! `set_title(`, `set_description(`, or `add_filter(` — `rfd`'s other
//! user-visible setters, included on the chance a future dialog call adds
//! one, not because any currently do.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped binary.

#[cfg(test)]
mod tests;

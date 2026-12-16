//! RFC-052 D2/D4: keeps every lint suppression, in every spelling, at a
//! justified and named floor — across all three crates.
//!
//! This replaces `dead_code_guard.rs` (RFC-043 D4/R5), which matched only
//! the literal string `#[allow(dead_code)]` in `crates/knotra-app/src/`.
//! Three files carried `#![allow(unused_imports, unused_variables,
//! dead_code)]` on line 1 — a strictly broader form, invisible to that
//! matcher — and five more suppressions across all three crates (two
//! `#[allow(clippy::large_enum_variant)]`, one `#[allow(unreachable_patterns)]`,
//! one `#[allow(clippy::too_many_arguments)]`, one more `#[allow(dead_code)]`
//! outside `knotra-app`) were never tracked by anything at all.
//!
//! This guard matches **any** `#[allow(...)]` or `#![allow(...)]` —
//! inner or outer, single- or multi-lint, any lint name, and any attribute
//! that merely *contains* `allow(` somewhere in its body (so
//! `#[cfg_attr(test, allow(dead_code))]`, the shape RFC-052 A1 narrowed
//! three of these to, is caught exactly as a bare `#[allow(dead_code)]`
//! would be — a guard that could not see its own handoff's output would
//! repeat the defect this RFC exists to fix). It scans `crates/`, covering
//! `knotra-app`, `knotra-ui` and `knotra-vcs`, and asserts an exact
//! expected map: the same shape `dead_code_guard.rs` used, widened in
//! scope rather than changed in kind.
//!
//! Text-scanning, not a real parser — same tradeoff `dead_code_guard.rs`
//! and `i18n.rs`'s guards accept. Bracket depth is tracked to find each
//! attribute's closing `]`, which is enough for every attribute shape this
//! guard has ever needed to match; none of them nest a `[`/`]` pair inside
//! their arguments.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped
//! binary.

#[cfg(test)]
mod tests;

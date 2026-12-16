//! RFC-080 D1/D2: a command knotra shows the user must never be built as
//! a `cd` step and the real command joined with `&&`, and no
//! `suggested_commands` value may be built with `format!` — that was
//! exactly how every pre-RFC-080 recovery/finishing command was built,
//! each one unquoted and Windows-broken. This guard scans every `.rs` file
//! under `crates/knotra-vcs/src` and fails if any string literal contains
//! the substring `cd {`, `&& git`, or `&& jj`, or if any
//! `suggested_commands` value is constructed via `format!`, so a future
//! change cannot silently reintroduce either shape.
//!
//! Text-scanning, not a real parser — same tradeoff `suppressions_guard.rs`
//! and `i18n.rs`'s own guards accept. This file's own doc comment above
//! names the literal patterns it scans for in prose; scanning it would
//! find those, not real code, so it excludes itself exactly as
//! `suppressions_guard.rs` excludes itself from its own scan.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped binary.

#[cfg(test)]
mod tests;

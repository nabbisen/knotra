//! RFC-081 D5: every [`knotra_vcs::RecoveryHint`] this codebase builds
//! names which situation it is, through `situation_kind`. The field is
//! `Option` only so a History file written before this field existed
//! (RFC-081 S6) still loads with `None` — a freshly *constructed* hint
//! must never be the same gap by omission. `#[serde(default)]` makes a
//! missing field silently become `None` at compile time, so nothing else
//! would catch a new construction site that forgets it.
//!
//! Text-scanning, not a real parser — the same tradeoff every guard in
//! this project accepts (`stash_guard.rs`, `process_command_guard.rs`).
//! Scans every `.rs` file under `crates/` (cross-crate: construction
//! sites live in both `knotra-vcs` and `knotra-app`), finds each
//! `RecoveryHint {` that is a construction (not the struct's own
//! definition, excluded by the `struct` keyword immediately before it),
//! and checks that its balanced `{...}` body contains `situation_kind:`.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped
//! binary.

#[cfg(test)]
mod tests;

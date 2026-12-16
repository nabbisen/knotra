//! Task 144 §4: a guard so the class of defect §3 fixed cannot come back
//! — a `format!` in `knotra-app` (not tests) that joins a `t(` result with
//! anything but a named placeholder and an allow-listed separator.
//!
//! **Text-scanning, not a real parser** — the same tradeoff every guard in
//! this project accepts (`process_command_guard.rs`, `suppressions_guard.rs`,
//! `i18n.rs`'s own guards). Comment lines are blanked before the scan, the
//! same way `process_command_guard.rs` does, so this file's own prose does
//! not count as a hit.
//!
//! **What this guard cannot see:**
//!
//! - **A file whose own test module is not the single trailing `mod tests {`
//!   this project's files universally end with** — the scan truncates each
//!   file at that marker (so a test asserting a whole sentence with
//!   `format!` + `.t(` is never itself a false positive), and a production
//!   `format!` placed *after* that marker would be invisible. No file in
//!   this crate does that today.
//! - **`concat!`/`push_str`** — the task names these for §2's enumeration,
//!   but every real site this crate's own probe found was a `format!`; this
//!   guard, like the task's own §4 wording, scans only `format!`.
//! - **A `.t(` call reached through a variable rather than written inline**
//!   inside the `format!` call itself — the same blind spot
//!   `text_outside_catalog_guard.rs` already documents for its own scan.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped binary.

#[cfg(test)]
mod tests;

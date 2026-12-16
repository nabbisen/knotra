//! RFC-076 stage 2 §0 (Review 332 §1): a lint that runs on only one
//! platform cannot see code compiled only on the others. `clippy.toml`'s
//! `disallowed-methods` forbids `std::process::Command::new` outside
//! `knotra_vcs::process::host_command` (RFC-068 D1), so a Flatpak build
//! always runs the user's own `git`/`jj`/tools — but CI's clippy job runs
//! on Linux alone, so a `#[cfg(windows)]`-only call (`knotra-vcs/src/
//! scan.rs`'s own junction test, before this guard existed) compiled on
//! no platform clippy ever lints, and went unseen.
//!
//! This guard is a plain text scan instead: it reads every `.rs` file
//! under `crates/` regardless of what `cfg` gates it, so a call hidden
//! behind any platform's own `#[cfg(...)]` is seen exactly the same as
//! one that compiles everywhere.
//!
//! **Text-scanning, not a real parser** — the same tradeoff every guard
//! in this project accepts (`suppressions_guard.rs`, `i18n.rs`'s own
//! guards). Comment and doc-comment lines are blanked before the scan, so
//! this file's own prose (which names the literal pattern) and any other
//! comment mentioning `Command::new` are not mistaken for a real call.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped
//! binary.

#[cfg(test)]
mod tests;

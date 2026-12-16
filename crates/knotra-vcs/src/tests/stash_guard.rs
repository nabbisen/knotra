//! RFC-081 D9 S1: "knotra runs no other `stash` subcommand on any other
//! entry, anywhere." This guard scans every `.rs` file under
//! `crates/knotra-vcs/src` for a `run_git`/`git_stdout` call whose
//! argument array starts with `"stash"`, and fails unless its shape is one
//! of the three `smart_pull` actually uses:
//!   - `["stash", "push", "-m", "knotra-smart-pull"]` — exactly this
//!     message, naming the one entry knotra will later look for by id;
//!   - `["stash", "list", ...]` — read-only;
//!   - `["stash", "pop", <slot>, ...]` with an explicit third argument
//!     (the `stash@{n}` reference) — never a bare `stash pop`, which acts
//!     on whatever is on top of the stack *now*, not necessarily the entry
//!     knotra itself just saved.
//!
//! Text-scanning, not a real parser — same tradeoff `shell_safety_guard.rs`
//! accepts, and for the same reason: a `format!`/AST-level guard would cost
//! far more than the risk of a future contributor finding a new way to
//! spell a call these patterns miss. Only `run_git(`/`git_stdout(` call
//! sites are scanned (not every bare string `"stash"` in the crate), so a
//! test fixture that merely exercises command *quoting* with a `stash`
//! example (`command_line.rs`'s `cases()`) is not a real invocation and is
//! correctly left alone — it never reaches a function that executes a
//! process.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped binary.

#[cfg(test)]
mod tests;

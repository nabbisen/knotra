//! Task 121 §3 (widened by Task 123 §3): every bold run in
//! `docs/src/guide/*.md`, `docs/src/quickstart.md`, `docs/src/introduction.md`,
//! `docs/src/reference/*.md`, and `README.md` that names a UI control must
//! spell it exactly as `knotra-ui`'s own English catalog does — the
//! instrument the task itself asks for, so a renamed button or window
//! cannot silently drift from what the guide says again.
//!
//! `contributing/` stays out of scope on purpose — Task 123 §3: those pages
//! are dated snapshots (`ui-ux-handoff.md`/`ui-ux-redesign.md` say so in
//! their own first lines), not a claim about today.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped binary.

#[cfg(test)]
mod tests;

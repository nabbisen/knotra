//! RFC-082 D5: a tracked code, CI or config file cites no private
//! document — no developer-task number, no internal-review or -report
//! number, and no path naming the owner's private working folder or its
//! request folder. Each of those is a document the repository does not
//! contain; a comment that cites one sends the reader somewhere they
//! cannot open. The fix is either to drop the citation (the point already
//! stands on its own), restate it in plain words, or point at a public
//! RFC or handoff instead (RFC-082 D3).
//!
//! RFC-082 D5 exempts two things, each matched structurally rather than
//! by file name: the one block in `rfcs/README.md` that exists to record
//! these very numbers (D2), and the one line in `.gitignore` that keeps
//! the private folder out of the repository at all. Everything else in
//! either file, if either is ever brought into scope, is still checked.
//!
//! **Scope, for now:** `crates/`, `.github/`, and `.gitignore` (recursive
//! or whole-file respectively), plus `.cargo/config.toml`, `about.toml`
//! and `deny.toml` by name — RFC-082 D5's "code, CI and config" step.
//! `rfcs/`, `ROADMAP.md` and `CHANGELOG.md` are deliberately not yet
//! scanned: most of `rfcs/` still records the very history this RFC is
//! cleaning up release by release (D1), and scanning it now would fail
//! on work this guard is not here to judge.
//!
//! **Self-matching:** this guard's own source never spells out, as one
//! contiguous piece of text, any of the things it looks for — not the
//! keyword-plus-number shapes, and not the private folder's own name.
//! Every one of those is assembled at runtime from smaller pieces that do
//! not themselves look like a match, so a plain text search of this file
//! (which is itself in scope) finds nothing, and the planted-violation
//! tests that prove each shape is actually caught build their fixture
//! text the same way.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped
//! binary.

#[cfg(test)]
mod tests;

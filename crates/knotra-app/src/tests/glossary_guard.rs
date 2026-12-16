//! RFC-073 A8 handoff D22: `docs/src/reference/glossary.md`'s status
//! vocabulary table names each term's own catalog key and its Japanese
//! text, so this reads the table back against the live catalog — the
//! instrument the handoff itself asks for, so a renamed term cannot
//! silently drift from what the glossary says again.
//!
//! Amendment A3 §2 (Review 372 R4): the original version of this guard
//! `continue`d past any row it could not parse — including every row whose
//! key column held `—` rather than a backtick-quoted key, which is exactly
//! the shape "the list" (no catalog key of its own) needs, so that one row
//! type was silently untested from the start. A row must now either parse
//! into a real catalog match or fail the test; `—` is accepted only for
//! the one term that has no key.
//!
//! `#[cfg(test)]`-only: this module never compiles into the shipped binary.

#[cfg(test)]
mod tests;

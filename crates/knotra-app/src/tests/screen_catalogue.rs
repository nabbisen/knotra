//! RFC-084 handoff "every screen, drawn on demand": a catalogue of
//! `AppState`s, one per screen/state a user can meet, kept complete by the
//! compiler rather than by a hand-written list of states. [`coverage`]
//! holds one exhaustive `match` (no `_` arm) per listed type, mapping each
//! variant to the catalogue [`entry::Entry`] (or entries) that show it, or
//! to a written reason no user can ever see it; a new variant there is a
//! compile error here until this module names it.
//!
//! `RecoverySituation` and `GitOperation` (both `#[non_exhaustive]`, so a
//! `match` with no `_` arm is not available outside `knotra-vcs`) are
//! listed by hand in [`coverage::hand_listed`] instead — the compiler does
//! not check those two lists; a change to either type's variants must be
//! reconciled here by a person, not a build failure.
//!
//! [`entry::entries`] is the catalogue itself. [`tests`] holds the one
//! "ordinary", fast test this handoff asks for (§2/§6): every name a
//! coverage match gives is a real entry, every entry builds, and no two
//! entries share a name. [`drawing`] is §4's `#[ignore]`d test that
//! renders every entry to a PNG, run only on demand — see its own module
//! doc comment for the exact command.
#![cfg(test)]

mod builders;
mod coverage;
mod drawing;
mod entry;
mod tests;

pub(crate) use entry::entries;

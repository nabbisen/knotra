//! RFC-084 §2: one exhaustive `match` per listed type (no `_` arm), mapping every
//! variant to the catalogue entry (or entries) that shows it, or to a
//! written reason no user can ever see it. Adding a variant to any type
//! `app_types`/`vcs_types` names is a compile error here until this module
//! names it too.
//!
//! [`hand_listed`] covers the two types this mechanism cannot reach
//! (`RecoverySituation`, `GitOperation`, both `#[non_exhaustive]` outside
//! `knotra-vcs`) — a hand-kept list instead, read by a person, not the
//! compiler.

pub(super) mod app_types;
pub(super) mod hand_listed;
pub(super) mod vcs_types;

pub(super) enum Coverage {
    ShownBy(&'static [&'static str]),
    Unreachable(&'static str),
}

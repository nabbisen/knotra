//! RFC-084 §2: `RecoverySituation` and `GitOperation` are `#[non_exhaustive]`
//! outside `knotra-vcs`, so a `match` with no `_` arm is not available to
//! this module the way it is for every other type `coverage` names. These
//! two tables are kept by a person; **the compiler does not check them**
//! — a variant added to either type will not fail this crate's build, and
//! must be reconciled here by whoever adds it.
//!
//! Every next-step sentence is in at least one picture: both tables below
//! name every variant of their type, with the one real entry that shows
//! it.

/// `knotra_vcs::GitOperation`'s five variants, each with the one entry
/// that pictures `ConflictOutcome::Stopped` for it.
pub(in crate::tests::screen_catalogue) const GIT_OPERATION_TABLE: &[(&str, &str)] = &[
    ("Merge", "resolve-done-stopped-merge"),
    ("CherryPick", "resolve-done-stopped-cherry-pick"),
    ("Revert", "resolve-done-stopped-revert"),
    ("Rebase", "resolve-done-stopped-rebase"),
    ("Am", "resolve-done-stopped-am"),
];

/// `knotra_vcs::model::operation::RecoverySituation`'s ten variants, each
/// matched against the one real call site that produces it
/// (`app/shared.rs`'s `apply_recovery_result_rule`'s generic defaults;
/// `knotra-vcs`'s `git.rs`/`jj.rs` `smart_pull`/`switch_context`'s own
/// specific hints) and the catalogue entry that shows it through that
/// same window — all ten are pictured.
pub(in crate::tests::screen_catalogue) const RECOVERY_SITUATION_TABLE: &[(&str, Option<&str>)] = &[
    ("WorkNotRestored", Some("get-latest-done-work-not-restored")),
    (
        "ChoiceNeededAfterUpdate",
        Some("get-latest-done-choice-needed-after-update"),
    ),
    ("WorkNotFound", Some("get-latest-done-work-not-found")),
    ("HistorySplit", Some("history-entry-open-with-failure")),
    ("FetchFailed", Some("get-latest-done-fetch-failed")),
    ("GetLatestFailed", Some("get-latest-done-generic-failure")),
    (
        "ReleasePointNotSaved",
        Some("release-point-done-rolled-back"),
    ),
    (
        "SwitchBlockedByChanges",
        Some("change-work-area-blocked-by-changes"),
    ),
    ("SwitchFailed", Some("change-work-area-failed")),
    (
        "ReleasePointNotRemoved",
        Some("release-point-done-rollback-failed"),
    ),
];

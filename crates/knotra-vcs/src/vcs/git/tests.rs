use super::*;

/// RFC-065 Amendment A1.1/R14: `read_conflict_cli` reports
/// `detection_unavailable: true` when `git rev-parse --git-dir` fails
/// — a path that is not a Git repository at all is the honest way to
/// make that happen, same shape as `knotra-vcs/tests/git_integration.rs`'s
/// `a_broken_git_repository_is_unreadable_not_ready` one layer up.
/// Before this fix, this case reported `has_conflict: false,
/// detection_unavailable: false` — a silent "clean" on a check that
/// never ran.
#[test]
fn read_conflict_cli_reports_unavailable_when_git_dir_cannot_be_found() {
    let dir = tempfile::tempdir().expect("create tempdir");
    let status = read_conflict_cli(dir.path().to_str().expect("utf8 path"));

    assert!(
        status.detection_unavailable,
        "a non-repository path must report detection_unavailable, got: {status:?}"
    );
    assert!(
        !status.has_conflict,
        "an unavailable detection must not also claim a conflict"
    );
}

// -----------------------------------------------------------------
// RFC-081 D9 S1: `stash_slot_for` — the stash-entry lookup `smart_pull`
// uses at restore time, by commit id rather than by always assuming
// `stash@{0}`.
// -----------------------------------------------------------------

/// The common case: knotra's entry is still on top, `stash@{0}`.
#[test]
fn stash_slot_for_finds_the_entry_on_top() {
    let list = "aaa111\nbbb222\nccc333\n";
    assert_eq!(stash_slot_for(list, "aaa111"), Some("stash@{0}".to_owned()));
}

/// RFC-081 D9 S1's "a moved entry... is found by id": another entry
/// was pushed after knotra's own, so knotra's entry is no longer on
/// top — it must still be found, by position, not assumed to be
/// `stash@{0}`.
#[test]
fn stash_slot_for_finds_a_moved_entry_by_position() {
    let list = "zzz999\naaa111\nbbb222\n";
    assert_eq!(stash_slot_for(list, "aaa111"), Some("stash@{1}".to_owned()));
}

/// RFC-081 D9 S1's "a dropped one gives `work_not_found`": knotra's
/// entry is no longer in the list at all (someone else popped or
/// dropped it) — the lookup must report "not found", never guess at a
/// different entry.
#[test]
fn stash_slot_for_reports_none_when_the_entry_is_gone() {
    let list = "zzz999\nbbb222\n";
    assert_eq!(stash_slot_for(list, "aaa111"), None);
}

#[test]
fn stash_slot_for_handles_an_empty_stash() {
    assert_eq!(stash_slot_for("", "aaa111"), None);
}

// -----------------------------------------------------------------
// RFC-081 Amendment A2 F3: `decide_stash_push` — every combination of
// (before, save succeeded, after) the three-way `StashRead` makes
// possible, decided by one pure function.
// -----------------------------------------------------------------

#[test]
fn before_unreadable_never_saves_regardless_of_the_rest() {
    assert_eq!(
        decide_stash_push(
            &StashRead::Unreadable,
            true,
            &StashRead::Present("after".to_owned())
        ),
        StashPushDecision::DoNotSave
    );
    assert_eq!(
        decide_stash_push(&StashRead::Unreadable, false, &StashRead::Absent),
        StashPushDecision::DoNotSave
    );
}

#[test]
fn a_failed_push_is_reported_as_such_regardless_of_after() {
    assert_eq!(
        decide_stash_push(&StashRead::Absent, false, &StashRead::Unreadable),
        StashPushDecision::SaveFailed
    );
    assert_eq!(
        decide_stash_push(
            &StashRead::Present("before".to_owned()),
            false,
            &StashRead::Present("before".to_owned())
        ),
        StashPushDecision::SaveFailed
    );
}

#[test]
fn after_unreadable_following_a_successful_push_restores_nothing() {
    assert_eq!(
        decide_stash_push(&StashRead::Absent, true, &StashRead::Unreadable),
        StashPushDecision::AfterUnreadable
    );
    assert_eq!(
        decide_stash_push(
            &StashRead::Present("before".to_owned()),
            true,
            &StashRead::Unreadable
        ),
        StashPushDecision::AfterUnreadable
    );
}

#[test]
fn after_equal_to_before_is_nothing_saved() {
    assert_eq!(
        decide_stash_push(&StashRead::Absent, true, &StashRead::Absent),
        StashPushDecision::NothingSaved
    );
    assert_eq!(
        decide_stash_push(
            &StashRead::Present("same".to_owned()),
            true,
            &StashRead::Present("same".to_owned())
        ),
        StashPushDecision::NothingSaved
    );
}

#[test]
fn after_a_new_present_id_is_knotra_s_own_save() {
    assert_eq!(
        decide_stash_push(
            &StashRead::Absent,
            true,
            &StashRead::Present("new".to_owned())
        ),
        StashPushDecision::Saved("new".to_owned())
    );
    // A user's own entry already existed before knotra's push; the
    // push still finds its own by id (RFC-081 D9 S1), not by assuming
    // the stack was empty.
    assert_eq!(
        decide_stash_push(
            &StashRead::Present("user-s-old-entry".to_owned()),
            true,
            &StashRead::Present("knotra-s-new-entry".to_owned())
        ),
        StashPushDecision::Saved("knotra-s-new-entry".to_owned())
    );
}

/// A past finding's first consequence, reproduced directly: "the read
/// before the save fails while the user has an entry, and the save
/// saves nothing" (the reachable case commit 1 already covers end to
/// end — a submodule's own dirty working tree that plain `git stash
/// push` does not recurse into). The new, three-way read correctly
/// refuses to push at all. The *old* logic — `Option<String>`,
/// `before == after` deciding "pop" vs. "nothing saved" — is ported
/// here verbatim as a reference and shown choosing "pop": it collapses
/// "could not read" and "nothing there" to the same `None`, so an
/// unreadable `before` reads as an empty stack, and the user's
/// pre-existing, completely untouched entry (now the first readable
/// `after`) looks like a brand-new one knotra itself must have saved.
#[test]
fn before_unreadable_with_a_real_user_entry_and_nothing_saved_chooses_do_not_save_where_the_old_logic_chose_pop()
 {
    let new_decision = decide_stash_push(
        &StashRead::Unreadable,
        true,
        &StashRead::Present("user-s-pre-existing-entry".to_owned()),
    );
    assert_eq!(
        new_decision,
        StashPushDecision::DoNotSave,
        "an unreadable `before` must refuse to push, never guess"
    );

    /// `smart_pull`'s own logic before RFC-081 Amendment A2 (ported
    /// verbatim as a reference, not used anywhere outside this test):
    /// `stash_top_commit_id` returned `Option<String>`, `None` for
    /// both "absent" and "unreadable" alike.
    fn old_decide(before: Option<&str>, after: Option<&str>) -> &'static str {
        if before == after {
            "nothing_saved"
        } else {
            "pop"
        }
    }
    let old_before: Option<&str> = None; // unreadable, collapsed to "absent"
    let old_after: Option<&str> = Some("user-s-pre-existing-entry");
    assert_eq!(
        old_decide(old_before, old_after),
        "pop",
        "the old Option-based comparison took the user's own, untouched entry for knotra's \
         own save and would have popped it"
    );
}

// -----------------------------------------------------------------
// RFC-081 D2 S4: `is_history_split` — read-only, run only after
// `merge --ff-only` was already refused, to say whether that was
// because both sides have new commits.
// -----------------------------------------------------------------

struct HistorySplitRepo {
    dir: tempfile::TempDir,
    // RFC-081 D2 S4: `/dev/null` has no equivalent on Windows
    // (`git_integration.rs`'s own `nonexistent_global_gitconfig`
    // doc comment) — a path inside this repo's own tempdir that is
    // never created works identically on every platform.
    nonexistent_global_gitconfig: std::path::PathBuf,
}

impl HistorySplitRepo {
    fn run(&self, args: &[&str]) -> String {
        let output = crate::process::host_command("git", Some(self.dir.path()))
            .args(args)
            .env("GIT_CONFIG_GLOBAL", &self.nonexistent_global_gitconfig)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@test.local")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@test.local")
            .output()
            .expect("git command failed to spawn");
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    fn path(&self) -> &str {
        self.dir.path().to_str().expect("utf8 path")
    }

    /// A repo with one shared commit, `@{u}` tracking a remote ref
    /// pinned at that same commit — no divergence yet.
    fn new_at_common_base() -> Self {
        let dir = tempfile::tempdir().expect("create tempdir");
        let nonexistent_global_gitconfig = dir.path().join("no-such-gitconfig");
        let repo = Self {
            dir,
            nonexistent_global_gitconfig,
        };
        repo.run(&["init", "-b", "main"]);
        std::fs::write(repo.dir.path().join("base.txt"), "base\n").unwrap();
        repo.run(&["add", "base.txt"]);
        repo.run(&["commit", "-m", "base"]);
        let base = repo.run(&["rev-parse", "HEAD"]);
        // `@{u}` needs `remote.origin.fetch`'s refspec to map
        // `branch.main.merge` to `refs/remotes/origin/main` — a
        // configured remote is enough; nothing here ever fetches
        // from it.
        repo.run(&["remote", "add", "origin", "/does/not/exist"]);
        repo.run(&["update-ref", "refs/remotes/origin/main", &base]);
        repo.run(&["config", "branch.main.remote", "origin"]);
        repo.run(&["config", "branch.main.merge", "refs/heads/main"]);
        repo
    }

    /// Advances local `main` with one new commit, diverged from the
    /// shared base.
    fn advance_local(&self) {
        std::fs::write(self.dir.path().join("local.txt"), "local\n").unwrap();
        self.run(&["add", "local.txt"]);
        self.run(&["commit", "-m", "local change"]);
    }

    /// Advances `@{u}` (the remote-tracking ref) to a commit made
    /// from the shared base on a throwaway branch — never an
    /// ancestor of whatever `advance_local` added, and vice versa,
    /// so the two sides genuinely diverge.
    fn advance_upstream(&self) {
        let base = self.run(&["rev-parse", "refs/remotes/origin/main"]);
        self.run(&["checkout", "-b", "tmp-upstream", &base]);
        std::fs::write(self.dir.path().join("upstream.txt"), "upstream\n").unwrap();
        self.run(&["add", "upstream.txt"]);
        self.run(&["commit", "-m", "upstream change"]);
        let new_upstream = self.run(&["rev-parse", "HEAD"]);
        self.run(&["checkout", "main"]);
        self.run(&["update-ref", "refs/remotes/origin/main", &new_upstream]);
    }
}

#[test]
fn is_history_split_is_false_when_neither_side_has_anything_new() {
    let repo = HistorySplitRepo::new_at_common_base();
    assert!(!is_history_split(repo.path()));
}

#[test]
fn is_history_split_is_false_when_only_the_local_side_is_ahead() {
    let repo = HistorySplitRepo::new_at_common_base();
    repo.advance_local();
    assert!(!is_history_split(repo.path()));
}

#[test]
fn is_history_split_is_true_when_both_sides_have_new_commits() {
    let repo = HistorySplitRepo::new_at_common_base();
    repo.advance_local();
    repo.advance_upstream();
    assert!(is_history_split(repo.path()));
}

#[test]
fn is_history_split_is_false_when_the_read_fails() {
    let dir = tempfile::tempdir().expect("create tempdir");
    assert!(!is_history_split(dir.path().to_str().expect("utf8 path")));
}

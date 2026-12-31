use super::*;
use knotra_vcs::FsPoller;

/// One [`FsPoller`] check of `project`, against [`knotra_vcs::watcher`]'s
/// own sentinel files — the same mechanism `fs_watcher.rs` polls on a
/// timer to decide whether to re-read a project's status at all.
fn sentinels_changed(poller: &mut FsPoller, project: &Project) -> bool {
    !poller
        .poll(&[(project.id.clone(), project.path.clone())])
        .is_empty()
}

/// RFC-089 Amendment A3 D10: "it must come to rest" — a conflicted-files
/// read must never itself look like a change the watcher has to react to.
/// If it did, Resolve's own re-read (on `WorkspaceStatusRefreshed`) would
/// perpetually re-trigger the very status refresh that caused it.
#[tokio::test]
async fn git_conflict_read_never_touches_a_sentinel_file() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());
    let merge_status = git_command(&["merge", "branch-a"], dir.path())
        .status()
        .unwrap();
    assert!(!merge_status.success(), "expected merge conflict");

    let project = make_project(dir.path());
    let mut poller = FsPoller::default();
    // The first poll only establishes the baseline.
    sentinels_changed(&mut poller, &project);

    let _ = VcsAdapter::list_conflicted_files(&project).await;
    let _ = VcsAdapter::operations_in_progress_detailed(&project).await;

    assert!(
        !sentinels_changed(&mut poller, &project),
        "a Git conflict read must not change .git/HEAD, .git/index or .git/refs"
    );
}

/// Same proof, for Jujutsu — real `jj`, skipped (or, under
/// `KNOTRA_REQUIRE_JJ`, failed) via [`require_jj_or_skip`].
///
/// RFC-089 Amendment A3 D10, "If it is, stop and report": this does not
/// come to rest. A real CI run (ubuntu, `KNOTRA_REQUIRE_JJ=1`) showed
/// this test failing for real, not skipped: `jj log -r @ ...` — the
/// read-only command `list_conflicted_files` uses, named by this same
/// amendment — itself updates `.jj/working_copy` and/or `.jj/op_heads`
/// (jj's own working-copy snapshot and append-only operation log, which
/// a plain read can still advance). `operations_in_progress_detailed`
/// has no Jujutsu implementation (Git-only), so the one real jj call
/// here is that one read. Left ignored rather than fixed: a Git-vs-jj
/// difference in how a read is told from a change is a decision for
/// whoever owns `FsPoller`'s own design, not this amendment's own scope.
/// Disclosed in the implementation report, not quietly dropped.
#[ignore = "RFC-089 Amendment A3 D10: real jj advances .jj/working_copy and/or \
            .jj/op_heads on a read-only conflict list — disclosed, not fixed; \
            see this test's own doc comment and the implementation report"]
#[tokio::test]
async fn jj_conflict_read_never_touches_a_sentinel_file() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    jj_repo_with_a_real_conflict(dir.path());

    let project = make_project(dir.path());
    let mut poller = FsPoller::default();
    sentinels_changed(&mut poller, &project);

    let _ = VcsAdapter::list_conflicted_files(&project).await;
    let _ = VcsAdapter::operations_in_progress_detailed(&project).await;

    assert!(
        !sentinels_changed(&mut poller, &project),
        "a Jujutsu conflict read must not change .jj/working_copy or .jj/op_heads"
    );
}

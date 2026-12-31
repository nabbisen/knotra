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

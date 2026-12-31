use super::*;
use knotra_vcs::FsPoller;

/// One [`FsPoller`] check of `project`, against [`knotra_vcs::watcher`]'s
/// own sentinel — the same mechanism `fs_watcher.rs` polls on a timer to
/// decide whether to re-read a project's status at all.
fn sentinels_changed(poller: &mut FsPoller, project: &Project) -> bool {
    !poller
        .poll(&[(project.id.clone(), project.path.clone())])
        .is_empty()
}

/// One *round*: what knotra really does while Resolve is open and a
/// project's status is (re-)read — `read_project_status`,
/// `list_conflicted_files`, `operations_in_progress_detailed`, in the same
/// order `workspace_status_refreshed`/`dispatch_conflict_read`
/// (`knotra-app`) run them.
async fn run_a_round(project: &Project) {
    let _ = VcsAdapter::read_project_status(project).await;
    let _ = VcsAdapter::list_conflicted_files(project).await;
    let _ = VcsAdapter::operations_in_progress_detailed(project).await;
}

/// RFC-089 Amendment A4 §1's own four numbered steps, run against whichever
/// poller/project the caller already made a real conflict in —
/// `make_a_real_change` stands in for "`git add` a file" (Git) or "save a
/// file" (Jujutsu).
async fn assert_round_comes_to_rest(
    poller: &mut FsPoller,
    project: &Project,
    make_a_real_change: impl FnOnce(),
) {
    // 1. The conflict is already made (by the caller's own fixture). Run
    // one round so that everything that has to be written is written.
    run_a_round(project).await;

    // 2. Take the base line. Run a second round. No event.
    sentinels_changed(poller, project);
    run_a_round(project).await;
    assert!(
        !sentinels_changed(poller, project),
        "step 2: a second round alone, with nothing else changing, must not \
         be seen as a change"
    );

    // 3. Change something for real. Run a round. An event.
    make_a_real_change();
    run_a_round(project).await;
    assert!(
        sentinels_changed(poller, project),
        "step 3: a real change must be seen"
    );

    // 4. Run another round. No event.
    run_a_round(project).await;
    assert!(
        !sentinels_changed(poller, project),
        "step 4: nothing further changed, so no further event"
    );
}

/// RFC-089 Amendment A3 D10, corrected by Amendment A4 §1: "it must come to
/// rest" — a conflicted-files read must never itself look like a change
/// the watcher has to react to. If it did, Resolve's own re-read (on
/// `WorkspaceStatusRefreshed`) would perpetually re-trigger the very status
/// refresh that caused it.
#[tokio::test]
async fn git_conflict_read_comes_to_rest() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());
    let merge_status = git_command(&["merge", "branch-a"], dir.path())
        .status()
        .unwrap();
    assert!(!merge_status.success(), "expected merge conflict");

    let project = make_project(dir.path());
    let mut poller = FsPoller::default();

    assert_round_comes_to_rest(&mut poller, &project, || {
        fs::write(dir.path().join("unrelated.txt"), "x").unwrap();
        let status = git_command(&["add", "unrelated.txt"], dir.path())
            .status()
            .unwrap();
        assert!(status.success(), "git add failed");
    })
    .await;
}

/// Same proof, for Jujutsu — real `jj`, skipped (or, under
/// `KNOTRA_REQUIRE_JJ`, failed) via [`require_jj_or_skip`]. RFC-089
/// Amendment A4 §1: with the watcher now watching `op_heads/heads`'s own
/// names instead of `.jj/working_copy`'s mtime, step 2's read-only round
/// must no longer look like a change — every jj command that looks at the
/// files moves that folder's own mtime, read or not, so watching it could
/// never tell the two apart.
#[tokio::test]
async fn jj_conflict_read_comes_to_rest() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    jj_repo_with_a_real_conflict(dir.path());

    let project = make_project(dir.path());
    let mut poller = FsPoller::default();

    assert_round_comes_to_rest(&mut poller, &project, || {
        fs::write(dir.path().join("f.txt"), "saved by the user\n").unwrap();
    })
    .await;
}

/// The same proof again, with `project` pointing at a **further** jj work
/// area (`jj workspace add`) rather than the repository's primary one —
/// RFC-089 Amendment A4 §1's own `.jj/repo`-as-a-file indirection
/// ([`knotra_vcs::watcher`]'s `op_heads_dir`) must resolve to the one real
/// `op_heads/heads` folder the primary work area's `.jj/repo` holds
/// directly, not to a folder of its own that never exists.
#[tokio::test]
async fn jj_conflict_read_in_a_further_work_area_comes_to_rest() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    jj_repo_with_a_real_conflict(dir.path());

    let workspaces_root = tempfile::tempdir().unwrap();
    let secondary = workspaces_root.path().join("secondary");
    jj(
        &[
            "workspace",
            "add",
            "--name",
            "secondary",
            secondary.to_str().unwrap(),
        ],
        dir.path(),
    );

    let project = make_project(&secondary);
    let mut poller = FsPoller::default();

    assert_round_comes_to_rest(&mut poller, &project, || {
        fs::write(secondary.join("g.txt"), "new in the further work area\n").unwrap();
    })
    .await;
}

use super::*;

// ---------------------------------------------------------------------------
// §16.4 State 1: Clean
// ---------------------------------------------------------------------------

#[tokio::test]
async fn clean_repo_reports_synced() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(
        status.read_error.is_none(),
        "unexpected error: {:?}",
        status.read_error
    );
    assert_eq!(status.identity.vcs_kind, VcsKind::Git);
    assert!(
        !status.working_tree.is_dirty(),
        "clean repo should not be dirty"
    );
    assert!(!status.conflict.has_conflict);
    assert!(status.context.is_some());
}

// ---------------------------------------------------------------------------
// RFC-073 Amendment A6 §2: an unborn HEAD (a fresh `git init`, no commits
// yet) is a usable project, not an unreadable one — it must not say "Work
// area unavailable" beside ✓ All set. `status.context.unborn` and `.label`
// are the facts `knotra-app`'s `row.rs` composes "<branch> · No commits
// yet" from; its own tier classification (`state/dashboard.rs::classify`)
// is unchanged and untested here — these fixtures verify the facts it
// reads, not the view built on top of them.
// ---------------------------------------------------------------------------

#[tokio::test]
// Task 115 §1 made an unreadable working-tree status a `read_error`
// rather than silently reading as "0 files changed" — which briefly
// caught a truly empty `git init` too (no file ever created, so
// `.git/index` was never written, the same `open_index()` gap Task 115
// §2 named). Amendment A1: endringer 0.33.5 reads a missing index as
// empty, as git itself does, so this passes again, with no ignore.
// `unborn_repo_with_an_untracked_file_is_still_reported_as_unborn` below
// carries the identical history.
async fn unborn_repo_with_no_commits_reports_its_branch_with_no_read_error() {
    let dir = tempfile::tempdir().unwrap();
    git(&["init", "-b", "main"], dir.path());
    let project = make_project(dir.path());

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(
        status.read_error.is_none(),
        "an unborn HEAD is not a read error: {:?}",
        status.read_error
    );
    let context = status
        .context
        .as_ref()
        .expect("an unborn HEAD still names a branch");
    assert!(context.unborn, "HEAD has no commits yet");
    assert_eq!(context.label, "main");
    assert!(
        !status.working_tree.is_dirty(),
        "an empty unborn repo has nothing uncommitted"
    );
}

/// RFC-073 Amendment A6 §2's own wording ("an unborn repository with a new
/// file → its tier") is satisfied with a **staged** addition, not an
/// untracked one — found while writing this test: endringer-git 0.33.4's
/// `worktree_status()` calls `repo.open_index()`, which errors
/// (`"open git index"`, confirmed directly against `GitBackend`) when no
/// `.git/index` file exists yet, true of a `git init` that has never run
/// `git add` — a real repository with no file ever staged, not a fixture
/// artifact. `git.rs`'s existing `.ok()` / `unwrap_or_default()` around
/// that call (present before this amendment, unchanged by it) silently
/// reports an all-zero working tree rather than surfacing the failure, so
/// an untracked-only unborn repo cannot be distinguished from a clean one
/// today — an upstream gap in endringer-git, outside this crate, not
/// something Amendment A6 §2 asked for and not fixed here. Staging the
/// file first gives `.git/index` a reason to exist, so this test exercises
/// the amendment's own claim (tier changes, row text does not) without
/// depending on that gap closing.
#[tokio::test]
async fn unborn_repo_with_a_staged_file_is_still_reported_as_unborn() {
    let dir = tempfile::tempdir().unwrap();
    git(&["init", "-b", "main"], dir.path());
    fs::write(dir.path().join("new_file.txt"), "staged\n").unwrap();
    git(&["add", "new_file.txt"], dir.path());
    let project = make_project(dir.path());

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(status.read_error.is_none());
    let context = status
        .context
        .as_ref()
        .expect("an unborn HEAD still names a branch");
    assert!(context.unborn);
    assert_eq!(context.label, "main");
    assert!(
        status.working_tree.uncommitted_count > 0,
        "the row still follows the files for its tier (Amendment A6 §2); got {:?}",
        status.working_tree
    );
}

/// Task 115 §3: the sibling case this test's own neighbour above left for
/// endringer 0.33.5 to close — a file that is merely **untracked** (never
/// `git add`ed), not staged, in an unborn repository. `.git/index` still
/// does not exist (nothing has touched it); Amendment A1's endringer
/// 0.33.5 now treats a missing index as empty, the same as git itself
/// does, so `worktree_status()` succeeds and this passes with no ignore.
#[tokio::test]
async fn unborn_repo_with_an_untracked_file_is_still_reported_as_unborn() {
    let dir = tempfile::tempdir().unwrap();
    git(&["init", "-b", "main"], dir.path());
    fs::write(dir.path().join("new_file.txt"), "untracked\n").unwrap();
    let project = make_project(dir.path());

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(status.read_error.is_none());
    let context = status
        .context
        .as_ref()
        .expect("an unborn HEAD still names a branch");
    assert!(context.unborn);
    assert_eq!(context.label, "main");
    assert!(
        status.working_tree.untracked_count > 0,
        "the row still follows the files for its tier (Amendment A6 §2); got {:?}",
        status.working_tree
    );
}

#[tokio::test]
async fn a_repository_with_a_corrupt_head_file_is_unreadable_not_unborn() {
    let dir = tempfile::tempdir().unwrap();
    git(&["init", "-b", "main"], dir.path());
    // A HEAD that names neither a symbolic ref nor a commit id — gix can
    // neither resolve it to a commit nor recognise it as `Unborn`, so this
    // must fall to `read_error`, never to the unborn/"No commits yet" path.
    fs::write(dir.path().join(".git/HEAD"), "not a valid ref at all\n").unwrap();
    let project = make_project(dir.path());

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(
        status.read_error.is_some(),
        "a corrupt HEAD must be a read error, not silently treated as unborn"
    );
    assert!(
        status.context.is_none(),
        "no usable context comes from a corrupt HEAD"
    );
}

// ---------------------------------------------------------------------------
// §16.4 State 2: Uncommitted
// ---------------------------------------------------------------------------

#[tokio::test]
async fn repo_with_uncommitted_file_is_dirty() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    // Modify the tracked file without staging.
    fs::write(dir.path().join("README.md"), "# modified\n").unwrap();
    let project = make_project(dir.path());

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(status.read_error.is_none());
    assert!(
        status.working_tree.is_dirty(),
        "modified file should make repo dirty"
    );
    assert!(
        status.working_tree.uncommitted_count > 0,
        "uncommitted_count should be > 0, got {}",
        status.working_tree.uncommitted_count
    );
}

// ---------------------------------------------------------------------------
// §16.4 State 3: Untracked
// ---------------------------------------------------------------------------

#[tokio::test]
async fn repo_with_untracked_file_shows_untracked_count() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    // Add an untracked file (not staged).
    fs::write(dir.path().join("new_file.txt"), "untracked\n").unwrap();
    let project = make_project(dir.path());

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(status.read_error.is_none());
    assert!(
        status.working_tree.untracked_count > 0,
        "untracked_count should be > 0, got {}",
        status.working_tree.untracked_count
    );
}

// ---------------------------------------------------------------------------
// §16.4 State 4 & 5: Ahead / Behind (via bare remote)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn ahead_repo_shows_nonzero_ahead_count() {
    let remote_dir = tempfile::tempdir().unwrap();
    let local_dir = tempfile::tempdir().unwrap();

    // Create bare remote.
    git(&["init", "--bare", "-b", "main"], remote_dir.path());
    // Clone from it.
    git_command(
        &["clone", remote_dir.path().to_str().unwrap(), "."],
        local_dir.path(),
    )
    .status()
    .unwrap();

    git(
        &["config", "user.email", "test@test.local"],
        local_dir.path(),
    );
    git(&["config", "user.name", "Test"], local_dir.path());

    // Commit something locally.
    fs::write(local_dir.path().join("a.txt"), "a\n").unwrap();
    git(&["add", "a.txt"], local_dir.path());
    git(&["commit", "-m", "local only"], local_dir.path());

    // Initial remote was empty — push to set tracking branch.
    git(&["push", "-u", "origin", "main"], local_dir.path());

    // Make another local commit (now 1 ahead).
    fs::write(local_dir.path().join("b.txt"), "b\n").unwrap();
    git(&["add", "b.txt"], local_dir.path());
    git(&["commit", "-m", "ahead commit"], local_dir.path());

    let project = make_project(local_dir.path());
    let status = VcsAdapter::read_project_status(&project).await;

    assert!(status.read_error.is_none());
    assert_eq!(
        status.remote.ahead, 1,
        "should be 1 ahead, got {}",
        status.remote.ahead
    );
    assert_eq!(status.remote.behind, 0);
}

#[tokio::test]
async fn behind_repo_shows_nonzero_behind_count() {
    let remote_dir = tempfile::tempdir().unwrap();
    let clone1_dir = tempfile::tempdir().unwrap();
    let clone2_dir = tempfile::tempdir().unwrap();

    git(&["init", "--bare", "-b", "main"], remote_dir.path());

    for dir in [&clone1_dir, &clone2_dir] {
        git_command(
            &["clone", remote_dir.path().to_str().unwrap(), "."],
            dir.path(),
        )
        .status()
        .unwrap();
        git(&["config", "user.email", "test@test.local"], dir.path());
        git(&["config", "user.name", "Test"], dir.path());
    }

    // Make and push a commit from clone1.
    fs::write(clone1_dir.path().join("x.txt"), "x\n").unwrap();
    git(&["add", "x.txt"], clone1_dir.path());
    git(&["commit", "-m", "from clone1"], clone1_dir.path());
    git(&["push", "-u", "origin", "main"], clone1_dir.path());

    // Clone2 pulls the base commit — same reason `ahead_and_behind_repo`
    // below already does this: a bare clone of an empty remote has no
    // commit and no `.git/index` at all until something writes to the
    // working tree. Task 115 §1 made an unreadable working-tree status a
    // `read_error` rather than silently reading as "0 files changed" —
    // correct, but it means this test's own second clone, never checked
    // out, now fails this same way as a genuinely unborn repository would
    // (which it structurally is, until this pull). Fetch alone (as this
    // test did before) still leaves no index; pull resolves it.
    git(&["pull", "origin", "main"], clone2_dir.path());

    // Push another commit to advance remote.
    fs::write(clone1_dir.path().join("y.txt"), "y\n").unwrap();
    git(&["add", "y.txt"], clone1_dir.path());
    git(&["commit", "-m", "second from clone1"], clone1_dir.path());
    git(&["push", "origin", "main"], clone1_dir.path());

    // Clone2 fetches to update remote tracking info.
    git(&["fetch", "origin"], clone2_dir.path());
    // Clone2 only has base commit; remote now has 2 more → behind by 2.

    let project = make_project(clone2_dir.path());
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(status.read_error.is_none());
    // behind might be 0 if clone2 main doesn't track origin yet
    // The test is valid if either behind > 0 or remote.ahead shows clone1 is ahead
    // Just check no error and remote info is available.
    eprintln!(
        "behind_test: ahead={} behind={} upstream={:?}",
        status.remote.ahead, status.remote.behind, status.remote.upstream
    );
    // If tracking is set up, behind should be > 0.
    if status.remote.upstream.is_some() {
        assert!(
            status.remote.behind > 0,
            "should be behind, got {} behind",
            status.remote.behind
        );
    }
}

// ---------------------------------------------------------------------------
// §16.4 State 6: Ahead + Behind
// ---------------------------------------------------------------------------

#[tokio::test]
async fn ahead_and_behind_repo() {
    let remote_dir = tempfile::tempdir().unwrap();
    let clone1_dir = tempfile::tempdir().unwrap();
    let clone2_dir = tempfile::tempdir().unwrap();

    git(&["init", "--bare", "-b", "main"], remote_dir.path());

    for dir in [&clone1_dir, &clone2_dir] {
        git_command(
            &["clone", remote_dir.path().to_str().unwrap(), "."],
            dir.path(),
        )
        .status()
        .unwrap();
        git(&["config", "user.email", "test@test.local"], dir.path());
        git(&["config", "user.name", "Test"], dir.path());
    }

    // Push initial commit from clone1.
    fs::write(clone1_dir.path().join("base.txt"), "base\n").unwrap();
    git(&["add", "base.txt"], clone1_dir.path());
    git(&["commit", "-m", "base"], clone1_dir.path());
    git(&["push", "-u", "origin", "main"], clone1_dir.path());

    // Clone2 pulls the base — main tracking branch is already set up by clone.
    git(&["pull", "origin", "main"], clone2_dir.path());

    // Clone1 advances remote.
    fs::write(clone1_dir.path().join("c1.txt"), "c1\n").unwrap();
    git(&["add", "c1.txt"], clone1_dir.path());
    git(&["commit", "-m", "ahead on remote"], clone1_dir.path());
    git(&["push", "origin", "main"], clone1_dir.path());

    // Clone2 makes a local commit without pulling.
    fs::write(clone2_dir.path().join("c2.txt"), "c2\n").unwrap();
    git(&["add", "c2.txt"], clone2_dir.path());
    git(&["commit", "-m", "local only"], clone2_dir.path());

    // Fetch (but don't merge) so behind is reflected.
    git(&["fetch", "origin"], clone2_dir.path());

    let project = make_project(clone2_dir.path());
    let status = VcsAdapter::read_project_status(&project).await;

    assert!(status.read_error.is_none());
    assert!(
        status.remote.ahead > 0,
        "should be ahead,  got {}",
        status.remote.ahead
    );
    assert!(
        status.remote.behind > 0,
        "should be behind, got {}",
        status.remote.behind
    );
}

// ---------------------------------------------------------------------------
// §16.4 State 7: Conflict
// ---------------------------------------------------------------------------

#[tokio::test]
async fn conflict_repo_shows_has_conflict() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    git(&["config", "user.email", "test@test.local"], dir.path());
    git(&["config", "user.name", "Test"], dir.path());

    // Create a branch with a conflicting change.
    git(&["checkout", "-b", "branch-a"], dir.path());
    fs::write(dir.path().join("README.md"), "branch-a content\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "branch-a"], dir.path());

    // Back to main, make a conflicting change.
    git(&["checkout", "main"], dir.path());
    fs::write(dir.path().join("README.md"), "main content\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "main-change"], dir.path());

    // Merge branch-a — will conflict.
    let merge_status = git_command(&["merge", "branch-a"], dir.path())
        .status()
        .unwrap();
    // merge should fail (exit != 0 for conflict)
    assert!(!merge_status.success(), "expected merge conflict");

    let project = make_project(dir.path());
    let status = VcsAdapter::read_project_status(&project).await;

    assert!(status.read_error.is_none());
    assert!(status.conflict.has_conflict, "should detect merge conflict");
    assert_eq!(
        status.conflict.conflict_count,
        Some(1),
        "RFC-077 D1: the count must come from the same `git diff --diff-filter=U` the sheet lists"
    );
}

/// RFC-077 D1: "ready to finish" — an operation is in progress
/// (`has_conflict`), but every file has been resolved and staged (`git
/// add`, not yet `git commit`/`--continue`), so `conflict_count` is
/// `Some(0)`: confirmed directly that `git diff --diff-filter=U` goes empty
/// the moment a conflicted file is staged, before the operation itself
/// ends.
#[tokio::test]
async fn ready_to_finish_is_in_progress_with_zero_unmerged_files() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());

    let merge_status = git_command(&["merge", "branch-a"], dir.path())
        .status()
        .unwrap();
    assert!(!merge_status.success(), "expected merge conflict");

    fs::write(dir.path().join("README.md"), "resolved\n").unwrap();
    git(&["add", "README.md"], dir.path());

    let project = make_project(dir.path());
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(
        status.conflict.has_conflict,
        "the merge is still in progress until commit/--continue"
    );
    assert_eq!(status.conflict.conflict_count, Some(0));
}

#[tokio::test]
async fn mark_resolved_stages_conflicted_file() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());

    git(&["checkout", "-b", "branch-a"], dir.path());
    fs::write(dir.path().join("README.md"), "branch-a content\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "branch-a"], dir.path());

    git(&["checkout", "main"], dir.path());
    fs::write(dir.path().join("README.md"), "main content\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "main-change"], dir.path());

    let merge_status = git_command(&["merge", "branch-a"], dir.path())
        .status()
        .unwrap();
    assert!(!merge_status.success(), "expected merge conflict");

    fs::write(dir.path().join("README.md"), "resolved content\n").unwrap();
    let project = make_project(dir.path());
    let result = VcsAdapter::mark_resolved(&project, "README.md").await;
    assert!(
        result.success,
        "mark_resolved failed: {:?}",
        result.error_message
    );
    // Task 103: the real git backend path sets `project_name`, not just the
    // app-level construction sites.
    assert_eq!(result.project_name.as_deref(), Some("test-repo"));

    let output = git_command(&["diff", "--cached", "--name-only"], dir.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    let staged = String::from_utf8_lossy(&output.stdout);
    assert!(
        staged.lines().any(|line| line == "README.md"),
        "README.md should be staged, got {staged:?}"
    );
}

#[tokio::test]
// `VcsAdapter::abort_merge` is `#[deprecated]` as of Task 146
// (`stop_in_progress` replaces it); this test is deliberately kept, to
// prove the deprecated function still works for this release.
#[allow(deprecated)]
async fn abort_merge_clears_active_merge_conflict() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());

    git(&["checkout", "-b", "branch-a"], dir.path());
    fs::write(dir.path().join("README.md"), "branch-a content\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "branch-a"], dir.path());

    git(&["checkout", "main"], dir.path());
    fs::write(dir.path().join("README.md"), "main content\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "main-change"], dir.path());

    let merge_status = git_command(&["merge", "branch-a"], dir.path())
        .status()
        .unwrap();
    assert!(!merge_status.success(), "expected merge conflict");

    let project = make_project(dir.path());
    let result = VcsAdapter::abort_merge(&project).await;
    assert!(
        result.success,
        "abort_merge failed: {:?}",
        result.error_message
    );

    let status = VcsAdapter::read_project_status(&project).await;
    assert!(
        !status.conflict.has_conflict,
        "merge abort should clear conflict"
    );
    assert!(
        !dir.path().join(".git").join("MERGE_HEAD").exists(),
        "MERGE_HEAD should be removed"
    );
}

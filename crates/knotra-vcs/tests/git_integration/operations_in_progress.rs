use super::*;

// ---------------------------------------------------------------------------
// Task 146: `VcsAdapter::operations_in_progress` / `stop_in_progress` —
// every state `GitOperation` enumerates (RFC-026), detected from git's own
// markers and stopped with the matching `--abort`, never a guess.
// ---------------------------------------------------------------------------

fn status_short(dir: &Path) -> String {
    let out = git_command(&["status", "--short"], dir).output().unwrap();
    assert!(out.status.success(), "git status --short failed");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[tokio::test]
async fn merge_conflict_is_detected_as_exactly_that_and_stops_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());
    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    let merge_status = git_command(&["merge", "branch-a"], dir.path())
        .status()
        .unwrap();
    assert!(!merge_status.success(), "expected merge conflict");

    let project = make_project(dir.path());
    assert_eq!(
        VcsAdapter::operations_in_progress(&project).await,
        vec![GitOperation::Merge]
    );
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(status.conflict.has_conflict);

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert!(
        VcsAdapter::operations_in_progress(&project)
            .await
            .is_empty()
    );
    assert_eq!(head_sha(dir.path()), head_before, "HEAD must be restored");
    assert_eq!(
        status_short(dir.path()),
        status_before,
        "working tree must be restored"
    );
}

#[tokio::test]
async fn cherry_pick_conflict_is_detected_as_exactly_that_and_stops_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());
    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    let cp_status = git_command(&["cherry-pick", "branch-a"], dir.path())
        .status()
        .unwrap();
    assert!(!cp_status.success(), "expected cherry-pick conflict");

    let project = make_project(dir.path());
    assert_eq!(
        VcsAdapter::operations_in_progress(&project).await,
        vec![GitOperation::CherryPick]
    );
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(status.conflict.has_conflict);

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert!(
        VcsAdapter::operations_in_progress(&project)
            .await
            .is_empty()
    );
    assert_eq!(head_sha(dir.path()), head_before, "HEAD must be restored");
    assert_eq!(
        status_short(dir.path()),
        status_before,
        "working tree must be restored"
    );
}

#[tokio::test]
async fn revert_conflict_is_detected_as_exactly_that_and_stops_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path()); // commit 1: README.md = "# test\n"
    fs::write(dir.path().join("README.md"), "second content\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "second"], dir.path()); // commit 2
    fs::write(dir.path().join("README.md"), "third content\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "third"], dir.path()); // commit 3

    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    // Reverting commit 2 reapplies commit 1's content on top of what commit
    // 2 changed — but the working tree is now commit 3's content, not
    // commit 2's, so the inverse patch cannot apply cleanly.
    let revert_status = git_command(&["revert", "--no-edit", "HEAD~1"], dir.path())
        .status()
        .unwrap();
    assert!(!revert_status.success(), "expected revert conflict");

    let project = make_project(dir.path());
    assert_eq!(
        VcsAdapter::operations_in_progress(&project).await,
        vec![GitOperation::Revert]
    );
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(status.conflict.has_conflict);

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert!(
        VcsAdapter::operations_in_progress(&project)
            .await
            .is_empty()
    );
    assert_eq!(head_sha(dir.path()), head_before, "HEAD must be restored");
    assert_eq!(
        status_short(dir.path()),
        status_before,
        "working tree must be restored"
    );
}

#[tokio::test]
async fn rebase_conflict_is_detected_as_exactly_that_and_stops_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());
    git(&["checkout", "branch-a"], dir.path());
    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    // A plain `git rebase <upstream>` with no flags, git 2.56.1's default:
    // the merge-based backend, leaving `rebase-merge/` (confirmed directly
    // — see `rebase_conflict_under_the_apply_backend_is_also_detected_as_rebase`
    // below for the older apply-based backend's distinct directory, which
    // this test does not exercise).
    let rebase_status = git_command(&["rebase", "main"], dir.path())
        .status()
        .unwrap();
    assert!(!rebase_status.success(), "expected rebase conflict");
    assert!(
        dir.path().join(".git").join("rebase-merge").is_dir(),
        "this test exercises the merge-based rebase backend"
    );

    let project = make_project(dir.path());
    assert_eq!(
        VcsAdapter::operations_in_progress(&project).await,
        vec![GitOperation::Rebase]
    );
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(status.conflict.has_conflict);

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert!(
        VcsAdapter::operations_in_progress(&project)
            .await
            .is_empty()
    );
    assert_eq!(head_sha(dir.path()), head_before, "HEAD must be restored");
    assert_eq!(
        status_short(dir.path()),
        status_before,
        "working tree must be restored"
    );
}

/// `detect_operations` (`git.rs`) has a third branch besides `rebase-merge`
/// and `rebase-apply/applying`: `rebase-apply/` present but
/// `rebase-apply/applying` absent — the older, now non-default apply-based
/// rebase backend (`git rebase --apply`), confirmed directly to leave this
/// exact shape and nothing under `rebase-merge/`. Without this test that
/// branch is never exercised by anything in this suite.
#[tokio::test]
async fn rebase_conflict_under_the_apply_backend_is_also_detected_as_rebase() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());
    git(&["checkout", "branch-a"], dir.path());
    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    let rebase_status = git_command(&["rebase", "--apply", "main"], dir.path())
        .status()
        .unwrap();
    assert!(!rebase_status.success(), "expected rebase conflict");
    assert!(dir.path().join(".git").join("rebase-apply").is_dir());
    assert!(
        !dir.path()
            .join(".git")
            .join("rebase-apply")
            .join("applying")
            .exists(),
        "a plain rebase must not be confused with `am`"
    );

    let project = make_project(dir.path());
    assert_eq!(
        VcsAdapter::operations_in_progress(&project).await,
        vec![GitOperation::Rebase]
    );

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert!(
        VcsAdapter::operations_in_progress(&project)
            .await
            .is_empty()
    );
    assert_eq!(head_sha(dir.path()), head_before, "HEAD must be restored");
    assert_eq!(status_short(dir.path()), status_before);
}

#[tokio::test]
async fn am_conflict_is_detected_as_exactly_that_and_stops_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());

    let patch_dir = tempfile::tempdir().unwrap();
    let format_status = git_command(
        &[
            "format-patch",
            "-1",
            "branch-a",
            "-o",
            patch_dir.path().to_str().unwrap(),
        ],
        dir.path(),
    )
    .status()
    .unwrap();
    assert!(format_status.success(), "git format-patch failed");
    let patch_path = fs::read_dir(patch_dir.path())
        .unwrap()
        .next()
        .expect("one patch file")
        .unwrap()
        .path();

    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    let am_status = git_command(&["am", patch_path.to_str().unwrap()], dir.path())
        .status()
        .unwrap();
    assert!(!am_status.success(), "expected am conflict");
    assert!(
        dir.path()
            .join(".git")
            .join("rebase-apply")
            .join("applying")
            .exists(),
        "this test exercises `am`, not a plain apply-based rebase"
    );

    let project = make_project(dir.path());
    assert_eq!(
        VcsAdapter::operations_in_progress(&project).await,
        vec![GitOperation::Am]
    );
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(status.conflict.has_conflict);

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert!(
        VcsAdapter::operations_in_progress(&project)
            .await
            .is_empty()
    );
    assert_eq!(head_sha(dir.path()), head_before, "HEAD must be restored");
    assert_eq!(
        status_short(dir.path()),
        status_before,
        "working tree must be restored"
    );
}

/// Two commits on `topic`, each changing `README.md`, on top of one commit
/// on `main` that also changed it — so a `cherry-pick`/`revert` of the
/// whole range conflicts on its first step and leaves a second step queued
/// in `.git/sequencer/todo` (RFC-077 Amendment A1, Review 349 F1).
fn two_commit_topic_branch(dir: &Path) {
    init_repo(dir);
    git(&["checkout", "-b", "topic"], dir);
    fs::write(dir.join("README.md"), "topic one\n").unwrap();
    git(&["add", "README.md"], dir);
    git(&["commit", "-m", "topic one"], dir);
    fs::write(dir.join("README.md"), "topic two\n").unwrap();
    git(&["add", "README.md"], dir);
    git(&["commit", "-m", "topic two"], dir);
    git(&["checkout", "main"], dir);
    fs::write(dir.join("README.md"), "main change\n").unwrap();
    git(&["add", "README.md"], dir);
    git(&["commit", "-m", "main change"], dir);
}

/// RFC-077 Amendment A1: a two-commit cherry-pick conflicts on its first
/// step, exactly as a single-commit one does, but now `.git/sequencer/`
/// also exists. The marker file (`CHERRY_PICK_HEAD`) must still win: one
/// entry, `AtStep`, not two.
#[tokio::test]
async fn cherry_pick_at_its_first_step_is_at_step_even_with_a_sequencer_present() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_topic_branch(dir.path());
    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    let cp_status = git_command(&["cherry-pick", "main..topic"], dir.path())
        .status()
        .unwrap();
    assert!(
        !cp_status.success(),
        "expected a conflict on the first step"
    );
    assert!(
        dir.path().join(".git").join("sequencer").is_dir(),
        "a two-commit cherry-pick must leave a sequencer directory"
    );

    let project = make_project(dir.path());
    let ops = VcsAdapter::operations_in_progress_detailed(&project).await;
    assert_eq!(
        ops,
        vec![OperationInProgress::new(
            GitOperation::CherryPick,
            OperationStage::AtStep
        )],
        "the marker file must win over the sequencer fallback, got {ops:?}"
    );

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert_eq!(head_sha(dir.path()), head_before, "HEAD must be restored");
    assert_eq!(
        status_short(dir.path()),
        status_before,
        "working tree must be restored"
    );
}

/// RFC-077 Amendment A1 (Review 349 F1): a two-commit cherry-pick, resolved
/// and committed *directly* at its first conflict (not via `--continue` —
/// confirmed directly that a plain `git commit` there clears
/// `CHERRY_PICK_HEAD` but leaves `.git/sequencer/todo` untouched, and `git
/// status` still says "Cherry-pick currently in progress"). `stop_in_progress`
/// must refuse rather than run an abort that cannot undo the committed step.
#[tokio::test]
async fn cherry_pick_between_its_steps_is_detected_and_stop_refuses_it() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_topic_branch(dir.path());

    let cp_status = git_command(&["cherry-pick", "main..topic"], dir.path())
        .status()
        .unwrap();
    assert!(
        !cp_status.success(),
        "expected a conflict on the first step"
    );

    fs::write(dir.path().join("README.md"), "resolved\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "resolved topic one"], dir.path());
    assert!(
        !dir.path().join(".git").join("CHERRY_PICK_HEAD").exists(),
        "a plain commit clears the marker file"
    );
    assert!(
        dir.path()
            .join(".git")
            .join("sequencer")
            .join("todo")
            .exists(),
        "the sequencer's own todo list must still name the operation"
    );

    let head_after_commit = head_sha(dir.path());
    let status_after_commit = status_short(dir.path());
    let project = make_project(dir.path());

    let ops = VcsAdapter::operations_in_progress_detailed(&project).await;
    assert_eq!(
        ops,
        vec![OperationInProgress::new(
            GitOperation::CherryPick,
            OperationStage::BetweenSteps
        )]
    );
    // The plain, pre-existing function must also report it — `git status`
    // does ("Cherry-pick currently in progress").
    assert_eq!(
        VcsAdapter::operations_in_progress(&project).await,
        vec![GitOperation::CherryPick]
    );

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        !result.success,
        "between steps, Stop must refuse rather than guess"
    );
    let message = result.error_message.unwrap_or_default();
    assert!(
        message.contains("already committed"),
        "the reason must say a step is already committed, got {message:?}"
    );

    // Nothing changed: the committed step stays, and `stop_in_progress` ran
    // no command.
    assert_eq!(
        head_sha(dir.path()),
        head_after_commit,
        "HEAD must not move"
    );
    assert_eq!(status_short(dir.path()), status_after_commit);
    assert!(
        dir.path().join(".git").join("sequencer").is_dir(),
        "stop_in_progress must not have touched the sequencer state itself"
    );
}

/// The same two phases as the cherry-pick tests above, for `revert`: two
/// commits reverted together conflict on the first (reverting an older
/// commit's change against a tree that has since moved past it), queuing
/// the second in `.git/sequencer/todo`.
fn revert_conflicting_pair(dir: &Path) -> (String, String) {
    init_repo(dir); // v0: README.md = "# test\n"
    for v in ["v1", "v2", "v3", "v4"] {
        fs::write(dir.join("README.md"), format!("{v}\n")).unwrap();
        git(&["add", "README.md"], dir);
        git(&["commit", "-m", v], dir);
    }
    let v1 = head_n_sha(dir, 3);
    let v2 = head_n_sha(dir, 2);
    (v1, v2)
}

fn head_n_sha(dir: &Path, n: usize) -> String {
    let out = git_command(&["rev-parse", &format!("HEAD~{n}")], dir)
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// RFC-077 Amendment A1: a two-commit revert conflicts on its first step,
/// exactly as a single-commit one does, but now `.git/sequencer/` also
/// exists. The marker file (`REVERT_HEAD`) must still win.
#[tokio::test]
async fn revert_at_its_first_step_is_at_step_even_with_a_sequencer_present() {
    let dir = tempfile::tempdir().unwrap();
    let (v1, v2) = revert_conflicting_pair(dir.path());
    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    let revert_status = git_command(&["revert", "--no-edit", &v1, &v2], dir.path())
        .status()
        .unwrap();
    assert!(
        !revert_status.success(),
        "expected a conflict on the first step"
    );
    assert!(dir.path().join(".git").join("sequencer").is_dir());

    let project = make_project(dir.path());
    let ops = VcsAdapter::operations_in_progress_detailed(&project).await;
    assert_eq!(
        ops,
        vec![OperationInProgress::new(
            GitOperation::Revert,
            OperationStage::AtStep
        )],
        "the marker file must win over the sequencer fallback, got {ops:?}"
    );

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert_eq!(head_sha(dir.path()), head_before, "HEAD must be restored");
    assert_eq!(
        status_short(dir.path()),
        status_before,
        "working tree must be restored"
    );
}

/// RFC-077 Amendment A1 (Review 349 F1): a two-commit revert, resolved and
/// committed directly at its first conflict. `stop_in_progress` must
/// refuse rather than run an abort that cannot undo the committed step.
#[tokio::test]
async fn revert_between_its_steps_is_detected_and_stop_refuses_it() {
    let dir = tempfile::tempdir().unwrap();
    let (v1, v2) = revert_conflicting_pair(dir.path());

    let revert_status = git_command(&["revert", "--no-edit", &v1, &v2], dir.path())
        .status()
        .unwrap();
    assert!(
        !revert_status.success(),
        "expected a conflict on the first step"
    );

    fs::write(dir.path().join("README.md"), "resolved\n").unwrap();
    git(&["add", "README.md"], dir.path());
    git(&["commit", "-m", "resolved v1's revert"], dir.path());
    assert!(!dir.path().join(".git").join("REVERT_HEAD").exists());
    assert!(
        dir.path()
            .join(".git")
            .join("sequencer")
            .join("todo")
            .exists()
    );

    let head_after_commit = head_sha(dir.path());
    let status_after_commit = status_short(dir.path());
    let project = make_project(dir.path());

    let ops = VcsAdapter::operations_in_progress_detailed(&project).await;
    assert_eq!(
        ops,
        vec![OperationInProgress::new(
            GitOperation::Revert,
            OperationStage::BetweenSteps
        )]
    );
    assert_eq!(
        VcsAdapter::operations_in_progress(&project).await,
        vec![GitOperation::Revert]
    );

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(
        !result.success,
        "between steps, Stop must refuse rather than guess"
    );
    let message = result.error_message.unwrap_or_default();
    assert!(
        message.contains("already committed"),
        "the reason must say a step is already committed, got {message:?}"
    );

    assert_eq!(
        head_sha(dir.path()),
        head_after_commit,
        "HEAD must not move"
    );
    assert_eq!(status_short(dir.path()), status_after_commit);
    assert!(dir.path().join(".git").join("sequencer").is_dir());
}

/// git's own command set actively refuses this combination through
/// ordinary use — starting a `cherry-pick` while a rebase is paused on a
/// conflict fails outright: "error: Cherry-picking is not possible because
/// you have unmerged files" (confirmed directly). The combination is still
/// reachable in principle (manual intervention, a racing tool, a corrupted
/// state), and `stop_in_progress` must never guess which to abort if it is
/// ever reached — so this fixture constructs it by hand, writing a second
/// marker beside a real rebase conflict's own.
#[tokio::test]
async fn cherry_pick_stopped_inside_a_rebase_reports_both_and_refuses_to_guess() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());
    git(&["checkout", "branch-a"], dir.path());

    let rebase_status = git_command(&["rebase", "main"], dir.path())
        .status()
        .unwrap();
    assert!(!rebase_status.success(), "expected rebase conflict");

    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());
    fs::write(
        dir.path().join(".git").join("CHERRY_PICK_HEAD"),
        "0".repeat(40) + "\n",
    )
    .unwrap();

    let project = make_project(dir.path());
    let ops = VcsAdapter::operations_in_progress(&project).await;
    assert_eq!(ops.len(), 2, "both must be reported, got {ops:?}");
    assert!(ops.contains(&GitOperation::Rebase));
    assert!(ops.contains(&GitOperation::CherryPick));

    let result = VcsAdapter::stop_in_progress(&project).await;
    assert!(!result.success, "must refuse rather than guess");
    let message = result.error_message.unwrap_or_default();
    assert!(
        message.contains("rebase") && message.contains("cherry-pick"),
        "the reason must name both operations, got {message:?}"
    );

    // Nothing changed: neither marker was touched, and the failure did not
    // move HEAD or the working tree.
    assert!(dir.path().join(".git").join("rebase-merge").is_dir());
    assert!(dir.path().join(".git").join("CHERRY_PICK_HEAD").exists());
    assert_eq!(head_sha(dir.path()), head_before);
    assert_eq!(status_short(dir.path()), status_before);
}

#[tokio::test]
async fn nothing_in_progress_reports_none_and_stop_fails_with_its_reason() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());

    assert!(
        VcsAdapter::operations_in_progress(&project)
            .await
            .is_empty()
    );

    let head_before = head_sha(dir.path());
    let status_before = status_short(dir.path());

    let result = VcsAdapter::stop_in_progress(&project).await;

    assert!(!result.success, "nothing to stop must fail, not succeed");
    assert!(
        result.error_message.is_some(),
        "the failure must carry a reason"
    );
    assert_eq!(head_sha(dir.path()), head_before, "nothing must change");
    assert_eq!(status_short(dir.path()), status_before);
}

#[tokio::test]
async fn linked_worktree_rebase_conflict_is_detected_from_its_own_git_dir() {
    let dir = tempfile::tempdir().unwrap();
    two_commit_repo_with_a_conflicting_branch(dir.path());
    // `branch-a` must not be checked out anywhere before `worktree add`
    // below; `main` is checked out in the primary worktree already, so
    // adding a linked worktree on `branch-a` is the one that needs no
    // detached-HEAD workaround.

    let linked_parent = tempfile::tempdir().unwrap();
    let linked_dir = linked_parent.path().join("linked");
    git(
        &["worktree", "add", linked_dir.to_str().unwrap(), "branch-a"],
        dir.path(),
    );

    let rebase_status = git_command(&["rebase", "main"], &linked_dir)
        .status()
        .unwrap();
    assert!(
        !rebase_status.success(),
        "expected rebase conflict in the linked worktree"
    );

    let linked_project = make_project(&linked_dir);
    assert_eq!(
        VcsAdapter::operations_in_progress(&linked_project).await,
        vec![GitOperation::Rebase]
    );

    // The *primary* worktree's own `.git` must show nothing — proving
    // detection really read the linked worktree's own git-dir
    // (`.git/worktrees/linked/`), not the common `.git` the two share.
    assert!(!dir.path().join(".git").join("rebase-merge").exists());
    let primary_project = make_project(dir.path());
    assert!(
        VcsAdapter::operations_in_progress(&primary_project)
            .await
            .is_empty()
    );

    let result = VcsAdapter::stop_in_progress(&linked_project).await;
    assert!(
        result.success,
        "stop_in_progress failed: {:?}",
        result.error_message
    );
    assert!(
        VcsAdapter::operations_in_progress(&linked_project)
            .await
            .is_empty()
    );
}

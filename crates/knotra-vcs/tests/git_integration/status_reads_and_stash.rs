use super::*;

// ---------------------------------------------------------------------------
// Task 115 §1: a failed status read is never "nothing changed"
// ---------------------------------------------------------------------------

#[tokio::test]
async fn an_unreadable_working_tree_becomes_a_read_error_not_a_clean_status() {
    let dir = tempfile::tempdir().unwrap();
    init_repo_with_corrupt_index(dir.path());
    let project = make_project(dir.path());

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(
        status.read_error.is_some(),
        "a project whose working tree can't be read must never be reported as readable"
    );
    assert!(
        !status.working_tree.is_dirty(),
        "an unreadable working tree reports zero, not a guessed positive count"
    );
    assert_eq!(status.working_tree.untracked_count, 0);
    // The branch itself still resolved fine (HEAD was never touched) —
    // only the *working-tree* read failed, confirming this isn't the
    // unborn-HEAD path reusing the same error by coincidence.
    assert!(
        status.context.is_some(),
        "HEAD itself resolved fine; only worktree_status() failed"
    );
}

#[tokio::test]
async fn smart_pull_refuses_to_merge_when_dirty_state_cannot_be_read() {
    // A real upstream, so `git fetch --prune` itself succeeds regardless
    // of this fix — the dirty-state read failure (a corrupt `.git/index`,
    // after the fact; see `init_repo_with_corrupt_index`) must be the
    // only thing that stops the merge, not a fetch that was always going
    // to fail in this fixture for an unrelated reason (no remote at all).
    let remote_dir = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    git(&["init", "--bare", "-b", "main"], remote_dir.path());
    git_command(
        &["clone", remote_dir.path().to_str().unwrap(), "."],
        dir.path(),
    )
    .status()
    .unwrap();
    git(&["config", "user.email", "test@test.local"], dir.path());
    git(&["config", "user.name", "Test"], dir.path());
    fs::write(dir.path().join("a.txt"), "a\n").unwrap();
    git(&["add", "a.txt"], dir.path());
    git(&["commit", "-m", "initial"], dir.path());
    git(&["push", "-u", "origin", "main"], dir.path());
    fs::write(dir.path().join(".git/index"), b"garbage bytes not an index")
        .expect("overwrite .git/index with garbage");
    let project = make_project(dir.path());

    let (result, _hint) = VcsAdapter::smart_pull(&project, false).await;

    assert!(
        !result.success,
        "smart_pull must not proceed when it cannot tell whether the tree is dirty"
    );
    assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    assert!(
        result
            .error_message
            .as_deref()
            .unwrap_or_default()
            .contains("could not read working tree"),
        "got: {:?}",
        result.error_message
    );
}

#[tokio::test]
async fn switch_context_refuses_when_the_working_tree_cannot_be_read() {
    let dir = tempfile::tempdir().unwrap();
    init_repo_with_corrupt_index(dir.path());
    git(&["branch", "featurex"], dir.path());
    let project = make_project(dir.path());
    let target = ContextTarget::GitLocalBranch {
        name: "featurex".to_owned(),
    };

    let (result, _hint) = VcsAdapter::switch_context(&project, &target).await;

    assert!(
        !result.success,
        "switch_context must not proceed when it cannot tell whether the tree is dirty"
    );
    assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    assert!(
        result
            .error_message
            .as_deref()
            .unwrap_or_default()
            .contains("could not read working tree"),
        "got: {:?}",
        result.error_message
    );

    // Confirm it really did not switch — the operation stopped before
    // ever running `git switch`.
    let output = git_command(&["symbolic-ref", "--short", "HEAD"], dir.path())
        .output()
        .unwrap();
    let branch = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    assert_eq!(
        branch, "main",
        "must still be on main — nothing was switched"
    );
}

#[tokio::test]
async fn jj_unreadable_working_tree_becomes_a_read_error_not_a_clean_status() {
    // A colocated jj layout (`.jj/` + `.git/` at the same root) built by
    // hand, without the `jj` binary — `endringer-jj`'s own `JjBackend`
    // reads the colocated git store directly via gix (confirmed reading
    // its source during RFC-073 Amendment A6), so this exercises the real
    // `jj.rs::read_status` path on a machine where `jj` itself is not
    // installed, the same way Amendment A6's own source-level finding did.
    let dir = tempfile::tempdir().unwrap();
    init_repo_with_corrupt_index(dir.path());
    fs::create_dir(dir.path().join(".jj")).expect("create .jj");
    let project = make_project(dir.path());
    assert_eq!(
        VcsAdapter::list_contexts(&project).await.vcs_kind,
        VcsKind::Jujutsu,
        "a colocated .jj/.git layout must route through the jj backend"
    );

    let status = VcsAdapter::read_project_status(&project).await;

    assert!(
        status.read_error.is_some(),
        "a jj project whose working tree can't be read must never be reported as readable"
    );
    assert!(!status.working_tree.is_dirty());
    assert_eq!(status.working_tree.untracked_count, 0);
    assert!(
        status.context.is_some(),
        "HEAD itself resolved fine; only worktree_status() failed"
    );
}

// ---------------------------------------------------------------------------
// RFC-081 D1 detection / D9 S1 — safe stash handling in `smart_pull`.
// ---------------------------------------------------------------------------

/// A bare remote plus a clone with an upstream set, so `fetch` +
/// `merge --ff-only @{u}` have something real to do. Returns the clone's
/// directory and the bare remote's directory.
fn clone_with_upstream() -> (tempfile::TempDir, tempfile::TempDir) {
    let remote_dir = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    git(&["init", "--bare", "-b", "main"], remote_dir.path());
    git_command(
        &["clone", remote_dir.path().to_str().unwrap(), "."],
        dir.path(),
    )
    .status()
    .unwrap();
    git(&["config", "user.email", "test@test.local"], dir.path());
    git(&["config", "user.name", "Test"], dir.path());
    git(&["config", "core.autocrlf", "false"], dir.path());
    fs::write(dir.path().join("shared.txt"), "base\n").unwrap();
    git(&["add", "shared.txt"], dir.path());
    git(&["commit", "-m", "initial"], dir.path());
    git(&["push", "-u", "origin", "main"], dir.path());
    (dir, remote_dir)
}

fn stash_list(dir: &Path) -> Vec<String> {
    let out = git_command(&["stash", "list", "--format=%H"], dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git stash list failed");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| l.trim().to_owned())
        .collect()
}

/// RFC-081 D9 S1: a stopped restore — the latest changed the same place
/// the user's stashed work also changed, so `stash pop` ends in conflict.
/// Probed directly with Git 2.56.1 before writing this test: `merge`
/// succeeds, `stash pop` exits 1 with `UU shared.txt`, and `stash list`
/// still shows one entry. This proves D1's detection fix end to end: the
/// stash entry is never dropped, and the real `read_conflict_cli`/
/// `ConflictStatus` this RFC changes reports `has_conflict: true` even
/// though no Git operation (`MERGE_HEAD` etc.) is in progress — only a
/// `git stash pop` was, and it already finished (unsuccessfully).
#[tokio::test]
async fn a_stopped_restore_keeps_the_stash_and_is_detected_as_needing_a_choice() {
    let (dir, remote_dir) = clone_with_upstream();

    // A second clone plays "someone else pushed a change to the same
    // place" — pushed to the shared bare remote before this project's own
    // Get latest runs.
    let other_dir = tempfile::tempdir().unwrap();
    git_command(
        &["clone", remote_dir.path().to_str().unwrap(), "."],
        other_dir.path(),
    )
    .status()
    .unwrap();
    git(
        &["config", "user.email", "test@test.local"],
        other_dir.path(),
    );
    git(&["config", "user.name", "Test"], other_dir.path());
    fs::write(other_dir.path().join("shared.txt"), "remote change\n").unwrap();
    git(&["add", "shared.txt"], other_dir.path());
    git(&["commit", "-m", "remote change"], other_dir.path());
    git(&["push", "origin", "main"], other_dir.path());

    // Back in the project under test: an uncommitted change to the same
    // line, never committed — this is what `stash_dirty` must save.
    fs::write(dir.path().join("shared.txt"), "local change\n").unwrap();

    let project = make_project(dir.path());
    let (result, hint) = VcsAdapter::smart_pull(&project, true).await;

    let hint = hint.as_ref().unwrap_or_else(|| {
        panic!("a stopped restore must carry a recovery hint, got none; result: {result:?}")
    });
    assert_eq!(
        hint.situation_kind,
        Some(RecoverySituation::WorkNotRestored)
    );
    // RFC-081 handoff Amendment A1 §1: a `stash pop` here would apply the
    // work a second time — this step suggests no command at all.
    assert!(
        hint.suggested_commands.is_empty(),
        "work_not_restored must suggest no command, got: {:?}",
        hint.suggested_commands
    );

    // The stash entry must still exist — knotra never drops it when the
    // restore stops.
    let after = stash_list(dir.path());
    assert_eq!(
        after.len(),
        1,
        "the stash entry must be kept when the restore stops, got: {after:?}"
    );

    // Git's own conflict markers are in the file, as the plan promised to
    // avoid silently losing ("UU" — unmerged, both modified).
    let out = git_command(&["diff", "--diff-filter=U", "--name-only"], dir.path())
        .output()
        .unwrap();
    let unmerged = String::from_utf8_lossy(&out.stdout);
    assert!(
        unmerged.lines().any(|l| l == "shared.txt"),
        "shared.txt must be left unmerged, got: {unmerged:?}"
    );

    // RFC-081 D1 detection rule: with no Git operation in progress at all
    // (no `MERGE_HEAD`, no rebase — only a finished, failed `stash pop`),
    // the project must still read as needing a choice.
    assert!(
        VcsAdapter::operations_in_progress(&project)
            .await
            .is_empty(),
        "a stopped `stash pop` leaves no Git operation in progress"
    );
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(
        status.conflict.has_conflict,
        "a project with an unmerged file must read as needing a choice even with no \
         operation in progress (RFC-081 D1), got: {:?}",
        status.conflict
    );
    assert_eq!(status.conflict.conflict_count, Some(1));
    assert!(!status.conflict.detection_unavailable);

    // Mark the file resolved and confirm the project leaves "needs a
    // choice" — the same existing Resolve mechanics RFC-077 already
    // proved, now reachable through a cause RFC-077 itself could not
    // reach (no operation marker).
    fs::write(dir.path().join("shared.txt"), "resolved\n").unwrap();
    let mark = VcsAdapter::mark_resolved(&project, "shared.txt").await;
    assert!(
        mark.success,
        "mark_resolved failed: {:?}",
        mark.error_message
    );
    let after_resolve = VcsAdapter::read_project_status(&project).await;
    assert_eq!(
        after_resolve.conflict.conflict_count,
        Some(0),
        "after Mark done on the only unmerged file, the count must be exactly zero"
    );
}

/// RFC-081 D9 S1: Git's own `git stash push` prints "No local changes to
/// save" and exits 0 when there is nothing it considers worth stashing —
/// reachable even though `is_dirty()` (gix) reports the project dirty,
/// because a submodule whose own working tree holds an untracked file
/// makes the superproject "dirty" by gix's content-level comparison
/// (confirmed directly: `git status --porcelain` on such a project prints
/// `M <submodule>`, yet `git stash push` still finds nothing to save,
/// since the submodule's recorded commit itself never moved and plain
/// `git stash push` does not recurse into a submodule's own working
/// tree). This is the handoff's "a case knotra does reach" — not the
/// untracked-file case `is_dirty()` already excludes, and not a timing
/// race, but a real, deterministic place the two checks disagree. Before
/// this fix, that mismatch would have popped whichever entry was already
/// on top — here, an older stash entry the *user* made by hand, applying
/// it and removing it from the list even though knotra had no part in it.
#[tokio::test]
async fn no_new_stash_entry_stops_before_the_merge_and_leaves_an_older_entry_untouched() {
    let sub_remote = tempfile::tempdir().unwrap();
    git(&["init", "-b", "main"], sub_remote.path());
    git(
        &["config", "user.email", "test@test.local"],
        sub_remote.path(),
    );
    git(&["config", "user.name", "Test"], sub_remote.path());
    fs::write(sub_remote.path().join("f.txt"), "hi\n").unwrap();
    git(&["add", "f.txt"], sub_remote.path());
    git(&["commit", "-m", "initial"], sub_remote.path());

    let (dir, _remote_dir) = clone_with_upstream();
    let add_submodule = git_command(
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            sub_remote.path().to_str().unwrap(),
            "sub",
        ],
        dir.path(),
    )
    .status()
    .unwrap();
    assert!(add_submodule.success(), "git submodule add failed");
    git(&["commit", "-m", "add submodule"], dir.path());

    // The user's own, older stash entry — made entirely outside this run.
    // It must still be there, unmoved, afterward.
    fs::write(dir.path().join("shared.txt"), "user's own unrelated edit\n").unwrap();
    let user_stash = git_command(&["stash", "push", "-m", "users-own-entry"], dir.path())
        .status()
        .unwrap();
    assert!(user_stash.success(), "the user's own stash push failed");
    let user_entry_id = stash_list(dir.path());
    assert_eq!(user_entry_id.len(), 1, "expected the user's own entry only");

    // Untracked content *inside* the submodule's own working tree — gix's
    // `is_dirty()` reads this as a modified gitlink; plain `git stash
    // push` at the superproject level does not.
    fs::write(dir.path().join("sub/untracked-inside.txt"), "x\n").unwrap();
    let status_before = git_command(&["status", "--porcelain"], dir.path())
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&status_before.stdout).contains(" M sub"),
        "expected the submodule gitlink to show modified, got: {:?}",
        String::from_utf8_lossy(&status_before.stdout)
    );

    let head_before = head_sha(dir.path());
    let project = make_project(dir.path());
    let (result, hint) = VcsAdapter::smart_pull(&project, true).await;

    assert!(
        !result.success,
        "get latest must stop, not merge, when stash push saves nothing"
    );
    assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    assert!(hint.is_some(), "a stopped get latest must carry a step");

    // The merge must never have run — HEAD is unchanged (fetch alone only
    // moves the remote-tracking ref, never local HEAD).
    let head_after = head_sha(dir.path());
    assert_eq!(
        head_after, head_before,
        "fetch may update the tracking ref, but merge must not have run"
    );

    // The user's own, unrelated stash entry must be exactly as it was —
    // same single entry, same commit id — never touched by this run.
    let after = stash_list(dir.path());
    assert_eq!(
        after, user_entry_id,
        "knotra must never touch a stash entry it did not just create"
    );
}

/// RFC-081 D2 S4: both sides have new commits — `merge --ff-only`
/// refuses, there is no stash involved at all (the working tree is
/// clean), and the failure is classified as `history_split` by the
/// read-only check that runs after the refusal.
#[tokio::test]
async fn both_sides_diverged_is_detected_as_history_split() {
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

    fs::write(clone1_dir.path().join("base.txt"), "base\n").unwrap();
    git(&["add", "base.txt"], clone1_dir.path());
    git(&["commit", "-m", "base"], clone1_dir.path());
    git(&["push", "-u", "origin", "main"], clone1_dir.path());

    git(&["pull", "origin", "main"], clone2_dir.path());

    // clone1 advances the remote.
    fs::write(clone1_dir.path().join("c1.txt"), "c1\n").unwrap();
    git(&["add", "c1.txt"], clone1_dir.path());
    git(&["commit", "-m", "ahead on remote"], clone1_dir.path());
    git(&["push", "origin", "main"], clone1_dir.path());

    // clone2 commits locally without pulling first — a clean working
    // tree (the commit is made, not left uncommitted), so this is never
    // a stash case at all.
    fs::write(clone2_dir.path().join("c2.txt"), "c2\n").unwrap();
    git(&["add", "c2.txt"], clone2_dir.path());
    git(&["commit", "-m", "local only"], clone2_dir.path());

    let head_before = head_sha(clone2_dir.path());
    let project = make_project(clone2_dir.path());
    let (result, hint) = VcsAdapter::smart_pull(&project, false).await;

    assert!(
        !result.success,
        "merge --ff-only must refuse when both sides have new commits"
    );
    assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    let hint = hint.expect("a refused merge must carry a step");
    assert_eq!(hint.situation_kind, Some(RecoverySituation::HistorySplit));

    // Never merges, never rewrites — local HEAD is exactly the commit
    // clone2 made, untouched by the refused `merge --ff-only`.
    let head_after = head_sha(clone2_dir.path());
    assert_eq!(head_after, head_before);
}

// ---------------------------------------------------------------------------
// RFC-081 Amendment A2 §2 (Review 385 F1): four failure paths Get latest
// safely and Change work area can genuinely reach that build no
// `RecoveryHint` of their own at this layer — proof each is real, at the
// `VcsAdapter` level, before `knotra-app`'s own fallback
// (`shared::apply_recovery_result_rule`) gives the Failed result it
// returns a step. These tests assert the gap's own raw shape
// (`!success`, `hint.is_none()`); `knotra-app`'s own render-level tests
// (`view/overlays/smart_pull.rs`, `view/overlays/context_switch.rs`)
// assert a step is shown under the row once that exact shape passes
// through the fallback.
// ---------------------------------------------------------------------------

/// Reuses `init_repo_with_corrupt_index` (garbage bytes over `.git/index`)
/// — the same technique, and the same reason it reads as "unreadable" to
/// both `git` itself and `endringer_git::GitBackend`, that
/// `an_unreadable_working_tree_becomes_a_read_error_not_a_clean_status`
/// already proves for `read_project_status`. Not `chmod` (`#[cfg(unix)]`),
/// since this corruption is already proven, cross-platform, and exercises
/// `GitBackend::is_dirty()`'s own read failure, the one `smart_pull`
/// actually calls.
#[tokio::test]
async fn smart_pull_reports_failed_with_no_hint_when_the_working_tree_cannot_be_read() {
    let dir = tempfile::tempdir().unwrap();
    init_repo_with_corrupt_index(dir.path());
    let project = make_project(dir.path());

    let (result, hint) = VcsAdapter::smart_pull(&project, true).await;

    assert!(
        !result.success,
        "an unreadable working tree must never be treated as clean"
    );
    assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    assert!(
        hint.is_none(),
        "this is exactly the gap Amendment A2 §2's fallback exists for — \
         `smart_pull` itself builds no RecoveryHint here, got: {hint:?}"
    );
}

/// The same fixture, against `switch_context` — Review 385 F1's "Change
/// work area" half of the same two shapes.
#[tokio::test]
async fn switch_context_reports_failed_with_no_hint_when_the_working_tree_cannot_be_read() {
    let dir = tempfile::tempdir().unwrap();
    init_repo_with_corrupt_index(dir.path());
    let project = make_project(dir.path());
    let target = ContextTarget::GitLocalBranch {
        name: "main".to_owned(),
    };

    let (result, hint) = VcsAdapter::switch_context(&project, &target).await;

    assert!(!result.success);
    assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    assert!(
        hint.is_none(),
        "switch_context's own unreadable-working-tree path builds no \
         RecoveryHint either, got: {hint:?}"
    );
}

/// `git stash push` itself failing: `.git/objects` made read-only
/// (`#[cfg(unix)]`, `chmod 555`) stops Git from writing the new blob/tree/
/// commit objects a stash entry needs, so the CLI `stash push` itself
/// exits non-zero ("insufficient permission for adding an object to
/// repository database") — distinct from the "no local changes to save"
/// case this suite already covers elsewhere, which exits 0, and from an
/// unreadable working tree (gix's own `is_dirty()` only reads, and reads
/// `.git/objects` fine here; only the CLI's own write is blocked).
#[tokio::test]
#[cfg(unix)]
async fn smart_pull_reports_failed_with_no_hint_when_stash_push_itself_fails() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    // A *tracked* file's own modification, not a new untracked file —
    // plain `git stash push` (no `-u`) never looks at untracked files at
    // all, so an untracked-only change would make it find nothing to
    // stash and exit 0 before ever trying to write an object, missing
    // the write-permission failure this test exists to reach.
    fs::write(dir.path().join("README.md"), "# test, modified\n").unwrap();
    let objects_dir = dir.path().join(".git/objects");
    fs::set_permissions(&objects_dir, fs::Permissions::from_mode(0o555)).unwrap();
    let project = make_project(dir.path());

    let (result, hint) = VcsAdapter::smart_pull(&project, true).await;

    // Restore write permission before the `TempDir` tries to clean itself
    // up on drop — a still-read-only `.git/objects` would otherwise leak
    // the directory on teardown.
    fs::set_permissions(&objects_dir, fs::Permissions::from_mode(0o755)).unwrap();

    assert!(
        !result.success,
        "git stash push must fail while .git/objects cannot be written to, got: {result:?}"
    );
    assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    assert!(
        hint.is_none(),
        "a failed `git stash push` itself (Decision::SaveFailed) carries \
         no hint from smart_pull — Amendment A2 §2's own fallback is what \
         gives it one, got: {hint:?}"
    );
}

/// The project's folder removed after planning: `smart_pull` is handed a
/// `Project` whose path was valid when the plan was built, but the
/// directory is gone by the time this runs — the same "state moved under
/// us" shape a real concurrent delete/unmount would produce.
#[tokio::test]
async fn smart_pull_reports_failed_with_no_hint_when_the_project_s_folder_is_removed_after_planning()
 {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());
    let removed_path = dir.path().to_path_buf();
    drop(dir); // removes the temp directory and everything under it

    let project = Project::new(&project.name, removed_path.to_str().unwrap());
    let (result, hint) = VcsAdapter::smart_pull(&project, true).await;

    assert!(
        !result.success,
        "a vanished project folder must never read as clean"
    );
    assert_eq!(result.outcome, ProjectOperationOutcome::Failed);
    assert!(
        hint.is_none(),
        "the vanished-folder read failure carries no hint from smart_pull \
         either, got: {hint:?}"
    );
}

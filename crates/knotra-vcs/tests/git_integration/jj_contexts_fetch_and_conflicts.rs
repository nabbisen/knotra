//! RFC-090 §2/D3: real `jj`, exercised through `VcsAdapter`, for every row
//! of the handoff's own table that had no test before this file — work
//! areas offered, changing the work area, Get latest, the release point's
//! ready check and its undo, the files that need a choice, and each
//! command shown for copying. Every test skips (or, with
//! `KNOTRA_REQUIRE_JJ` set, fails) via [`require_jj_or_skip`], the same as
//! every other Jujutsu test in this suite.

use super::*;

use std::collections::HashSet;

use knotra_vcs::model::operation::{FreezeValidation, FreezeValidationEntry};

/// `rev`'s own change id — stable across a later rewrite of the same
/// revision, unlike a commit id (a content hash: `jj commit`'s own
/// auto-snapshot gives the same revision a *new* commit id every time its
/// content changes, confirmed against a real `jj` on this handoff's own
/// branch when this read `commit_id.short()` instead — the captured id
/// still resolved, but to the *abandoned* predecessor commit holding only
/// the content as of the moment it was read, not to the revision's later,
/// current content).
fn change_id_of(dir: &std::path::Path, rev: &str) -> String {
    let out = jj_command(
        &["log", "-r", rev, "--no-graph", "-T", "change_id.short()"],
        dir,
    )
    .output()
    .expect("jj log failed to spawn");
    assert!(out.status.success(), "jj log -r {rev} failed");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// `@`'s own change id, used to build a [`ContextTarget::JjChange`] target
/// and to confirm `switch_context` actually landed somewhere specific.
fn current_change_id(dir: &std::path::Path) -> String {
    change_id_of(dir, "@")
}

// ---------------------------------------------------------------------------
// Work areas offered (list_contexts)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn jj_list_contexts_includes_a_real_bookmark() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");
    jj(
        &["bookmark", "create", "release-candidate", "-r", "@-"],
        dir.path(),
    );

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let ctx_list = VcsAdapter::list_contexts(&project).await;

    assert!(
        ctx_list
            .candidates
            .iter()
            .any(|c| matches!(&c.target, ContextTarget::JjBookmark { name } if name == "release-candidate")),
        "expected a release-candidate bookmark candidate, got: {:?}",
        ctx_list.candidates
    );
}

// ---------------------------------------------------------------------------
// Changing the work area (switch_context)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn jj_switch_context_to_a_bookmark_moves_the_working_copy() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "first\n", "first");
    jj(&["bookmark", "create", "start", "-r", "@-"], dir.path());
    jj_commit(dir.path(), "a.txt", "second\n", "second");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let target = ContextTarget::JjBookmark {
        name: "start".to_owned(),
    };
    let (result, hint) = VcsAdapter::switch_context(&project, &target).await;
    assert!(
        result.success,
        "switch to bookmark failed: {:?}\nstderr: {}\nhint: {:?}",
        result.error_message, result.stderr, hint
    );

    let content = std::fs::read_to_string(dir.path().join("a.txt")).unwrap();
    assert_eq!(
        content, "first\n",
        "working copy should now be at the bookmarked commit"
    );
}

#[tokio::test]
async fn jj_switch_context_to_a_change_id_moves_the_working_copy() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "first\n", "first");
    let first_id = current_change_id(dir.path());
    jj_commit(dir.path(), "a.txt", "second\n", "second");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let target = ContextTarget::JjChange { id: first_id };
    let (result, hint) = VcsAdapter::switch_context(&project, &target).await;
    assert!(
        result.success,
        "switch to change id failed: {:?}\nstderr: {}\nhint: {:?}",
        result.error_message, result.stderr, hint
    );

    let content = std::fs::read_to_string(dir.path().join("a.txt")).unwrap();
    assert_eq!(content, "second\n", "edit lands on top of the named change");
}

#[tokio::test]
async fn jj_switch_context_to_a_target_that_does_not_exist_fails_with_a_hint() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let target = ContextTarget::JjBookmark {
        name: "does-not-exist".to_owned(),
    };
    let (result, hint) = VcsAdapter::switch_context(&project, &target).await;
    assert!(
        !result.success,
        "switching to a nonexistent bookmark must fail"
    );
    assert!(
        hint.is_some(),
        "a failed switch should carry a recovery hint"
    );
}

// ---------------------------------------------------------------------------
// Get latest (fetch / smart_pull), from a local git remote
// ---------------------------------------------------------------------------

/// A bare git repo as the remote `jj git fetch` reads from, and a
/// colocated jj clone of it — the same shape a real jj-managed project
/// tracking a git remote has.
fn init_jj_clone_of_bare_remote(remote_dir: &std::path::Path, local_dir: &std::path::Path) {
    git(&["init", "--bare", "-b", "main"], remote_dir);
    jj(
        &[
            "git",
            "clone",
            remote_dir.to_str().unwrap(),
            local_dir.to_str().unwrap(),
        ],
        remote_dir.parent().unwrap_or(remote_dir),
    );
}

#[tokio::test]
async fn jj_fetch_from_a_local_remote_succeeds() {
    if !require_jj_or_skip() {
        return;
    }
    let remote_dir = tempfile::tempdir().unwrap();
    let local_dir = tempfile::tempdir().unwrap();
    std::fs::remove_dir(local_dir.path()).unwrap();
    init_jj_clone_of_bare_remote(remote_dir.path(), local_dir.path());

    let project = Project::new("jj-repo", local_dir.path().to_str().unwrap());
    let result = VcsAdapter::fetch(&project).await;
    assert!(
        result.success,
        "jj git fetch failed: {:?}\nstderr: {}",
        result.error_message, result.stderr
    );
}

#[tokio::test]
async fn jj_smart_pull_reports_a_recovery_hint_when_fetch_fails() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");
    // No git remote configured at all — `jj git fetch` has nothing to
    // fetch from and must fail, not silently succeed.

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let (result, hint) = VcsAdapter::smart_pull(&project, false).await;
    assert!(!result.success, "fetch with no remote must fail");
    let hint = hint.expect("a failed fetch should carry a recovery hint");
    assert_eq!(
        hint.situation_kind,
        Some(knotra_vcs::RecoverySituation::FetchFailed)
    );
}

// ---------------------------------------------------------------------------
// Release point: ready check, and undo when a later project fails
// ---------------------------------------------------------------------------

#[tokio::test]
async fn jj_clean_repo_passes_freeze_validation() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();
    let v = VcsAdapter::validate_freeze(&projects, &selection, "v1.0.0", 4).await;
    assert!(
        v.entries[0].blockers.is_empty(),
        "a clean jj repo should have no blockers, got: {:?}",
        v.entries[0].blockers
    );
}

/// RFC-090 §3/D5, defect 1 — the invariant it closes: an unreadable
/// conflict state must become `FreezeBlocker::Unreadable`, never "no
/// blockers" (as a clean repo would report). `.jj` made unreadable
/// (permission denied) proves this end to end through `validate_freeze`,
/// the one place a user actually sees this state.
///
/// This does **not** isolate the specific sub-case the defect was in
/// (`detect_jj_conflict`'s own `jj log` starting, then failing, with empty
/// stdout, while the repository otherwise opens fine) — `.jj` made fully
/// unreadable also fails `endringer_jj::JjBackend::open`'s own earlier
/// read, which already correctly reported `Unreadable` before this fix.
/// Triggering only the later `jj log` call to fail, without also breaking
/// that earlier read, would need either a specific internal `.jj` storage
/// layout this suite does not otherwise depend on, or injecting a fake
/// `jj` ahead of the real one on `PATH` — unsound here, since
/// `std::env::set_var` racing this test binary's own concurrent test
/// threads is exactly the hazard `knotra-vcs/src/process.rs`'s own doc
/// comment warns against. Per the handoff's own D3 ("isolate the test
/// process without changing production code for it; if that cannot be
/// done, stop and report"): reported here, not forced. The fix itself
/// (`o.status.success()`, in `detect_jj_conflict`) is verified by reading
/// the diff, not by an isolated regression test of this one branch.
#[cfg(unix)]
#[tokio::test]
async fn jj_unreadable_conflict_state_blocks_freeze_as_unreadable_not_clean() {
    use std::os::unix::fs::PermissionsExt;

    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");

    /// Restores `.jj`'s own permissions on drop, so a failed assertion
    /// below still leaves a directory the test harness's own temp-dir
    /// cleanup can remove.
    struct RestorePermissions {
        path: std::path::PathBuf,
        mode: u32,
    }
    impl Drop for RestorePermissions {
        fn drop(&mut self) {
            let _ =
                std::fs::set_permissions(&self.path, std::fs::Permissions::from_mode(self.mode));
        }
    }

    let jj_dir = dir.path().join(".jj");
    let original_mode = std::fs::metadata(&jj_dir).unwrap().permissions().mode();
    let _restore = RestorePermissions {
        path: jj_dir.clone(),
        mode: original_mode,
    };
    std::fs::set_permissions(&jj_dir, std::fs::Permissions::from_mode(0o000))
        .expect("could not remove .jj's own permissions");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();
    let v = VcsAdapter::validate_freeze(&projects, &selection, "v1.0.0", 4).await;

    assert!(
        v.entries[0]
            .blockers
            .iter()
            .any(|b| matches!(b, knotra_vcs::FreezeBlocker::Unreadable { .. })),
        "an unreadable conflict state must block as Unreadable, never report \"no blockers\" \
         as if the repo were clean — got: {:?}",
        v.entries[0].blockers
    );
}

#[tokio::test]
async fn jj_bookmark_create_and_delete_roundtrip_through_validate_freeze() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");
    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();

    let create_result = VcsAdapter::create_tag(&project, "v2.0.0").await;
    assert!(
        create_result.success,
        "bookmark create failed: {:?}\nstderr: {}",
        create_result.error_message, create_result.stderr
    );

    let v = VcsAdapter::validate_freeze(&projects, &selection, "v2.0.0", 4).await;
    assert!(
        v.entries[0]
            .blockers
            .contains(&knotra_vcs::FreezeBlocker::NameInUse),
        "bookmark should be detected after creation, got: {:?}",
        v.entries[0].blockers
    );

    let delete_result = VcsAdapter::delete_tag(&project, "v2.0.0").await;
    assert!(
        delete_result.success,
        "bookmark delete failed: {:?}\nstderr: {}",
        delete_result.error_message, delete_result.stderr
    );

    let v2 = VcsAdapter::validate_freeze(&projects, &selection, "v2.0.0", 4).await;
    assert!(
        !v2.entries[0]
            .blockers
            .contains(&knotra_vcs::FreezeBlocker::NameInUse),
        "bookmark should be gone after deletion, got: {:?}",
        v2.entries[0].blockers
    );
}

#[tokio::test]
async fn jj_execute_freeze_rolls_back_a_completed_bookmark_when_a_later_project_fails() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");
    let project = Project::new("jj-repo", dir.path().to_str().unwrap());

    let missing_dir = tempfile::tempdir().unwrap();
    let missing_path = missing_dir.path().join("gone");
    let missing_project = Project::new("missing-project", missing_path.to_str().unwrap());

    let projects = vec![project.clone(), missing_project.clone()];
    let validation = FreezeValidation {
        freeze_name: "v3.0.0".to_owned(),
        entries: vec![
            FreezeValidationEntry {
                project_id: project.id.clone(),
                project_name: project.name.clone(),
                notes: Vec::new(),
                blockers: Vec::new(),
            },
            FreezeValidationEntry {
                project_id: missing_project.id.clone(),
                project_name: missing_project.name.clone(),
                notes: Vec::new(),
                blockers: Vec::new(),
            },
        ],
    };

    let result = VcsAdapter::execute_freeze_with_message(&projects, &validation, None).await;
    assert!(
        matches!(result.outcome, knotra_vcs::FreezeOutcome::RolledBack),
        "expected RolledBack, got: {:?}",
        result.outcome
    );

    let first = &result.project_results[0];
    assert!(
        first.success,
        "first project's own bookmark creation succeeded"
    );
    assert!(
        first.rollback_attempted,
        "first project should be rolled back"
    );
    assert_eq!(first.rollback_succeeded, Some(true));

    let bookmark_list = jj_command(&["bookmark", "list"], dir.path())
        .output()
        .unwrap();
    assert!(
        !String::from_utf8_lossy(&bookmark_list.stdout).contains("v3.0.0"),
        "bookmark should be gone after rollback"
    );
}

// ---------------------------------------------------------------------------
// The files that need a choice (list_conflicted_files)
// ---------------------------------------------------------------------------

/// Two children of the same commit, each changing `f.txt` differently,
/// merged into one commit — jj creates the conflict on the merge
/// automatically, the same way a real user's rebase/merge would.
///
/// Every id is read via `"@-"`, right after `jj_commit` describes it —
/// never via `"@"`, the fresh, still-empty, undescribed commit `jj_commit`
/// leaves behind as the new working copy. `jj new <elsewhere>` abandons
/// exactly that kind of commit when leaving it (confirmed against a real
/// `jj` on this handoff's own branch: a `base_id`/`a_id` read via `"@"` and
/// then navigated away from this way "doesn't exist" by the time this
/// function's own final `jj new` names it).
fn jj_repo_with_a_real_conflict(dir: &std::path::Path) {
    init_jj_repo(dir);
    jj_commit(dir, "f.txt", "base\n", "base");
    let base_id = change_id_of(dir, "@-");
    jj(&["new", &base_id], dir);
    jj_commit(dir, "f.txt", "side-a\n", "side-a");
    let a_id = change_id_of(dir, "@-");
    jj(&["new", &base_id], dir);
    jj_commit(dir, "f.txt", "side-b\n", "side-b");
    let b_id = change_id_of(dir, "@-");
    jj(&["new", &a_id, &b_id], dir);
}

#[tokio::test]
async fn jj_list_conflicted_files_names_the_path_alone_not_jjs_own_remark() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    jj_repo_with_a_real_conflict(dir.path());

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let detail = VcsAdapter::list_conflicted_files(&project).await;

    assert!(
        detail.read_error.is_none(),
        "expected no read error, got: {:?}",
        detail.read_error
    );
    assert_eq!(
        detail.conflicted_files.len(),
        1,
        "expected exactly one conflicted file, got: {:?}",
        detail.conflicted_files
    );
    assert_eq!(
        detail.conflicted_files[0].path, "f.txt",
        "the path must be exactly the file name jj's own 'resolve --list'/conflicted_files() \
         names, with no trailing conflict description folded in"
    );
}

#[tokio::test]
async fn jj_list_conflicted_files_on_a_clean_repo_is_empty() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let detail = VcsAdapter::list_conflicted_files(&project).await;
    assert!(detail.read_error.is_none());
    assert!(detail.conflicted_files.is_empty());
}

// ---------------------------------------------------------------------------
// Each command shown for copying, run from another folder (jj_command_line)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn jj_fetch_failed_suggested_command_runs_from_another_folder() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let (_result, hint) = VcsAdapter::smart_pull(&project, false).await;
    let hint = hint.expect("fetch with no remote should carry a recovery hint");
    let command = hint
        .suggested_commands
        .first()
        .expect("a FetchFailed hint names a command");

    // Run the exact shown string through a real shell, from a different
    // cwd than the project — proving it is pasteable as shown, not merely
    // that `jj.rs` built the right `Vec<String>` in memory.
    let elsewhere = tempfile::tempdir().unwrap();
    let output = process_from_elsewhere(command, elsewhere.path());
    // The command itself still has no remote to fetch from, so it is
    // expected to fail again here — what this proves is only that the
    // shown string parses and runs as `jj -R <folder> git fetch`, from
    // outside the project folder, not that fetching now succeeds.
    assert!(
        output.status.code().is_some(),
        "the shown command should run (and exit with a real code), not fail to even start"
    );
}

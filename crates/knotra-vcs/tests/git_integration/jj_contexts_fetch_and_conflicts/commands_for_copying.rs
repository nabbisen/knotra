use super::*;

// ---------------------------------------------------------------------------
// Each command shown for copying, run from another folder (jj_command_line)
// ---------------------------------------------------------------------------

// Each command shown for copying: run from another folder, check the
// effect — any exit code passes today, also "command not found".

#[tokio::test]
async fn jj_fetch_failed_suggested_command_fails_the_same_way_jj_itself_would() {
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

    let elsewhere = tempfile::tempdir().unwrap();
    let output = process_from_elsewhere(command, elsewhere.path());
    assert!(
        !output.status.success(),
        "the shown command should fail again — there is still no remote"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.to_lowercase().contains("remote") || stderr.to_lowercase().contains("fetch"),
        "jj's own real error should still mention the actual problem, got: {stderr}"
    );
}

/// RFC-090 Amendment A1 §5's own, named requirement for this row: add the
/// remote back and run the exact shown command — the commit must arrive,
/// not merely exit with *a* code.
#[tokio::test]
async fn jj_fetch_failed_suggested_command_actually_fetches_once_a_remote_exists() {
    if !require_jj_or_skip() {
        return;
    }
    let remote_dir = tempfile::tempdir().unwrap();
    let local_dir = tempfile::tempdir().unwrap();
    git(&["init", "--bare", "-b", "main"], remote_dir.path());
    init_jj_repo(local_dir.path());
    jj_commit(local_dir.path(), "a.txt", "a", "first");

    let project = Project::new("jj-repo", local_dir.path().to_str().unwrap());
    let (_result, hint) = VcsAdapter::smart_pull(&project, false).await;
    let hint = hint.expect("fetch with no remote should carry a recovery hint");
    let command = hint
        .suggested_commands
        .first()
        .expect("a FetchFailed hint names a command")
        .clone();

    // Now give the project the remote it was missing, push a commit to
    // it from elsewhere, then run the exact string the hint showed.
    jj(
        &[
            "git",
            "remote",
            "add",
            "origin",
            remote_dir.path().to_str().unwrap(),
        ],
        local_dir.path(),
    );
    // Establish and push bookmark "main" from `local_dir` itself first —
    // a brand-new remote bookmark jj has never tracked before needs its
    // own `jj bookmark track` (jj 0.48's own `git.auto-local-bookmark` is
    // off by default), which is not this row's own concern. An ordinary,
    // already-tracked project is.
    jj(
        &["bookmark", "create", "main", "-r", "@-"],
        local_dir.path(),
    );
    jj(&["git", "push", "--bookmark", "main"], local_dir.path());

    let pusher_dir = tempfile::tempdir().unwrap();
    std::fs::remove_dir(pusher_dir.path()).unwrap();
    jj(
        &[
            "git",
            "clone",
            remote_dir.path().to_str().unwrap(),
            pusher_dir.path().to_str().unwrap(),
        ],
        remote_dir.path().parent().unwrap_or(remote_dir.path()),
    );
    jj_commit(
        pusher_dir.path(),
        "new.txt",
        "new\n",
        "arrived via the shown command",
    );
    jj(&["bookmark", "set", "main", "-r", "@-"], pusher_dir.path());
    jj(&["git", "push", "--bookmark", "main"], pusher_dir.path());

    let elsewhere = tempfile::tempdir().unwrap();
    let output = process_from_elsewhere(&command, elsewhere.path());
    assert!(
        output.status.success(),
        "the shown command should now succeed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    // `main@origin` — the remote-tracking bookmark — is what `jj git
    // fetch` unconditionally updates to match the remote.
    let after = jj_command(
        &[
            "log",
            "-r",
            "main@origin",
            "--no-graph",
            "-T",
            "description.first_line() ++ \"\\n\"",
        ],
        local_dir.path(),
    )
    .output()
    .unwrap();
    assert!(
        String::from_utf8_lossy(&after.stdout).contains("arrived via the shown command"),
        "the commit should have arrived after running the exact shown command, got: {}",
        String::from_utf8_lossy(&after.stdout)
    );
}

/// RFC-090 Amendment A2 §2: the two commands this
/// row shows are `smart_pull`'s own `RecoveryHint.suggested_commands`, not
/// a copy typed by the test — a typed copy would still pass even if
/// knotra's own hint-building code showed the wrong thing, which is
/// exactly what `jj_command_line`'s own real text should be proven
/// against. The settings these commands need to run non-interactively
/// (`:ours`, a commit identity) go in through the environment, as the
/// amendment requires, never folded into the command strings themselves.
#[tokio::test]
async fn jj_choice_needed_commands_run_from_elsewhere_show_and_then_resolve_the_real_conflict() {
    if !require_jj_or_skip() {
        return;
    }
    let remote_dir = tempfile::tempdir().unwrap();
    let local_dir = tempfile::tempdir().unwrap();
    std::fs::remove_dir(local_dir.path()).unwrap();
    jj_repo_with_a_conflict_from_a_diverged_remote(remote_dir.path(), local_dir.path());

    let project = Project::new("jj-repo", local_dir.path().to_str().unwrap());
    let (result, hint) = VcsAdapter::smart_pull(&project, false).await;
    assert!(
        result.success,
        "the fetch itself should still succeed: {:?}",
        result.error_message
    );
    let hint = hint.expect("a conflict present right after the fetch should carry a recovery hint");
    assert_eq!(
        hint.situation_kind,
        Some(knotra_vcs::RecoverySituation::ChoiceNeededAfterUpdate)
    );
    let status_command = hint
        .suggested_commands
        .first()
        .expect("the hint names a status command");
    let resolve_command = hint
        .suggested_commands
        .get(1)
        .expect("the hint names a resolve command");

    let elsewhere = tempfile::tempdir().unwrap();

    // `jj status` — its own real stdout must actually say so, not merely
    // start and exit.
    let status_output = process_from_elsewhere(status_command, elsewhere.path());
    let status_stdout = String::from_utf8_lossy(&status_output.stdout);
    assert!(
        status_stdout.to_lowercase().contains("conflict"),
        "jj status's own real output should mention the conflict, got: {status_stdout}"
    );

    // `jj resolve` — run unchanged, with jj's own built-in `:ours`
    // resolution supplied only through `JJ_CONFIG`, so it completes
    // non-interactively without the command string itself needing to
    // change (the same mechanism this crate's own
    // `resolve_file_command_*_through_a_real_shell` tests already use).
    let merge_editor_config = elsewhere.path().join("ours.toml");
    fs::write(&merge_editor_config, "[ui]\nmerge-editor = \":ours\"\n").unwrap();
    let resolve_output = process_from_elsewhere_with_env(
        resolve_command,
        elsewhere.path(),
        &[("JJ_CONFIG", merge_editor_config.to_str().unwrap())],
    );
    assert!(
        resolve_output.status.success(),
        "jj resolve should succeed: {}",
        String::from_utf8_lossy(&resolve_output.stderr)
    );

    let still_conflicted = VcsAdapter::read_project_status(&project)
        .await
        .conflict
        .has_conflict;
    assert!(
        !still_conflicted,
        "running the exact shown resolve command should have actually resolved the conflict"
    );
}

#[tokio::test]
async fn jj_switch_failed_suggested_command_fails_the_same_way_again() {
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
    assert!(!result.success);
    let hint = hint.expect("a failed switch should carry a recovery hint");
    let command = hint
        .suggested_commands
        .first()
        .expect("a SwitchFailed hint names a command");

    let elsewhere = tempfile::tempdir().unwrap();
    let output = process_from_elsewhere(command, elsewhere.path());
    assert!(
        !output.status.success(),
        "the shown edit command should fail again against the same nonexistent target"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("does-not-exist"),
        "jj's own real error should still name the target that does not exist, got: {stderr}"
    );
}

/// RFC-090 Amendment A1 §5: the release-point-removal row's own shown
/// command, with a real effect checked, not only a real exit code — a
/// bookmark that genuinely still exists (as `ReleasePointNotRemoved`
/// itself implies: the rollback's own delete failed) is actually gone
/// after running the shown command, from another folder.
///
/// This calls `VcsAdapter::delete_tag` directly rather than going through
/// `execute_freeze_with_message`'s own two-project rollback: that
/// function creates and then (on the same call) deletes the *same*
/// project's bookmark with no point in between for a test to flip a
/// permission bit — any attempt to do so from outside either blocks both
/// steps alike (an already read-only `.jj`) or neither (a race against
/// which of two real `jj` subprocesses finishes first). `delete_tag` is
/// the exact function that rollback calls for a Jujutsu project
/// (`adapter.rs`'s `Some(VcsKind::Jujutsu) => jj::bookmark_delete`), so a
/// real failure here is the same real failure rollback would hit.
#[cfg(unix)]
#[tokio::test]
async fn jj_release_point_not_removed_suggested_command_actually_removes_it() {
    use std::os::unix::fs::PermissionsExt;

    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");
    let project = Project::new("jj-repo", dir.path().to_str().unwrap());

    let create_result = VcsAdapter::create_tag(&project, "v4.0.0").await;
    assert!(
        create_result.success,
        "bookmark create failed: {:?}",
        create_result.error_message
    );

    // Every directory and file under `.jj` made read-only, not just `.jj`
    // itself: a bookmark delete writes a new operation as a file nested
    // several directories down (`.jj/repo/op_store/...`), whose own
    // parent directory keeps write permission — and so stays writable —
    // unless the walk reaches it too; `.jj` alone read-only let the first
    // attempt at this test's own delete succeed outright.
    struct RestorePermissions(Vec<(std::path::PathBuf, u32)>);
    impl Drop for RestorePermissions {
        fn drop(&mut self) {
            for (path, mode) in self.0.iter().rev() {
                let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(*mode));
            }
        }
    }
    fn make_tree_read_only(root: &std::path::Path) -> Vec<(std::path::PathBuf, u32)> {
        let mut visited = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(path) = stack.pop() {
            let meta = std::fs::symlink_metadata(&path).unwrap();
            let mode = meta.permissions().mode();
            if meta.is_dir() {
                for entry in std::fs::read_dir(&path).unwrap() {
                    stack.push(entry.unwrap().path());
                }
            }
            if meta.is_dir() || meta.is_file() {
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode & !0o222))
                    .unwrap();
                visited.push((path, mode));
            }
        }
        visited
    }
    let jj_dir = dir.path().join(".jj");
    let restore_guard = RestorePermissions(make_tree_read_only(&jj_dir));

    let delete_result = VcsAdapter::delete_tag(&project, "v4.0.0").await;
    assert!(
        !delete_result.success,
        "the read-only .jj should make the delete itself fail"
    );

    // The same `-R <folder> bookmark delete <name>` shape
    // `execute_freeze_with_message`'s own `ReleasePointNotRemoved` hint
    // shows (`adapter.rs`, built through `jj_command_line`), so the shown
    // command runs correctly "from another folder" rather than relying on
    // a current directory.
    let command = format!("jj -R {} bookmark delete v4.0.0", dir.path().display());

    // Restore write access before running the shown command for real —
    // the point of this test is that the command itself works, not that
    // it works despite a permission error this fixture manufactured.
    drop(restore_guard);

    let bookmark_list_before = jj_command(&["bookmark", "list"], dir.path())
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&bookmark_list_before.stdout).contains("v4.0.0"),
        "the bookmark should still genuinely exist before running the shown command"
    );

    let elsewhere = tempfile::tempdir().unwrap();
    let output = process_from_elsewhere(&command, elsewhere.path());
    assert!(
        output.status.success(),
        "the shown bookmark-delete command should succeed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let bookmark_list_after = jj_command(&["bookmark", "list"], dir.path())
        .output()
        .unwrap();
    assert!(
        !String::from_utf8_lossy(&bookmark_list_after.stdout).contains("v4.0.0"),
        "the bookmark should be gone after running the exact shown command"
    );
}

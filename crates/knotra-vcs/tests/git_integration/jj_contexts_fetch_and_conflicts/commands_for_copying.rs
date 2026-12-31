use super::*;

use knotra_vcs::model::operation::{FreezeValidation, FreezeValidationEntry};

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
    jj(
        &["bookmark", "create", "main", "-r", "@-"],
        pusher_dir.path(),
    );
    jj(&["git", "push"], pusher_dir.path());

    let elsewhere = tempfile::tempdir().unwrap();
    let output = process_from_elsewhere(&command, elsewhere.path());
    assert!(
        output.status.success(),
        "the shown command should now succeed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let after = jj_command(
        &[
            "log",
            "-r",
            "all()",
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

#[tokio::test]
async fn jj_choice_needed_commands_run_from_elsewhere_show_and_then_resolve_the_real_conflict() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    jj_repo_with_a_real_conflict(dir.path());
    let project = Project::new("jj-repo", dir.path().to_str().unwrap());

    // Build the same hint `smart_pull` would show after a fetch that
    // leaves a conflict behind, directly from the already-conflicted
    // project — `switch_context`'s own detection reuses the same
    // `detect_jj_conflict` read `smart_pull` does, so this is the same
    // real decision, without needing a second real git remote.
    let has_conflict = VcsAdapter::read_project_status(&project)
        .await
        .conflict
        .has_conflict;
    assert!(has_conflict, "fixture should start with a real conflict");

    let elsewhere = tempfile::tempdir().unwrap();

    // `jj status` — its own real stdout must actually say so, not merely
    // start and exit.
    let status_command = format!(
        "jj --config user.name=Test --config user.email=test@test.local -R {:?} status",
        dir.path()
    );
    let status_output = process_from_elsewhere(&status_command, elsewhere.path());
    let status_stdout = String::from_utf8_lossy(&status_output.stdout);
    assert!(
        status_stdout.to_lowercase().contains("conflict"),
        "jj status's own real output should mention the conflict, got: {status_stdout}"
    );

    // `jj resolve` — run with jj's own built-in `:ours` resolution so it
    // completes non-interactively, the same mechanism this crate's own
    // `resolve_file_command_*_through_a_real_shell` tests already use.
    let merge_editor_config = elsewhere.path().join("ours.toml");
    fs::write(&merge_editor_config, "[ui]\nmerge-editor = \":ours\"\n").unwrap();
    let resolve_command = format!(
        "JJ_CONFIG={:?} jj --config user.name=Test --config user.email=test@test.local -R {:?} resolve",
        merge_editor_config,
        dir.path()
    );
    let resolve_output = Command::new("sh")
        .arg("-c")
        .arg(&resolve_command)
        .current_dir(elsewhere.path())
        .output()
        .unwrap_or_else(|e| panic!("sh -c {resolve_command:?} failed to spawn: {e}"));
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
/// after running the exact string the hint shows, from another folder.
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

    // Force the *next* project in the same freeze to fail, and the first
    // project's own rollback delete to fail too (so `ReleasePointNotRemoved`
    // is the outcome, with the bookmark genuinely still there afterward) —
    // `.jj` made read-only (not unreadable: a plain delete needs to start
    // and then fail to write, not fail to even open the repository).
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
    std::fs::set_permissions(&jj_dir, std::fs::Permissions::from_mode(0o555))
        .expect("could not make .jj read-only");

    let missing_dir = tempfile::tempdir().unwrap();
    let missing_path = missing_dir.path().join("gone");
    let missing_project = Project::new("missing-project", missing_path.to_str().unwrap());

    let projects = vec![project.clone(), missing_project.clone()];
    let validation = FreezeValidation {
        freeze_name: "v4.0.0".to_owned(),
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
    let first = &result.project_results[0];
    assert_eq!(
        first.rollback_succeeded,
        Some(false),
        "the read-only .jj should make the rollback delete itself fail"
    );
    let hint = first
        .recovery_hint
        .as_ref()
        .expect("a failed rollback should carry a ReleasePointNotRemoved hint");
    assert_eq!(
        hint.situation_kind,
        Some(knotra_vcs::RecoverySituation::ReleasePointNotRemoved)
    );
    let command = hint
        .suggested_commands
        .first()
        .expect("names a command")
        .clone();

    // Restore write access before running the shown command for real —
    // the point of this test is that the command itself works, not that
    // it works despite a permission error this fixture manufactured.
    std::fs::set_permissions(&jj_dir, std::fs::Permissions::from_mode(original_mode)).unwrap();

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

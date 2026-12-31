use super::*;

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

// Get latest: the remote has a commit the clone does not have; after
// fetch, and after smart_pull, jj finds it.

#[tokio::test]
async fn jj_fetch_makes_a_new_remote_commit_visible_to_jj_itself() {
    if !require_jj_or_skip() {
        return;
    }
    let remote_dir = tempfile::tempdir().unwrap();
    let local_dir = tempfile::tempdir().unwrap();
    std::fs::remove_dir(local_dir.path()).unwrap();
    init_jj_clone_of_bare_remote(remote_dir.path(), local_dir.path());

    // `local_dir` itself establishes and pushes bookmark "main" first — a
    // brand-new remote bookmark jj has never tracked before needs its own
    // `jj bookmark track` (jj 0.48's own `git.auto-local-bookmark` is off
    // by default), which is not this row's own concern. An ordinary,
    // already-tracked project is.
    jj_commit(local_dir.path(), "a.txt", "a\n", "first");
    jj(
        &["bookmark", "create", "main", "-r", "@-"],
        local_dir.path(),
    );
    jj(&["git", "push", "--bookmark", "main"], local_dir.path());

    // A second, independent clone of the same remote pushes a new commit
    // after `local_dir` was cloned — the new commit must not already be
    // visible to `local_dir`'s own jj until it fetches.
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
    jj_commit(pusher_dir.path(), "new.txt", "new\n", "new commit");
    jj(&["bookmark", "set", "main", "-r", "@-"], pusher_dir.path());
    jj(&["git", "push", "--bookmark", "main"], pusher_dir.path());

    let new_commit_message = "new commit";
    let before = jj_command(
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
        !String::from_utf8_lossy(&before.stdout).contains(new_commit_message),
        "the new commit should not be visible before fetching"
    );

    let project = Project::new("jj-repo", local_dir.path().to_str().unwrap());
    let result = VcsAdapter::fetch(&project).await;
    assert!(
        result.success,
        "jj git fetch failed: {:?}",
        result.error_message
    );

    // `main@origin` — the remote-tracking bookmark — is what `jj git
    // fetch` unconditionally updates to match the remote; whether the
    // *local* "main" also fast-forwards is the separate tracking
    // question `jj_fetch_makes_a_new_remote_commit_visible_to_jj_itself`'s
    // own comment already covers, and is not what this row is about.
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
        String::from_utf8_lossy(&after.stdout).contains(new_commit_message),
        "jj itself should see the new remote commit after fetch, got: {}",
        String::from_utf8_lossy(&after.stdout)
    );
}

#[tokio::test]
async fn jj_smart_pull_makes_a_new_remote_commit_visible_to_jj_itself() {
    if !require_jj_or_skip() {
        return;
    }
    let remote_dir = tempfile::tempdir().unwrap();
    let local_dir = tempfile::tempdir().unwrap();
    std::fs::remove_dir(local_dir.path()).unwrap();
    init_jj_clone_of_bare_remote(remote_dir.path(), local_dir.path());

    // See `jj_fetch_makes_a_new_remote_commit_visible_to_jj_itself`: an
    // already-tracked bookmark, not a first-ever one, is this row's own
    // concern.
    jj_commit(local_dir.path(), "a.txt", "a\n", "first");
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
    jj_commit(pusher_dir.path(), "new.txt", "new\n", "via smart pull");
    jj(&["bookmark", "set", "main", "-r", "@-"], pusher_dir.path());
    jj(&["git", "push", "--bookmark", "main"], pusher_dir.path());

    let project = Project::new("jj-repo", local_dir.path().to_str().unwrap());
    let (result, hint) = VcsAdapter::smart_pull(&project, false).await;
    assert!(
        result.success,
        "smart_pull failed: {:?}",
        result.error_message
    );
    assert!(
        hint.is_none(),
        "no conflict after this fetch, so no recovery hint expected"
    );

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
        String::from_utf8_lossy(&after.stdout).contains("via smart pull"),
        "jj itself should see the new remote commit after smart_pull, got: {}",
        String::from_utf8_lossy(&after.stdout)
    );
}

/// RFC-090 Amendment A1 §5: `smart_pull`'s own "conflict after fetching"
/// recovery hint needs a repository that already has a real conflict
/// *before* the pull runs — a plain `jj git fetch` never creates a
/// conflict by itself; only resolving the fetched remote's `@-` against
/// the clone's own divergent local content does, exactly as a real rebase
/// after pulling would.
#[tokio::test]
async fn jj_smart_pull_reports_a_recovery_hint_for_a_conflict_already_present_after_fetch() {
    if !require_jj_or_skip() {
        return;
    }
    let remote_dir = tempfile::tempdir().unwrap();
    let local_dir = tempfile::tempdir().unwrap();
    std::fs::remove_dir(local_dir.path()).unwrap();
    init_jj_clone_of_bare_remote(remote_dir.path(), local_dir.path());
    jj_commit(local_dir.path(), "f.txt", "local\n", "local change");
    jj(
        &["bookmark", "create", "main", "-r", "@-"],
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
    jj_commit(pusher_dir.path(), "f.txt", "remote\n", "remote change");
    jj(
        &["bookmark", "create", "main", "-r", "@-"],
        pusher_dir.path(),
    );
    jj(&["git", "push", "--bookmark", "main"], pusher_dir.path());

    // Fetch alone never rewrites the local working copy, so it never
    // conflicts by itself — rebase the local bookmark onto the newly
    // fetched remote one, the same way a real "get latest" affecting a
    // diverged branch does, to actually produce the conflict `smart_pull`
    // must then detect.
    jj(&["git", "fetch"], local_dir.path());
    jj(
        &["rebase", "-b", "main", "-d", "main@origin"],
        local_dir.path(),
    );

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
}

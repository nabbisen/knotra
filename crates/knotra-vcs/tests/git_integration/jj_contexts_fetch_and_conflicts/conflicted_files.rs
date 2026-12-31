use super::*;

// ---------------------------------------------------------------------------
// The files that need a choice (list_conflicted_files)
// ---------------------------------------------------------------------------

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

/// RFC-089 Amendment A3 D13/D10: for Jujutsu, saving the file is the
/// whole act -- no command, no `jj resolve`, nothing else run in
/// between. `list_conflicted_files` itself is the only jj invocation
/// after the edit, standing in for Resolve simply being reopened; jj's
/// own working-copy auto-snapshot (triggered by that read, not by any
/// command this test runs on purpose) is what picks the saved file up.
#[tokio::test]
async fn jj_saving_the_file_resolves_it_with_no_command_run() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    jj_repo_with_a_real_conflict(dir.path());

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let before = VcsAdapter::list_conflicted_files(&project).await;
    assert!(before.read_error.is_none());
    assert_eq!(
        before.conflicted_files.len(),
        1,
        "expected the fixture's own conflict before any edit, got: {:?}",
        before.conflicted_files
    );

    fs::write(dir.path().join("f.txt"), "resolved\n").unwrap();

    let after = VcsAdapter::list_conflicted_files(&project).await;
    assert!(
        after.read_error.is_none(),
        "expected no read error after saving, got: {:?}",
        after.read_error
    );
    assert!(
        after.conflicted_files.is_empty(),
        "saving the file alone must resolve it, got: {:?}",
        after.conflicted_files
    );
}

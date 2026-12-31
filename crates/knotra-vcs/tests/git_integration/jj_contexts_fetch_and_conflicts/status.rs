use super::*;

// ---------------------------------------------------------------------------
// RFC-090 Amendment A1 §5: Status
// ---------------------------------------------------------------------------

// Status: read_project_status of a clean project, one with a changed file,
// and one with a conflict.

#[tokio::test]
async fn jj_status_of_a_clean_project_reports_no_conflict_or_changes() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let status = VcsAdapter::read_project_status(&project).await;

    assert!(
        status.read_error.is_none(),
        "unexpected error: {:?}",
        status.read_error
    );
    assert_eq!(status.identity.vcs_kind, VcsKind::Jujutsu);
    assert!(
        !status.working_tree.is_dirty(),
        "a freshly committed jj project should not be dirty, got: {:?}",
        status.working_tree
    );
    assert!(!status.conflict.has_conflict);
}

#[tokio::test]
async fn jj_status_of_a_project_with_a_changed_file_reports_it_dirty() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");
    // jj auto-snapshots the working copy — no `jj add`/`jj status` step is
    // needed for this edit to count as a real, uncommitted change.
    fs::write(dir.path().join("b.txt"), "new file\n").unwrap();

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let status = VcsAdapter::read_project_status(&project).await;

    assert!(status.read_error.is_none());
    assert!(
        status.working_tree.is_dirty(),
        "a new untracked file should make the working copy dirty, got: {:?}",
        status.working_tree
    );
    assert!(!status.conflict.has_conflict);
}

#[tokio::test]
async fn jj_status_of_a_project_with_a_conflict_reports_it() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    jj_repo_with_a_real_conflict(dir.path());

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let status = VcsAdapter::read_project_status(&project).await;

    assert!(
        status.read_error.is_none(),
        "unexpected error: {:?}",
        status.read_error
    );
    assert!(
        status.conflict.has_conflict,
        "a real merge conflict must be read as a conflict, got: {:?}",
        status.conflict
    );
}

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

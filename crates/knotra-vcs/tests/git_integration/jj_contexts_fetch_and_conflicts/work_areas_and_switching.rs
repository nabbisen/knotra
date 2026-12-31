use super::*;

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

// Change the work area, by change: the target is an older change with
// other content; jj then names it as `@`, not only knotra's own copy of
// the file content.

#[tokio::test]
async fn jj_switch_context_to_a_change_id_lands_jjs_own_at_sign_there() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "first\n", "first");
    let first_id = current_change_id(dir.path());
    jj_commit(dir.path(), "a.txt", "second\n", "second");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let target = ContextTarget::JjChange {
        id: first_id.clone(),
    };
    let (result, _hint) = VcsAdapter::switch_context(&project, &target).await;
    assert!(
        result.success,
        "switch to change id failed: {:?}",
        result.error_message
    );

    // Not only knotra's own read of the file content — jj's own `@` must
    // actually have moved there too, confirmed by asking jj itself, not by
    // re-deriving the answer from the same adapter under test.
    let at_sign_id = current_change_id(dir.path());
    assert_eq!(
        at_sign_id, first_id,
        "jj's own @ should now be the named older change"
    );
}

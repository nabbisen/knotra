use super::*;

// ---------------------------------------------------------------------------
// RFC-039: `VcsAdapter::recent_commits` — no since-ref, `-n <limit>`/jj `..@-`
// ---------------------------------------------------------------------------

#[tokio::test]
async fn git_recent_commits_respects_limit_newest_first() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path()); // one commit, "initial"
    fs::write(dir.path().join("a.txt"), "a").unwrap();
    git(&["add", "a.txt"], dir.path());
    git(&["commit", "-m", "second"], dir.path());
    fs::write(dir.path().join("b.txt"), "b").unwrap();
    git(&["add", "b.txt"], dir.path());
    git(&["commit", "-m", "third"], dir.path());

    let project = make_project(dir.path());
    let result = VcsAdapter::recent_commits(&project, 2).await;

    assert!(
        result.error.is_none(),
        "unexpected error: {:?}",
        result.error
    );
    assert_eq!(result.entries.len(), 2, "limit=2 over 3 real commits");
    assert_eq!(result.entries[0].subject, "third");
    assert_eq!(result.entries[1].subject, "second");
}

#[tokio::test]
async fn git_recent_commits_returns_what_it_has_under_the_limit() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path()); // one commit, "initial"

    let project = make_project(dir.path());
    let result = VcsAdapter::recent_commits(&project, 5).await;

    assert!(
        result.error.is_none(),
        "unexpected error: {:?}",
        result.error
    );
    assert_eq!(
        result.entries.len(),
        1,
        "one real commit, limit 5 -- must return what exists, not error"
    );
    assert_eq!(result.entries[0].subject, "initial");
}

#[tokio::test]
async fn jj_recent_commits_respects_limit_and_excludes_the_working_copy() {
    if !jj_available() {
        eprintln!("jj not found — skipping jj integration test");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");
    jj_commit(dir.path(), "b.txt", "b", "second");
    jj_commit(dir.path(), "c.txt", "c", "third");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let result = VcsAdapter::recent_commits(&project, 2).await;

    assert!(
        result.error.is_none(),
        "unexpected error: {:?}",
        result.error
    );
    assert_eq!(
        result.entries.len(),
        2,
        "limit=2 over 3 real commits -- must not include the always-present, \
         always-empty working-copy commit as a fourth"
    );
    assert_eq!(result.entries[0].subject, "third");
    assert_eq!(result.entries[1].subject, "second");
}

#[tokio::test]
async fn jj_recent_commits_returns_what_it_has_under_the_limit() {
    if !jj_available() {
        eprintln!("jj not found — skipping jj integration test");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "only commit");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let result = VcsAdapter::recent_commits(&project, 5).await;

    assert!(
        result.error.is_none(),
        "unexpected error: {:?}",
        result.error
    );
    assert_eq!(
        result.entries.len(),
        1,
        "one real commit, limit 5 -- must return what exists, not error"
    );
    assert_eq!(result.entries[0].subject, "only commit");
}

/// RFC-039 D7's central finding, as a test rather than only a comment: a
/// fresh jj repository's working-copy commit (`@`) always exists and is
/// always empty/description-less until the first `jj commit`. Had
/// `recent_commits` used `..@` instead of `..@-` (the shape `log_since` also
/// carried until RFC-055 corrected it), this would return one spurious
/// entry — indistinguishable from a real commit to the panel — for every
/// repository that has never been committed to, which is exactly the state
/// D5 calls "no commits yet".
#[tokio::test]
async fn jj_recent_commits_on_a_fresh_repo_returns_empty_not_the_working_copy() {
    if !jj_available() {
        eprintln!("jj not found — skipping jj integration test");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    // No commits made — only the initial, empty working-copy commit exists.

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let result = VcsAdapter::recent_commits(&project, 5).await;

    assert!(
        result.error.is_none(),
        "unexpected error: {:?}",
        result.error
    );
    assert!(
        result.entries.is_empty(),
        "a repository with zero real commits must report zero entries, \
         not the empty working-copy commit as one: {:?}",
        result.entries
    );
}

// ---------------------------------------------------------------------------
// RFC-055: `VcsAdapter::log_since` — jj excludes the working copy (`..@-`)
// ---------------------------------------------------------------------------

/// Writes `filename` and sets a description on the *current* working-copy
/// commit via `jj describe` — without finalising it (RFC-055 D2's
/// described-but-uncommitted case). Unlike `jj_commit`, this does not start
/// a fresh working-copy commit afterward; `@` stays exactly where it was,
/// now with a message.
fn jj_describe_uncommitted(dir: &Path, filename: &str, contents: &str, message: &str) {
    fs::write(dir.join(filename), contents).unwrap();
    jj(&["describe", "-m", message], dir);
}

#[tokio::test]
async fn jj_log_since_excludes_the_phantom_working_copy_entry() {
    if !jj_available() {
        eprintln!("jj not found — skipping jj integration test");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "commit 1");
    jj_commit(dir.path(), "b.txt", "b", "commit 2");
    jj_commit(dir.path(), "c.txt", "c", "commit 3");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    // `root()` as the since-ref: a jj revset function, valid wherever this
    // string is substituted into `{since}..@-` (`jj.rs`) -- no bookmark
    // needed to exercise the fix.
    let commits = VcsAdapter::log_since(&project, "root()", None).await;

    assert!(
        commits.error.is_none(),
        "log_since error: {:?}",
        commits.error
    );
    assert!(
        commits.entries.iter().all(|e| !e.subject.is_empty()),
        "no returned entry may have an empty subject -- that is the \
         always-present, always-empty working-copy commit leaking through: {:?}",
        commits.entries
    );
    assert_eq!(commits.entries.len(), 3, "3 real commits, none phantom");
    assert_eq!(commits.entries[0].subject, "commit 3");
    assert_eq!(commits.entries[1].subject, "commit 2");
    assert_eq!(commits.entries[2].subject, "commit 1");
}

/// RFC-055 D2: a description set on `@` without finalising it (`jj
/// describe`, no `jj commit`) is deliberately excluded from the changelog --
/// a changelog documents what has been committed, and the working copy is
/// by definition still being written. Proven by exercising the real case,
/// not by asserting its absence in the abstract.
#[tokio::test]
async fn jj_log_since_excludes_a_described_but_uncommitted_change() {
    if !jj_available() {
        eprintln!("jj not found — skipping jj integration test");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "commit 1");
    jj_commit(dir.path(), "b.txt", "b", "commit 2");
    jj_commit(dir.path(), "c.txt", "c", "commit 3");
    jj_describe_uncommitted(dir.path(), "d.txt", "d", "wip: uncommitted change");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let commits = VcsAdapter::log_since(&project, "root()", None).await;

    assert!(
        commits.error.is_none(),
        "log_since error: {:?}",
        commits.error
    );
    assert_eq!(
        commits.entries.len(),
        3,
        "the described-but-uncommitted change must not appear as a 4th \
         entry: {:?}",
        commits.entries
    );
    assert!(
        commits
            .entries
            .iter()
            .all(|e| e.subject != "wip: uncommitted change"),
        "the description on `@` must not leak into the changelog before \
         it is committed: {:?}",
        commits.entries
    );
}

// ---------------------------------------------------------------------------
// jj freeze validation: exact bookmark name match (RFC-065 Amendment A1.2)
// ---------------------------------------------------------------------------

/// RFC-065 R4/R15: a Jujutsu bookmark name must be matched **exactly**, not
/// by prefix — the predecessor's `l.trim().starts_with(name)` made `v1`
/// read as "already in use" whenever `v10` existed too. One repository with
/// only a `v10` bookmark must find `v1` free; a second with `v1` itself
/// must find it taken.
#[tokio::test]
async fn jj_bookmark_name_match_is_exact_not_prefix() {
    if !jj_available() {
        eprintln!("jj not found — skipping jj integration test");
        return;
    }
    use std::collections::HashSet;

    // `v10` exists, `v1` does not: `v1` must be free.
    let dir_v10 = tempfile::tempdir().unwrap();
    init_jj_repo(dir_v10.path());
    jj_commit(dir_v10.path(), "a.txt", "a", "commit 1");
    jj(&["bookmark", "create", "v10", "-r", "@"], dir_v10.path());

    let project_v10 = Project::new("jj-repo-v10", dir_v10.path().to_str().unwrap());
    let projects_v10 = vec![project_v10.clone()];
    let selection_v10: HashSet<_> = [project_v10.id.clone()].into_iter().collect();
    let v = VcsAdapter::validate_freeze(&projects_v10, &selection_v10, "v1", 4).await;

    assert!(
        !v.entries[0].blockers.contains(&FreezeBlocker::NameInUse),
        "v1 must be free when only v10 exists, got: {:?}",
        v.entries[0].blockers
    );

    // `v1` itself exists: `v1` must be taken.
    let dir_v1 = tempfile::tempdir().unwrap();
    init_jj_repo(dir_v1.path());
    jj_commit(dir_v1.path(), "a.txt", "a", "commit 1");
    jj(&["bookmark", "create", "v1", "-r", "@"], dir_v1.path());

    let project_v1 = Project::new("jj-repo-v1", dir_v1.path().to_str().unwrap());
    let projects_v1 = vec![project_v1.clone()];
    let selection_v1: HashSet<_> = [project_v1.id.clone()].into_iter().collect();
    let v2 = VcsAdapter::validate_freeze(&projects_v1, &selection_v1, "v1", 4).await;

    assert!(
        v2.entries[0].blockers.contains(&FreezeBlocker::NameInUse),
        "v1 must be taken when v1 itself exists, got: {:?}",
        v2.entries[0].blockers
    );
}

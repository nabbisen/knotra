use super::*;

// ---------------------------------------------------------------------------
// List contexts (branches)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn list_contexts_returns_current_branch() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());

    let ctx_list = VcsAdapter::list_contexts(&project).await;

    assert!(
        ctx_list.warning.is_none() || !ctx_list.candidates.is_empty(),
        "unexpected: {:?}",
        ctx_list.warning
    );
    let current = ctx_list.candidates.iter().find(|c| c.is_current);
    assert!(current.is_some(), "should find current branch");
    assert_eq!(current.unwrap().label, "main");
}

#[tokio::test]
async fn list_contexts_includes_second_branch() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    git(&["checkout", "-b", "featurenew"], dir.path());
    git(&["checkout", "main"], dir.path());
    let project = make_project(dir.path());

    let ctx_list = VcsAdapter::list_contexts(&project).await;

    assert!(
        ctx_list.candidates.iter().any(|c| c.label == "featurenew"),
        "should list featurenew branch, found: {:?}",
        ctx_list
            .candidates
            .iter()
            .map(|c| &c.label)
            .collect::<Vec<_>>()
    );
}

// ---------------------------------------------------------------------------
// Changelog: log_since
// ---------------------------------------------------------------------------

#[tokio::test]
async fn log_since_collects_commits_since_tag() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    git(&["config", "user.email", "test@test.local"], dir.path());
    git(&["config", "user.name", "Test"], dir.path());
    git(&["tag", "v0.1.0"], dir.path()); // tag at initial commit

    // Two more commits after the tag.
    fs::write(dir.path().join("a.txt"), "a\n").unwrap();
    git(&["add", "a.txt"], dir.path());
    git(&["commit", "-m", "feat: add a"], dir.path());

    fs::write(dir.path().join("b.txt"), "b\n").unwrap();
    git(&["add", "b.txt"], dir.path());
    git(&["commit", "-m", "fix: fix b"], dir.path());

    let project = make_project(dir.path());
    let commits = VcsAdapter::log_since(&project, "v0.1.0", None).await;

    assert!(
        commits.error.is_none(),
        "log_since error: {:?}",
        commits.error
    );
    assert_eq!(
        commits.entries.len(),
        2,
        "should collect 2 commits, got {}",
        commits.entries.len()
    );
    assert!(
        commits
            .entries
            .iter()
            .any(|e| e.subject.contains("feat: add a"))
    );
    assert!(
        commits
            .entries
            .iter()
            .any(|e| e.subject.contains("fix: fix b"))
    );
}

// ---------------------------------------------------------------------------
// Validate freeze: clean repo is ready
// ---------------------------------------------------------------------------

#[tokio::test]
async fn clean_repo_passes_freeze_validation() {
    use std::collections::HashSet;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();

    let v = VcsAdapter::validate_freeze(&projects, &selection, "v3.0.0", 4).await;

    let entry = &v.entries[0];
    assert!(
        entry.blockers.is_empty(),
        "clean repo should have no blockers, got: {:?}",
        entry.blockers
    );
    assert!(entry.ready());
    assert!(v.all_ready());
}

#[tokio::test]
async fn dirty_repo_blocks_freeze_validation() {
    use std::collections::HashSet;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    // Make it dirty.
    fs::write(dir.path().join("README.md"), "dirty\n").unwrap();

    let project = make_project(dir.path());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();

    let v = VcsAdapter::validate_freeze(&projects, &selection, "v4.0.0", 4).await;

    assert!(
        v.entries[0]
            .blockers
            .contains(&FreezeBlocker::UncommittedChanges),
        "dirty repo should block with UncommittedChanges, got: {:?}",
        v.entries[0].blockers
    );
    assert!(!v.all_ready());
}

/// RFC-065 R1: `validate_freeze` opens and reports on exactly the selected
/// projects — a two-project workspace with one selected yields exactly one
/// entry, for that project. The unselected project is never part of the
/// returned validation at all, not merely marked as excluded within it (the
/// pre-RFC-065 `included: false` row this replaces).
#[tokio::test]
async fn only_the_selected_project_is_validated() {
    use std::collections::HashSet;

    let selected_dir = tempfile::tempdir().unwrap();
    init_repo(selected_dir.path());
    let selected_project = make_project(selected_dir.path());

    let unselected_dir = tempfile::tempdir().unwrap();
    init_repo(unselected_dir.path());
    let unselected_project =
        Project::new("unselected-repo", unselected_dir.path().to_str().unwrap());

    let projects = vec![selected_project.clone(), unselected_project];
    let selection: HashSet<_> = [selected_project.id.clone()].into_iter().collect();

    let v = VcsAdapter::validate_freeze(&projects, &selection, "v5.0.0", 4).await;

    assert_eq!(
        v.entries.len(),
        1,
        "only the selected project should be validated, got: {:?}",
        v.entries
            .iter()
            .map(|e| &e.project_name)
            .collect::<Vec<_>>()
    );
    assert_eq!(v.entries[0].project_id, selected_project.id);
}

/// RFC-065 R5: a project with several blockers reports all of them, not
/// only the first — a dirty repository with an existing tag reports both.
#[tokio::test]
async fn dirty_repo_with_existing_tag_reports_both_blockers() {
    use std::collections::HashSet;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    git(&["tag", "v6.0.0"], dir.path());
    fs::write(dir.path().join("README.md"), "dirty\n").unwrap();

    let project = make_project(dir.path());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();

    let v = VcsAdapter::validate_freeze(&projects, &selection, "v6.0.0", 4).await;
    let blockers = &v.entries[0].blockers;

    assert!(
        blockers.contains(&FreezeBlocker::UncommittedChanges),
        "should report UncommittedChanges, got: {blockers:?}"
    );
    assert!(
        blockers.contains(&FreezeBlocker::NameInUse),
        "should report NameInUse, got: {blockers:?}"
    );
}

/// RFC-065 R7: Git's untracked-file count appears as a `FreezeNote` on a
/// ready row.
#[tokio::test]
async fn untracked_file_is_ready_with_a_note() {
    use std::collections::HashSet;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    fs::write(dir.path().join("new-file.txt"), "new\n").unwrap();

    let project = make_project(dir.path());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();

    let v = VcsAdapter::validate_freeze(&projects, &selection, "v7.0.0", 4).await;
    let entry = &v.entries[0];

    assert!(
        entry.ready(),
        "an untracked file must not block the freeze, blockers: {:?}",
        entry.blockers
    );
    assert_eq!(entry.notes, vec![FreezeNote::UntrackedFiles(1)]);
}

/// RFC-065 Amendment A1.1/R13: a planted Git probe failure must yield
/// `Unreadable`, never a ready entry. The plant: a directory whose `.git`
/// is a plain empty file rather than a real repository — `detect_vcs_kind`
/// classifies it as Git from `.git`'s mere presence (it only checks
/// `.exists()`), so `git::validate_for_freeze` runs and `GitBackend::open`
/// is the probe that genuinely fails against it; any honest plant works,
/// and this is the first one in the pipeline.
#[tokio::test]
async fn a_broken_git_repository_is_unreadable_not_ready() {
    use std::collections::HashSet;

    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(".git"), "not a real git repository\n").unwrap();
    let project = make_project(dir.path());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();

    let v = VcsAdapter::validate_freeze(&projects, &selection, "v8.0.0", 4).await;
    let entry = &v.entries[0];

    assert!(!entry.ready(), "a broken repository must not be ready");
    assert_eq!(entry.blockers.len(), 1);
    match &entry.blockers[0] {
        FreezeBlocker::Unreadable { reason } => {
            assert!(
                !reason.is_empty(),
                "Unreadable's reason should name the probe that failed"
            );
        }
        other => panic!("expected Unreadable, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Context switch
// ---------------------------------------------------------------------------

#[tokio::test]
async fn switch_context_changes_branch() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    // Use a branch name without "/" so switch_context treats it as a local branch.
    git(&["checkout", "-b", "featurex"], dir.path());
    git(&["checkout", "main"], dir.path());

    let project = make_project(dir.path());
    let target = ContextTarget::GitLocalBranch {
        name: "featurex".to_owned(),
    };
    let (result, _hint) = VcsAdapter::switch_context(&project, &target).await;

    assert!(
        result.success,
        "switch failed: {:?}\nstderr: {}",
        result.error_message, result.stderr
    );

    let output = git_command(&["symbolic-ref", "--short", "HEAD"], dir.path())
        .output()
        .unwrap();
    let branch = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    assert_eq!(branch, "featurex", "expected featurex, got {:?}", branch);
}

#[tokio::test]
async fn switch_context_changes_slash_local_branch() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    git(&["checkout", "-b", "feature/foo"], dir.path());
    git(&["checkout", "main"], dir.path());

    let project = make_project(dir.path());
    let target = ContextTarget::GitLocalBranch {
        name: "feature/foo".to_owned(),
    };
    let (result, _hint) = VcsAdapter::switch_context(&project, &target).await;

    assert!(
        result.success,
        "switch failed: {:?}\nstderr: {}",
        result.error_message, result.stderr
    );

    let output = git_command(&["symbolic-ref", "--short", "HEAD"], dir.path())
        .output()
        .unwrap();
    let branch = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    assert_eq!(
        branch, "feature/foo",
        "expected feature/foo, got {branch:?}"
    );
}

#[tokio::test]
async fn switch_context_remote_branch_uses_explicit_remote_target() {
    let remote_dir = tempfile::tempdir().unwrap();
    let clone1_dir = tempfile::tempdir().unwrap();
    let clone2_dir = tempfile::tempdir().unwrap();

    git(&["init", "--bare", "-b", "main"], remote_dir.path());
    git_command(
        &["clone", remote_dir.path().to_str().unwrap(), "."],
        clone1_dir.path(),
    )
    .status()
    .unwrap();
    git(
        &["config", "user.email", "test@test.local"],
        clone1_dir.path(),
    );
    git(&["config", "user.name", "Test"], clone1_dir.path());

    fs::write(clone1_dir.path().join("README.md"), "base\n").unwrap();
    git(&["add", "README.md"], clone1_dir.path());
    git(&["commit", "-m", "base"], clone1_dir.path());
    git(&["push", "-u", "origin", "main"], clone1_dir.path());
    git(&["checkout", "-b", "feature/foo"], clone1_dir.path());
    fs::write(clone1_dir.path().join("feature.txt"), "feature\n").unwrap();
    git(&["add", "feature.txt"], clone1_dir.path());
    git(&["commit", "-m", "feature"], clone1_dir.path());
    git(&["push", "-u", "origin", "feature/foo"], clone1_dir.path());

    git_command(
        &["clone", remote_dir.path().to_str().unwrap(), "."],
        clone2_dir.path(),
    )
    .status()
    .unwrap();
    git(&["fetch", "origin"], clone2_dir.path());

    let project = make_project(clone2_dir.path());
    let ctx_list = VcsAdapter::list_contexts(&project).await;
    let candidate = ctx_list
        .candidates
        .iter()
        .find(|candidate| {
            matches!(
                &candidate.target,
                ContextTarget::GitRemoteBranch { full_name, .. } if full_name == "origin/feature/foo"
            )
        })
        .expect("remote feature/foo candidate");

    let (result, _hint) = VcsAdapter::switch_context(&project, &candidate.target).await;
    assert!(
        result.success,
        "switch failed: {:?}\nstderr: {}",
        result.error_message, result.stderr
    );

    let output = git_command(&["symbolic-ref", "--short", "HEAD"], clone2_dir.path())
        .output()
        .unwrap();
    let branch = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    assert_eq!(
        branch, "feature/foo",
        "expected feature/foo, got {branch:?}"
    );
}

// ---------------------------------------------------------------------------
// State 10: jj project (skipped when jj not available)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn jj_repo_uses_jujutsu_vcs_kind() {
    if !require_jj_or_skip() {
        return;
    }

    let dir = tempfile::tempdir().unwrap();
    let status = Command::new("jj")
        .args(["git", "init"])
        .current_dir(dir.path())
        .status();
    let init_ok = matches!(status, Ok(s) if s.success());
    // RFC-090 §1/D2: an `init` that fails is a real failure under
    // `KNOTRA_REQUIRE_JJ`, not a second, independent silent skip — the same
    // `require_or_skip` every other Jujutsu test's availability check uses.
    if !require_or_skip(init_ok, "jj git init failed") {
        return;
    }

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let status = VcsAdapter::read_project_status(&project).await;

    // The project should be recognised as jj, not produce a read error.
    assert_eq!(status.identity.vcs_kind, VcsKind::Jujutsu);
}

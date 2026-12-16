use super::*;

// ---------------------------------------------------------------------------
// §16.4 State 8: Tag created — validate_for_freeze and tag ops
// ---------------------------------------------------------------------------

#[tokio::test]
async fn tag_created_blocks_freeze_validation() {
    use knotra_vcs::VcsAdapter;
    use std::collections::HashSet;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    git(&["tag", "v1.0.0"], dir.path());

    let project = make_project(dir.path());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();

    let validation = VcsAdapter::validate_freeze(&projects, &selection, "v1.0.0", 4).await;
    let entry = &validation.entries[0];

    assert!(
        entry.blockers.contains(&FreezeBlocker::NameInUse),
        "existing tag should block freeze with NameInUse, got: {:?}",
        entry.blockers
    );
}

#[tokio::test]
async fn tag_create_and_delete_roundtrip() {
    use knotra_vcs::VcsAdapter;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());

    // Create tag.
    let create_result = VcsAdapter::create_tag(&project, "v2.0.0").await;
    assert!(
        create_result.success,
        "tag_create failed: {:?}",
        create_result.error_message
    );
    // Task 103: `tag_create`'s own `run_git`-style precomputed-local path
    // sets `project_name` too, not only the simpler direct-`project` sites.
    assert_eq!(create_result.project_name.as_deref(), Some("test-repo"));

    // Verify via validate.
    use std::collections::HashSet;
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();
    let v = VcsAdapter::validate_freeze(&projects, &selection, "v2.0.0", 4).await;
    assert!(
        v.entries[0].blockers.contains(&FreezeBlocker::NameInUse),
        "tag should be detected after creation, got: {:?}",
        v.entries[0].blockers
    );

    // Delete tag (rollback).
    let delete_result = VcsAdapter::delete_tag(&project, "v2.0.0").await;
    assert!(
        delete_result.success,
        "tag_delete failed: {:?}",
        delete_result.error_message
    );

    // Verify gone.
    let v2 = VcsAdapter::validate_freeze(&projects, &selection, "v2.0.0", 4).await;
    assert!(
        !v2.entries[0].blockers.contains(&FreezeBlocker::NameInUse),
        "tag should be gone after deletion, got: {:?}",
        v2.entries[0].blockers
    );
}

#[tokio::test]
async fn execute_freeze_with_message_creates_annotated_git_tag() {
    use std::collections::HashSet;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();
    let validation = VcsAdapter::validate_freeze(&projects, &selection, "v2.1.0", 4).await;

    let result =
        VcsAdapter::execute_freeze_with_message(&projects, &validation, Some("release note")).await;

    assert!(
        matches!(result.outcome, knotra_vcs::FreezeOutcome::Success),
        "freeze failed: {:?}",
        result
    );

    let output = git_command(&["cat-file", "-p", "v2.1.0"], dir.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git cat-file failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let tag_object = String::from_utf8_lossy(&output.stdout);
    assert!(
        tag_object.contains("release note"),
        "annotated tag should contain message, got {tag_object:?}"
    );
}

/// RFC-073 A8 handoff Amendment A4 §2 (Review 373 S2): two real projects,
/// the second one's folder missing at execution time (gone between
/// validation and the run, the race `execute_freeze_with_message`'s own
/// per-entry `detect_vcs_kind` re-check exists for) -- the first project's
/// tag really is created, then really is deleted again once the second
/// fails, and `FreezeProjectResult` still records that first project as
/// `success: true` (its own operation really did succeed) alongside
/// `rollback_attempted: true` and `rollback_succeeded: Some(true)`. This is
/// the documented premise Review 373 S2 names: the view layer's own bug
/// was reading `success` without `rollback_attempted`, never this.
/// `error_message` (new this amendment) carries the second project's own
/// "no repository" reason, since a missing folder leaves `stderr` empty.
#[tokio::test]
async fn execute_freeze_with_message_rolls_back_a_completed_project_when_a_later_one_fails() {
    use knotra_vcs::model::operation::{FreezeValidation, FreezeValidationEntry};

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());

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
    assert_eq!(result.project_results.len(), 2);

    let first = &result.project_results[0];
    assert!(first.success, "first project's own tag creation succeeded");
    assert!(
        first.rollback_attempted,
        "first project should be rolled back"
    );
    assert_eq!(first.rollback_succeeded, Some(true));

    let tag_list = git_command(&["tag", "-l", "v3.0.0"], dir.path())
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&tag_list.stdout).trim().is_empty(),
        "tag should be gone after rollback"
    );

    let second = &result.project_results[1];
    assert!(!second.success);
    assert!(
        second
            .error_message
            .as_deref()
            .is_some_and(|msg| msg.contains("no repository")),
        "expected a 'no repository' error_message, got: {:?}",
        second.error_message
    );
}

// ---------------------------------------------------------------------------
// RFC-081 D4: `release_point_name_problem`'s own oracle test — the promise
// is one-way (knotra never accepts a name Git refuses), checked against
// `git check-ref-format`/`git tag`, and `jj bookmark create` wherever `jj`
// is installed.
// ---------------------------------------------------------------------------

/// Each rule's own edge (refused by knotra; not checked against Git here,
/// since the promise is one-way), and names that pass every rule
/// (`v1.2.3`, `a.b_c-d`, `1`, `V-1_0`) — the fixed list D4 itself names.
const RELEASE_POINT_NAME_ORACLE_CASES: &[&str] = &[
    "",       // empty
    "v1 2",   // a disallowed character (space)
    ".v1",    // starts with a dot
    "-x",     // starts with a dash
    "x.",     // ends with a dot
    "a..b",   // a double dot
    "a.lock", // ends with ".lock"
    "v1.2.3", "a.b_c-d", "1", "V-1_0",
];

/// For every name the function accepts, `git check-ref-format` and a real
/// `git tag` both accept it too — proving knotra never accepts a name Git
/// itself would refuse. Names the function refuses are not checked against
/// Git at all: the promise is one-way (D4's own Decision 2 — Git also
/// accepts `/` and `+`, which the field's own characters rule excludes on
/// purpose).
#[tokio::test]
async fn release_point_name_problem_oracle_against_git() {
    use knotra_vcs::release_point_name_problem;

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());

    for name in RELEASE_POINT_NAME_ORACLE_CASES {
        if release_point_name_problem(name).is_some() {
            continue;
        }

        let check = git_command(
            &["check-ref-format", &format!("refs/tags/{name}")],
            dir.path(),
        )
        .status()
        .unwrap();
        assert!(
            check.success(),
            "knotra accepts {name:?}, but `git check-ref-format` refuses it"
        );

        let create = git_command(&["tag", name], dir.path()).status().unwrap();
        assert!(
            create.success(),
            "knotra accepts {name:?}, but `git tag` refuses it"
        );
        // Clean up so a later name in this same loop is unaffected.
        git(&["tag", "-d", name], dir.path());
    }
}

/// The same oracle, against `jj bookmark create`, wherever `jj` is
/// installed — skips with a printed note otherwise (D4's own report
/// requirement: state whether this ran, locally and on each CI platform).
#[tokio::test]
async fn release_point_name_problem_oracle_against_jj_bookmark_create() {
    use knotra_vcs::release_point_name_problem;

    if !jj_available() {
        println!(
            "release_point_name_problem_oracle_against_jj_bookmark_create: skipped, `jj` is \
             not on PATH"
        );
        return;
    }

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    init_jj_repo(dir.path());

    for name in RELEASE_POINT_NAME_ORACLE_CASES {
        if release_point_name_problem(name).is_some() {
            continue;
        }

        let create = jj_command(&["bookmark", "create", name, "-r", "@"], dir.path())
            .status()
            .unwrap();
        assert!(
            create.success(),
            "knotra accepts {name:?}, but `jj bookmark create` refuses it"
        );
        jj(&["bookmark", "delete", name], dir.path());
    }
}

// ---------------------------------------------------------------------------
// RFC-081 D4/S3: a release-point name the field's own check refuses is
// refused again here, before any project is touched.
// ---------------------------------------------------------------------------

/// `execute_freeze_with_message` refuses a bad name before running any
/// command at all: every project in the validation comes back Failed, with
/// no rollback needed (nothing ran to roll back), and the repository is
/// untouched.
#[tokio::test]
async fn execute_freeze_with_message_refuses_a_bad_name_before_touching_any_project() {
    use knotra_vcs::model::operation::{FreezeValidation, FreezeValidationEntry};

    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());
    let projects = vec![project.clone()];
    let validation = FreezeValidation {
        // A dot at the start: refused by D4's own edges rule.
        freeze_name: ".v1".to_owned(),
        entries: vec![FreezeValidationEntry {
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            notes: Vec::new(),
            blockers: Vec::new(),
        }],
    };

    let result = VcsAdapter::execute_freeze_with_message(&projects, &validation, None).await;

    assert_eq!(result.project_results.len(), 1);
    let only = &result.project_results[0];
    assert!(!only.success, "a refused name must not succeed");
    assert!(
        only.commands_executed.is_empty(),
        "no command may run when the name itself is refused, got: {:?}",
        only.commands_executed
    );
    assert!(
        !only.rollback_attempted,
        "nothing ran, so nothing needs a rollback"
    );

    let tag_list = git_command(&["tag", "-l"], dir.path()).output().unwrap();
    assert!(
        String::from_utf8_lossy(&tag_list.stdout).trim().is_empty(),
        "no tag may exist after a refused name"
    );
}

/// `create_tag_with_message` (and so `create_tag`, which delegates to it)
/// refuses a bad name before running any command — the same guard, for a
/// caller that reaches this function directly rather than through
/// `execute_freeze_with_message`.
#[tokio::test]
async fn create_tag_with_message_refuses_a_bad_name_before_running_any_command() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());

    // Two dots in a row: refused by D4's own double-dot rule.
    let result = VcsAdapter::create_tag(&project, "a..b").await;

    assert!(!result.success, "a refused name must not succeed");
    assert!(
        result.commands_executed.is_empty(),
        "no command may run when the name itself is refused, got: {:?}",
        result.commands_executed
    );

    let tag_list = git_command(&["tag", "-l"], dir.path()).output().unwrap();
    assert!(
        String::from_utf8_lossy(&tag_list.stdout).trim().is_empty(),
        "no tag may exist after a refused name"
    );
}

/// S3's own other half: `delete_tag` never refuses a name, since it acts on
/// names that already exist — including ones saved before 0.39, like
/// `release/1.0` (a `/` this handoff's own D4 check refuses outright, since
/// it is outside the field's allowed characters). A test proves the
/// rollback of an old tag like this still runs.
#[tokio::test]
async fn delete_tag_still_rolls_back_an_old_release_1_0_style_name() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());

    // Made directly with `git`, as a name saved before 0.39's own check
    // existed would have been — never through knotra's own `create_tag`,
    // which would refuse it.
    git(&["tag", "release/1.0"], dir.path());
    assert_eq!(
        knotra_vcs::release_point_name_problem("release/1.0"),
        Some(knotra_vcs::NameProblem::InvalidCharacter),
        "this name must be one D4's own check would refuse on the way in"
    );

    let delete_result = VcsAdapter::delete_tag(&project, "release/1.0").await;
    assert!(
        delete_result.success,
        "delete_tag must still roll back an old tag whose name the new check would refuse: {:?}",
        delete_result.error_message
    );

    let tag_list = git_command(&["tag", "-l", "release/1.0"], dir.path())
        .output()
        .unwrap();
    assert!(
        String::from_utf8_lossy(&tag_list.stdout).trim().is_empty(),
        "the old tag must be gone after rollback"
    );
}

// ---------------------------------------------------------------------------
// §16.4 State 9: Permission-error (simulate with non-existent path)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn nonexistent_path_returns_read_error() {
    let project = Project::new("missing", "/nonexistent/path/to/nowhere");
    let status = VcsAdapter::read_project_status(&project).await;
    assert!(
        status.read_error.is_some(),
        "non-existent path should produce read_error"
    );
}

#[tokio::test]
async fn repo_exists_returns_false_for_missing_path() {
    let project = Project::new("missing", "/nonexistent/path");
    assert!(!VcsAdapter::repo_exists(&project));
}

#[tokio::test]
async fn repo_exists_returns_true_for_valid_repo() {
    let dir = tempfile::tempdir().unwrap();
    init_repo(dir.path());
    let project = make_project(dir.path());
    assert!(VcsAdapter::repo_exists(&project));
}

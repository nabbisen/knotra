use super::*;
use crate::model::{
    operation::{FreezeBlocker, FreezeValidationEntry},
    project::{Project, ProjectId},
};

fn ready_entry(project_id: ProjectId, project_name: &str) -> FreezeValidationEntry {
    FreezeValidationEntry {
        project_id,
        project_name: project_name.to_owned(),
        notes: Vec::new(),
        blockers: Vec::new(),
    }
}

/// RFC-065 D4/R6: a task that fails to join must still yield an entry
/// for its project, carrying the join error — never silently dropped,
/// which is what `validate_freeze`'s predecessor did with `if let
/// Ok(e) = h.await { entries.push(e) }`. Seen to fail first against a
/// faithful copy of that old logic (see the review request for the
/// captured failure) before trusting `collect_freeze_entries` against
/// it.
#[tokio::test]
async fn a_panicking_task_still_yields_one_entry_per_project() {
    let ok_project = Project::new("ok-project", "/does/not/matter");
    let panics_project = Project::new("panics-project", "/does/not/matter");
    let projects = vec![ok_project.clone(), panics_project.clone()];

    let ok_id = ok_project.id.clone();
    let handles: Vec<tokio::task::JoinHandle<FreezeValidationEntry>> = vec![
        tokio::spawn(async move { ready_entry(ok_id, "ok-project") }),
        tokio::spawn(async move { panic!("synthetic join failure for the D4/R6 test") }),
    ];

    let entries = collect_freeze_entries(&projects, handles).await;

    assert_eq!(
        entries.len(),
        2,
        "one entry per project handed in, even when a task panics"
    );
    assert_eq!(entries[0].project_name, "ok-project");
    assert!(!entries[0].is_blocked());

    assert_eq!(entries[1].project_name, "panics-project");
    assert_eq!(entries[1].blockers.len(), 1);
    match &entries[1].blockers[0] {
        FreezeBlocker::Unreadable { reason } => {
            assert!(
                reason.contains("task join error"),
                "reason should name the join error, got: {reason}"
            );
        }
        other => panic!("expected Unreadable, got {other:?}"),
    }
}

/// RFC-080 D1's own real-run proof: a release-point-undo command, built
/// through the new `-C`-based code path for a folder containing both a
/// space and a `'`, actually deletes the tag when run through the
/// platform's own shell — even with that shell's cwd set to somewhere
/// else entirely, proving `-C` (not the invoking shell's `cd` state)
/// is what decides which repository the command acts on.
#[test]
fn release_point_undo_command_deletes_the_tag_from_any_cwd() {
    let base = tempfile::tempdir().expect("create base tempdir");
    let repo = base.path().join("it's a repo with spaces");
    std::fs::create_dir(&repo).expect("create repo folder");
    let elsewhere = base.path().join("elsewhere");
    std::fs::create_dir(&elsewhere).expect("create unrelated cwd folder");

    let nonexistent_global_gitconfig = base.path().join("no-such-gitconfig");
    let run_git = |args: &[&str]| {
        let status = crate::process::host_command("git", Some(&repo))
            .args(args)
            .env("GIT_CONFIG_GLOBAL", &nonexistent_global_gitconfig)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@test.local")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@test.local")
            .status()
            .expect("git command failed to spawn");
        assert!(status.success(), "git {args:?} failed in {repo:?}");
    };
    run_git(&["init", "-b", "main"]);
    std::fs::write(repo.join("README.md"), "# test\n").unwrap();
    run_git(&["add", "README.md"]);
    run_git(&["commit", "-m", "initial"]);
    run_git(&["tag", "v1"]);

    let folder = repo.to_str().expect("repo path is valid UTF-8");
    let command = crate::vcs::command_line::git_command_line(folder, &["tag", "-d", "v1"]);
    assert!(command.starts_with("git -C"));
    assert!(!command.contains("cd "));
    assert!(!command.contains("&&"));

    let output = crate::process::host_command(
        if cfg!(windows) { "powershell" } else { "sh" },
        Some(&elsewhere),
    )
    .args(if cfg!(windows) {
        vec!["-NoProfile", "-NonInteractive", "-Command", &command]
    } else {
        vec!["-c", &command]
    })
    .env("GIT_CONFIG_GLOBAL", &nonexistent_global_gitconfig)
    .env("GIT_CONFIG_NOSYSTEM", "1")
    .output()
    .expect("shell failed to spawn");
    assert!(
        output.status.success(),
        "running {command:?} from {elsewhere:?} failed: stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );

    let list = crate::process::host_command("git", Some(&repo))
        .args(["tag", "--list"])
        .env("GIT_CONFIG_GLOBAL", &nonexistent_global_gitconfig)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("git tag --list failed to spawn");
    let tags = String::from_utf8_lossy(&list.stdout);
    assert!(
        !tags.contains("v1"),
        "tag v1 should be gone after running the undo command, still present: {tags:?}"
    );
}

/// RFC-081 D2: Save release point's "project not found" failure path
/// (the entry's own project id is not in `projects`) carries a step —
/// it has no more specific situation of its own, so it takes the
/// generic `release_point_not_saved` default.
#[tokio::test]
async fn a_missing_project_carries_a_release_point_not_saved_step() {
    use crate::model::operation::{FreezeOutcome, FreezeValidationEntry, RecoverySituation};

    let missing_id = ProjectId::new();
    let validation = crate::model::operation::FreezeValidation {
        freeze_name: "v1".to_owned(),
        entries: vec![FreezeValidationEntry {
            project_id: missing_id.clone(),
            project_name: "missing-project".to_owned(),
            notes: Vec::new(),
            blockers: Vec::new(),
        }],
    };

    let result = super::VcsAdapter::execute_freeze_with_message(&[], &validation, None).await;

    // Nothing succeeded, so there is nothing to roll back — this is
    // `execute_freeze_with_message`'s own existing outcome for that
    // shape, not a new RFC-081 behaviour.
    assert_eq!(result.outcome, FreezeOutcome::RolledBack);
    assert_eq!(result.project_results.len(), 1);
    let project_result = &result.project_results[0];
    assert!(!project_result.success);
    let hint = project_result
        .recovery_hint
        .as_ref()
        .expect("a failed Save release point must carry a step");
    assert_eq!(
        hint.situation_kind,
        Some(RecoverySituation::ReleasePointNotSaved)
    );
}

/// RFC-081 D2: a project with no repository at its path (so Save
/// release point's own `tag_create`/`bookmark_create` is never even
/// reached) still carries a step — same generic default.
#[tokio::test]
async fn a_project_with_no_repository_carries_a_release_point_not_saved_step() {
    use crate::model::operation::{FreezeOutcome, RecoverySituation};

    let dir = tempfile::tempdir().expect("create tempdir");
    let project = Project::new("not-a-repo", dir.path().to_str().unwrap());
    let validation = crate::model::operation::FreezeValidation {
        freeze_name: "v1".to_owned(),
        entries: vec![ready_entry(project.id.clone(), "not-a-repo")],
    };

    let result = super::VcsAdapter::execute_freeze_with_message(
        std::slice::from_ref(&project),
        &validation,
        None,
    )
    .await;

    assert_eq!(result.outcome, FreezeOutcome::RolledBack);
    assert_eq!(result.project_results.len(), 1);
    let project_result = &result.project_results[0];
    assert!(!project_result.success);
    let hint = project_result
        .recovery_hint
        .as_ref()
        .expect("a failed Save release point must carry a step");
    assert_eq!(
        hint.situation_kind,
        Some(RecoverySituation::ReleasePointNotSaved)
    );
}

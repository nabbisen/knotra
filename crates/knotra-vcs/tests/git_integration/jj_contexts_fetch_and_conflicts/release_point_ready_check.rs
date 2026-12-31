use super::*;

use std::collections::HashSet;

use knotra_vcs::model::operation::{FreezeValidation, FreezeValidationEntry};

// ---------------------------------------------------------------------------
// Release point: ready check, and undo when a later project fails
// ---------------------------------------------------------------------------

#[tokio::test]
async fn jj_clean_repo_passes_freeze_validation() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();
    let v = VcsAdapter::validate_freeze(&projects, &selection, "v1.0.0", 4).await;
    assert!(
        v.entries[0].blockers.is_empty(),
        "a clean jj repo should have no blockers, got: {:?}",
        v.entries[0].blockers
    );
}

/// RFC-090 §3/D5, defect 1 — the invariant it closes: an unreadable
/// conflict state must become `FreezeBlocker::Unreadable`, never "no
/// blockers" (as a clean repo would report). `.jj` made unreadable
/// (permission denied) proves this end to end through `validate_freeze`,
/// the one place a user actually sees this state.
///
/// This does **not** isolate the specific sub-case the defect was in
/// (`detect_jj_conflict`'s own `jj log` starting, then failing, with empty
/// stdout, while the repository otherwise opens fine) — `.jj` made fully
/// unreadable also fails `endringer_jj::JjBackend::open`'s own earlier
/// read, which already correctly reported `Unreadable` before this fix.
/// Triggering only the later `jj log` call to fail, without also breaking
/// that earlier read, would need either a specific internal `.jj` storage
/// layout this suite does not otherwise depend on, or injecting a fake
/// `jj` ahead of the real one on `PATH` — unsound here, since
/// `std::env::set_var` racing this test binary's own concurrent test
/// threads is exactly the hazard `knotra-vcs/src/process.rs`'s own doc
/// comment warns against. Per the handoff's own D3 ("isolate the test
/// process without changing production code for it; if that cannot be
/// done, stop and report"): reported here, not forced. This test proves
/// only the end-to-end behaviour, through `validate_freeze` — the
/// narrower decision it depends on (a failed run must never read as
/// "clean") has its own isolated, jj-free test now,
/// `classify_jj_conflict_output`'s own cases in `jj/tests.rs`
/// (RFC-090 Amendment A1 §4).
#[cfg(unix)]
#[tokio::test]
async fn jj_unreadable_conflict_state_blocks_freeze_as_unreadable_not_clean() {
    use std::os::unix::fs::PermissionsExt;

    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");

    /// Restores `.jj`'s own permissions on drop, so a failed assertion
    /// below still leaves a directory the test harness's own temp-dir
    /// cleanup can remove.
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
    std::fs::set_permissions(&jj_dir, std::fs::Permissions::from_mode(0o000))
        .expect("could not remove .jj's own permissions");

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();
    let v = VcsAdapter::validate_freeze(&projects, &selection, "v1.0.0", 4).await;

    assert!(
        v.entries[0]
            .blockers
            .iter()
            .any(|b| matches!(b, knotra_vcs::FreezeBlocker::Unreadable { .. })),
        "an unreadable conflict state must block as Unreadable, never report \"no blockers\" \
         as if the repo were clean — got: {:?}",
        v.entries[0].blockers
    );
}

#[tokio::test]
async fn jj_bookmark_create_and_delete_roundtrip_through_validate_freeze() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");
    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();

    let create_result = VcsAdapter::create_tag(&project, "v2.0.0").await;
    assert!(
        create_result.success,
        "bookmark create failed: {:?}\nstderr: {}",
        create_result.error_message, create_result.stderr
    );

    let v = VcsAdapter::validate_freeze(&projects, &selection, "v2.0.0", 4).await;
    assert!(
        v.entries[0]
            .blockers
            .contains(&knotra_vcs::FreezeBlocker::NameInUse),
        "bookmark should be detected after creation, got: {:?}",
        v.entries[0].blockers
    );

    let delete_result = VcsAdapter::delete_tag(&project, "v2.0.0").await;
    assert!(
        delete_result.success,
        "bookmark delete failed: {:?}\nstderr: {}",
        delete_result.error_message, delete_result.stderr
    );

    let v2 = VcsAdapter::validate_freeze(&projects, &selection, "v2.0.0", 4).await;
    assert!(
        !v2.entries[0]
            .blockers
            .contains(&knotra_vcs::FreezeBlocker::NameInUse),
        "bookmark should be gone after deletion, got: {:?}",
        v2.entries[0].blockers
    );
}

#[tokio::test]
async fn jj_execute_freeze_rolls_back_a_completed_bookmark_when_a_later_project_fails() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    init_jj_repo(dir.path());
    jj_commit(dir.path(), "a.txt", "a", "first");
    let project = Project::new("jj-repo", dir.path().to_str().unwrap());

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

    let first = &result.project_results[0];
    assert!(
        first.success,
        "first project's own bookmark creation succeeded"
    );
    assert!(
        first.rollback_attempted,
        "first project should be rolled back"
    );
    assert_eq!(first.rollback_succeeded, Some(true));

    let bookmark_list = jj_command(&["bookmark", "list"], dir.path())
        .output()
        .unwrap();
    assert!(
        !String::from_utf8_lossy(&bookmark_list.stdout).contains("v3.0.0"),
        "bookmark should be gone after rollback"
    );
}

// Ready check: a project with a conflict is refused for that reason.

#[tokio::test]
async fn jj_project_with_a_conflict_is_refused_for_that_reason_not_some_other() {
    if !require_jj_or_skip() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    jj_repo_with_a_real_conflict(dir.path());

    let project = Project::new("jj-repo", dir.path().to_str().unwrap());
    let projects = vec![project.clone()];
    let selection: HashSet<_> = [project.id.clone()].into_iter().collect();
    let v = VcsAdapter::validate_freeze(&projects, &selection, "v1.0.0", 4).await;

    assert!(
        v.entries[0]
            .blockers
            .contains(&knotra_vcs::FreezeBlocker::UnresolvedConflict),
        "a project with a real conflict must be refused specifically as UnresolvedConflict, \
         got: {:?}",
        v.entries[0].blockers
    );
}

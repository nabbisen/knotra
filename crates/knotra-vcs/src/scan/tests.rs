use super::*;
use std::sync::atomic::AtomicBool;

/// RFC-076 stage 1 §4: a fixture script once ran git commands inside
/// knotra's own checkout. Every test here builds its fixtures under an
/// absolute temporary root, and checks that before writing anything.
fn assert_safe_root(root: &Path) {
    assert!(
        root.is_absolute(),
        "test root must be absolute: {}",
        root.display()
    );
    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("knotra's workspace root must resolve");
    let root_resolved = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    assert!(
        !root_resolved.starts_with(&workspace_root),
        "test root {} must not be inside knotra's own workspace {}",
        root.display(),
        workspace_root.display()
    );
}

fn tempdir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    assert_safe_root(dir.path());
    dir
}

fn make_git_dir(path: &Path) {
    std::fs::create_dir_all(path).unwrap();
    std::fs::create_dir(path.join(".git")).unwrap();
}

fn make_git_file(path: &Path) {
    std::fs::create_dir_all(path).unwrap();
    std::fs::write(path.join(".git"), "gitdir: ../.git/worktrees/x\n").unwrap();
}

fn make_jj_dir(path: &Path) {
    std::fs::create_dir_all(path).unwrap();
    std::fs::create_dir(path.join(".jj")).unwrap();
}

fn scan(root: &Path, limits: ScanLimits) -> ScanResult {
    let cancelled = AtomicBool::new(false);
    scan_for_projects(root, limits, &cancelled, |_| {})
}

// -----------------------------------------------------------------
// The search
// -----------------------------------------------------------------

#[test]
fn finds_three_projects_at_different_depths_and_skips_a_plain_folder() {
    let tmp = tempdir();
    let root = tmp.path();
    std::fs::create_dir_all(root.join("plain")).unwrap();
    make_git_file(&root.join("a")); // depth 1
    make_git_dir(&root.join("b/c")); // depth 2
    make_jj_dir(&root.join("d/e/f")); // depth 3

    let result = scan(root, ScanLimits::default());
    assert_eq!(result.stopped, None);
    assert_eq!(
        result.projects,
        vec![
            FoundProject {
                path: root.join("a"),
                kind: VcsKind::Git
            },
            FoundProject {
                path: root.join("b/c"),
                kind: VcsKind::Git
            },
            FoundProject {
                path: root.join("d/e/f"),
                kind: VcsKind::Jujutsu
            },
        ]
    );
}

#[test]
fn never_looks_inside_a_project_nested_clone_or_submodule() {
    let tmp = tempdir();
    let root = tmp.path();
    make_git_dir(&root.join("outer"));
    make_git_dir(&root.join("outer/nested-clone"));
    make_git_file(&root.join("outer/submodule"));

    let result = scan(root, ScanLimits::default());
    assert_eq!(
        result.projects,
        vec![FoundProject {
            path: root.join("outer"),
            kind: VcsKind::Git
        }]
    );
}

#[test]
fn finds_a_linked_worktree_outside_any_project() {
    let tmp = tempdir();
    let root = tmp.path();
    make_git_file(&root.join("worktree"));

    let result = scan(root, ScanLimits::default());
    assert_eq!(
        result.projects,
        vec![FoundProject {
            path: root.join("worktree"),
            kind: VcsKind::Git
        }]
    );
}

#[test]
fn a_folder_with_both_jj_and_git_is_jujutsu() {
    let tmp = tempdir();
    let root = tmp.path();
    make_jj_dir(&root.join("plain-jj"));
    make_jj_dir(&root.join("both"));
    std::fs::create_dir(root.join("both/.git")).unwrap();

    let result = scan(root, ScanLimits::default());
    assert_eq!(
        result.projects,
        vec![
            FoundProject {
                path: root.join("both"),
                kind: VcsKind::Jujutsu
            },
            FoundProject {
                path: root.join("plain-jj"),
                kind: VcsKind::Jujutsu
            },
        ]
    );
}

#[test]
fn the_chosen_folder_itself_being_a_project_is_the_only_result() {
    let tmp = tempdir();
    let root = tmp.path();
    std::fs::create_dir(root.join(".git")).unwrap();
    std::fs::create_dir_all(root.join("would-be-ignored/.git")).unwrap();

    let result = scan(root, ScanLimits::default());
    assert_eq!(
        result.projects,
        vec![FoundProject {
            path: root.to_path_buf(),
            kind: VcsKind::Git
        }]
    );
    assert!(result.unreadable.is_empty());
    assert_eq!(result.stopped, None);
}

#[test]
fn a_project_at_depth_five_is_found_depth_six_is_not() {
    let tmp = tempdir();
    let root = tmp.path();
    // "ok", "1", "2", "3", "4" — 5 components below root, depth 5.
    make_git_dir(&root.join("ok/1/2/3/4"));
    // "deep", "1", "2", "3", "4" — 5 components, depth 5, plain —
    // then "5", one component deeper, depth 6: must never be entered.
    std::fs::create_dir_all(root.join("deep/1/2/3/4")).unwrap();
    make_git_dir(&root.join("deep/1/2/3/4/5"));

    let result = scan(root, ScanLimits::default());
    assert_eq!(
        result.projects,
        vec![FoundProject {
            path: root.join("ok/1/2/3/4"),
            kind: VcsKind::Git
        }]
    );
}

#[test]
#[cfg(unix)]
fn a_symlink_to_a_project_and_a_symlink_loop_are_never_followed() {
    let tmp = tempdir();
    let root = tmp.path();
    make_git_dir(&root.join("real-project"));
    std::os::unix::fs::symlink(root.join("real-project"), root.join("link-to-project")).unwrap();
    std::fs::create_dir(root.join("looper")).unwrap();
    std::os::unix::fs::symlink(root.join("looper"), root.join("looper/self-link")).unwrap();

    let result = scan(root, ScanLimits::default());
    assert_eq!(
        result.projects,
        vec![FoundProject {
            path: root.join("real-project"),
            kind: VcsKind::Git
        }],
        "the link and the loop must both be skipped, and the scan must still end"
    );
}

/// Created with `cmd /C mklink /J` (through `crate::process::
/// host_command`, Review 332 §1's fix — the one sanctioned direct
/// `Command::new`, so this stays outside the Windows-only code the
/// disallowed-methods guard could not see — no runtime dependency)
/// rather than `std::os::windows::fs::symlink_dir`: a junction,
/// unlike a true Windows symlink, needs no elevated privilege or
/// Developer Mode to create, which is what makes it the thing a real
/// user's folder tree can contain unprompted.
#[test]
#[cfg(windows)]
fn a_junction_to_a_project_is_never_followed() {
    let tmp = tempdir();
    let root = tmp.path();
    make_git_dir(&root.join("real-project"));
    let status = crate::process::host_command("cmd", None)
        .args([
            "/C",
            "mklink",
            "/J",
            &root.join("junction-to-project").display().to_string(),
            &root.join("real-project").display().to_string(),
        ])
        .status()
        .expect("mklink must run on Windows CI");
    assert!(status.success(), "mklink /J failed");

    let result = scan(root, ScanLimits::default());
    assert_eq!(
        result.projects,
        vec![FoundProject {
            path: root.join("real-project"),
            kind: VcsKind::Git
        }]
    );
}

#[test]
fn a_hidden_folder_holding_a_project_is_not_found() {
    let tmp = tempdir();
    let root = tmp.path();
    make_git_dir(&root.join(".cache"));

    let result = scan(root, ScanLimits::default());
    assert!(result.projects.is_empty());
}

/// `locked` is a plain folder (not itself a project — RFC-076 D2's
/// test needs to resolve `locked/.git`/`locked/.jj`, which needs
/// search permission on `locked` itself, so with none, `locked` is
/// seen as an ordinary non-project folder and gets enqueued, not
/// classified from its parent's listing alone) whose own contents,
/// including the project inside it, cannot be read into.
#[test]
#[cfg(unix)]
fn an_unreadable_folder_is_recorded_and_the_scan_goes_on() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempdir();
    let root = tmp.path();
    let locked = root.join("locked");
    std::fs::create_dir(&locked).unwrap();
    make_git_dir(&locked.join("inside"));
    make_git_dir(&root.join("findable"));
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();

    let result = scan(root, ScanLimits::default());

    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755))
        .expect("restore permission for cleanup");

    assert_eq!(
        result.projects,
        vec![FoundProject {
            path: root.join("findable"),
            kind: VcsKind::Git
        }],
        "the project inside the locked folder must not be found"
    );
    assert_eq!(result.unreadable, vec![locked]);
}

#[test]
fn folder_limit_stops_the_search_and_says_so() {
    let tmp = tempdir();
    let root = tmp.path();
    for name in ["a", "b", "c", "d"] {
        std::fs::create_dir(root.join(name)).unwrap();
    }

    let limits = ScanLimits {
        max_depth: 5,
        max_folders: 2,
        max_projects: 1_000,
    };
    let result = scan(root, limits);
    assert_eq!(result.stopped, Some(ScanStopReason::FolderLimit));
}

#[test]
fn project_limit_stops_the_search_and_says_so() {
    let tmp = tempdir();
    let root = tmp.path();
    make_git_dir(&root.join("a"));
    make_git_dir(&root.join("b"));
    make_git_dir(&root.join("c"));

    let limits = ScanLimits {
        max_depth: 5,
        max_folders: 100_000,
        max_projects: 2,
    };
    let result = scan(root, limits);
    assert_eq!(result.stopped, Some(ScanStopReason::ProjectLimit));
    assert_eq!(result.projects.len(), 2);
}

#[test]
fn cancellation_from_the_progress_callback_stops_the_search_and_keeps_what_was_found() {
    let tmp = tempdir();
    let root = tmp.path();
    make_git_dir(&root.join("a"));
    make_git_dir(&root.join("b"));
    make_git_dir(&root.join("c"));

    let cancelled = AtomicBool::new(false);
    let result = scan_for_projects(root, ScanLimits::default(), &cancelled, |found| {
        if found == 1 {
            cancelled.store(true, Ordering::Relaxed);
        }
    });

    assert_eq!(result.stopped, Some(ScanStopReason::Cancelled));
    assert_eq!(result.projects.len(), 1);
}

// -----------------------------------------------------------------
// D4: "the same folder"
// -----------------------------------------------------------------

fn filesystem_here_is_case_insensitive(dir: &Path) -> bool {
    let probe = dir.join("CaseProbe");
    std::fs::create_dir(&probe).expect("create case probe folder");
    dir.join("caseprobe").metadata().is_ok()
}

#[test]
fn same_folder_matches_dot_slash_and_a_folder_that_is_gone() {
    let tmp = tempdir();
    let root = tmp.path();
    let a = root.join("a");
    std::fs::create_dir(&a).unwrap();

    assert!(same_folder(&a, &a.join(".")), "a and a/./ must be equal");

    let gone = root.join("gone");
    let also_gone = root.join("also-gone");
    assert!(
        same_folder(&gone, &gone),
        "an identical path that cannot be resolved compares equal, as written"
    );
    assert!(
        !same_folder(&gone, &also_gone),
        "two different unresolvable paths must not compare equal"
    );
}

#[test]
#[cfg(unix)]
fn same_folder_matches_a_symlink_to_the_same_folder() {
    let tmp = tempdir();
    let root = tmp.path();
    let a = root.join("a");
    std::fs::create_dir(&a).unwrap();
    let link = root.join("link-to-a");
    std::os::unix::fs::symlink(&a, &link).unwrap();

    assert!(same_folder(&a, &link));
}

#[test]
fn same_folder_settles_case_on_a_case_insensitive_file_system() {
    let tmp = tempdir();
    let root = tmp.path();
    let a = root.join("casefold");
    std::fs::create_dir(&a).unwrap();

    if !filesystem_here_is_case_insensitive(root) {
        // Linux's usual file systems are case-sensitive; this is not
        // the platform this case is about. knotra's CI runs this same
        // test on Windows and macOS, where the file system is.
        return;
    }

    let differently_cased = root.join("CaseFold");
    assert!(
        same_folder(&a, &differently_cased),
        "canonicalize must settle case on a case-insensitive file system"
    );
}

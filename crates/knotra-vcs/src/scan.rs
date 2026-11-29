//! RFC-076 D2 — the recursive project search, and D4 — "the same folder".
//!
//! Synchronous and blocking (D2): the caller (RFC-076 stage 2, in
//! `knotra-app`) runs it off the interface thread, and can stop it early by
//! setting the `cancelled` flag it is given. It reads the file system
//! only — no process is started here, and nothing is written.

use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use crate::model::status::VcsKind;

// ---------------------------------------------------------------------------
// The shared test: is this folder a project, and which kind?
// ---------------------------------------------------------------------------

/// Is `path` a project, and which kind? The one test the search,
/// `VcsAdapter::detect_vcs_kind`, and `VcsAdapter::repo_exists` all share
/// now, so the three cannot disagree. `.jj` (a folder) wins over `.git` (a
/// folder or a file) — the same rule and order already in use.
pub fn project_kind_at(path: &Path) -> Option<VcsKind> {
    if path.join(".jj").is_dir() {
        return Some(VcsKind::Jujutsu);
    }
    if path.join(".git").exists() {
        return Some(VcsKind::Git);
    }
    None
}

// ---------------------------------------------------------------------------
// D2: the search
// ---------------------------------------------------------------------------

/// RFC-076 D2's limits. Fixed rules, not a setting (RFC-073's calm) —
/// `Default` holds the RFC's own values. Tests pass smaller ones so the
/// limit's own edge is what is under test, not a huge fixture.
#[derive(Debug, Clone, Copy)]
pub struct ScanLimits {
    pub max_depth: u32,
    pub max_folders: u64,
    pub max_projects: usize,
}

impl Default for ScanLimits {
    fn default() -> Self {
        Self {
            max_depth: 5,
            max_folders: 100_000,
            max_projects: 1_000,
        }
    }
}

/// One project the search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundProject {
    pub path: PathBuf,
    pub kind: VcsKind,
}

/// Why the search stopped before visiting everything the limits would
/// otherwise allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanStopReason {
    Cancelled,
    FolderLimit,
    ProjectLimit,
}

/// The search's full result.
#[derive(Debug, Clone, Default)]
pub struct ScanResult {
    /// Every project found, sorted by path — never depends on the order
    /// the file system lists entries.
    pub projects: Vec<FoundProject>,
    /// Every folder that could not be listed, sorted by path.
    pub unreadable: Vec<PathBuf>,
    /// `None` when the search ran to completion under the limits.
    pub stopped: Option<ScanStopReason>,
}

/// RFC-076 D2 — look for projects under `root`.
///
/// `on_progress` is called with the number of projects found so far, each
/// time one more is found, so a caller can show "Projects found: 12" while
/// this runs.
pub fn scan_for_projects(
    root: &Path,
    limits: ScanLimits,
    cancelled: &AtomicBool,
    mut on_progress: impl FnMut(usize),
) -> ScanResult {
    // D2: "The chosen folder itself is examined first. If it is a project,
    // it is the only result." The search below never runs at all in that
    // case — this also keeps "never look inside a project" true even for
    // the folder the user chose directly.
    if let Some(kind) = project_kind_at(root) {
        return ScanResult {
            projects: vec![FoundProject {
                path: root.to_path_buf(),
                kind,
            }],
            unreadable: Vec::new(),
            stopped: None,
        };
    }

    let mut projects = Vec::new();
    let mut unreadable = Vec::new();
    let mut folders_listed: u64 = 0;
    let mut stopped = None;

    // Breadth-first, each directory's children visited in a fixed (sorted
    // by name) order: `read_dir`'s own order is an OS detail, and where a
    // limit's edge falls must not depend on it.
    let mut queue: VecDeque<(PathBuf, u32)> = VecDeque::new();
    queue.push_back((root.to_path_buf(), 0));

    'search: while let Some((dir, depth)) = queue.pop_front() {
        if cancelled.load(Ordering::Relaxed) {
            stopped = Some(ScanStopReason::Cancelled);
            break 'search;
        }

        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => {
                unreadable.push(dir);
                continue;
            }
        };

        // Only real folders count: a file is not a folder, and neither a
        // symbolic link nor a Windows junction is — both carry the
        // reparse-point bit `FileType::is_symlink` reports, decided from
        // the entry's own type, never by following it.
        let mut children: Vec<(PathBuf, std::fs::DirEntry)> = entries
            .flatten()
            .filter_map(|entry| {
                let file_type = entry.file_type().ok()?;
                if !file_type.is_dir() || file_type.is_symlink() {
                    return None;
                }
                let path = entry.path();
                Some((path, entry))
            })
            .collect();
        children.sort_by(|(a, _), (b, _)| a.cmp(b));

        for (path, entry) in children {
            if cancelled.load(Ordering::Relaxed) {
                stopped = Some(ScanStopReason::Cancelled);
                break 'search;
            }

            // "Count every folder listed": every real folder found here,
            // hidden ones included — a hidden folder was still listed,
            // just not entered.
            folders_listed += 1;
            if folders_listed > limits.max_folders {
                stopped = Some(ScanStopReason::FolderLimit);
                break 'search;
            }

            if is_hidden(&entry) {
                continue;
            }

            let child_depth = depth + 1;
            match project_kind_at(&path) {
                Some(kind) => {
                    projects.push(FoundProject { path, kind });
                    on_progress(projects.len());
                    if projects.len() >= limits.max_projects {
                        stopped = Some(ScanStopReason::ProjectLimit);
                        break 'search;
                    }
                    // "Inside a project: never looked into" — no enqueue.
                }
                None if child_depth < limits.max_depth => {
                    queue.push_back((path, child_depth));
                }
                None => {
                    // At `max_depth`: examined above, never entered.
                }
            }
        }
    }

    projects.sort_by(|a, b| a.path.cmp(&b.path));
    unreadable.sort();
    ScanResult {
        projects,
        unreadable,
        stopped,
    }
}

/// "Hidden": a name starting with `.`, on every platform, and on Windows
/// also the hidden file attribute — Windows marks a folder hidden through
/// that attribute, not through its name, so both checks run there.
fn is_hidden(entry: &std::fs::DirEntry) -> bool {
    if entry.file_name().to_string_lossy().starts_with('.') {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        if let Ok(metadata) = entry.metadata() {
            if metadata.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0 {
                return true;
            }
        }
    }
    false
}

// ---------------------------------------------------------------------------
// D4: "the same folder"
// ---------------------------------------------------------------------------

/// RFC-076 D4 — do `a` and `b` name the same folder?
///
/// Resolved with `canonicalize` when both exist. That is also where case is
/// settled on a case-insensitive file system: `canonicalize` reports the
/// name actually stored in the directory, not the spelling passed in, so
/// two spellings that reach the same entry compare equal with no extra
/// folding — checked directly by this module's own tests, which run that
/// check only where the file system actually is case-insensitive. When
/// either path cannot be resolved (for example, the folder is gone), the
/// comparison falls back to the two paths exactly as written.
pub fn same_folder(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests {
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
        std::os::unix::fs::symlink(root.join("real-project"), root.join("link-to-project"))
            .unwrap();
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
}

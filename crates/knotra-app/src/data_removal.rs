//! RFC-072 stage 1 — the removal, with no interface (D3, D4, D5; R1-R4).
//!
//! No process, no shell, no catalog text (stage 2's own job once Amendment
//! A1 lands). Three things, each usable on its own:
//!
//! - [`knotra_entries`] (D3, R1): the list of knotra's own files, built
//!   fresh from disk every time, never a fixed set of names.
//! - [`plan`] (D4, R2): every refusal, as data — [`Refusal`] carries no
//!   text; stage 2 maps it to the RFC's own accepted wording.
//! - [`execute`] (D3-D5): re-checks the plan once more, closes
//!   [`crate::config::AppPaths::close_write_gate`] so nothing written
//!   during or after the removal can reappear, then removes exactly
//!   [`RemovalPlan::entries`] — never a folder's own contents wholesale.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

use knotra_vcs::model::workspace::Workspace;

use crate::config::AppPaths;

// ---------------------------------------------------------------------------
// §2 (D3, R1): the list.
// ---------------------------------------------------------------------------

/// Everything knotra writes, enumerated fresh from the real folders —
/// `config.toml`, every `*.toml` currently under `workspaces/`, every
/// `*.json` currently under `history/`, and each one's own `.tmp` sibling
/// (`crate::atomic_write::temp_sibling`), whether or not that sibling
/// actually exists right now (most of the time it does not — only an
/// interrupted write leaves one).
///
/// Never a fixed set of three names: `workspaces/*.toml` and
/// `history/*.json` are globs over whatever is really in each directory
/// at the moment this runs, which is also what makes a later rename or a
/// new per-entry file kind show up here automatically rather than needing
/// this function's own knowledge extended by hand.
///
/// A missing directory (`workspaces/`/`history/` not created yet) is read
/// as "no files there", the same as `load_workspaces`'s own contract —
/// not an error.
pub fn knotra_entries(paths: &AppPaths) -> Vec<PathBuf> {
    let mut entries = vec![paths.config_file.clone()];
    if let Some(tmp) = crate::atomic_write::temp_sibling(&paths.config_file) {
        entries.push(tmp);
    }

    for (dir, extension) in [
        (&paths.workspaces_dir, "toml"),
        (&paths.history_dir, "json"),
    ] {
        let Ok(read) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut found: Vec<PathBuf> = read
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().and_then(|e| e.to_str()) == Some(extension))
            .collect();
        found.sort();
        for file in found {
            if let Some(tmp) = crate::atomic_write::temp_sibling(&file) {
                entries.push(tmp);
            }
            entries.push(file);
        }
    }

    entries
}

// ---------------------------------------------------------------------------
// §3 (D4, R2): the plan, and every refusal.
// ---------------------------------------------------------------------------

/// Why [`plan`] refused — data only, no text. Stage 2 maps each to the
/// RFC's own accepted wording (D4's texts).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Either root (`AppPaths::knotra_roots`) fell back to the current
    /// directory — knotra cannot be certain where its own files are.
    Fallback,
    /// `OperationInterlock::is_busy()` was true.
    Busy,
    /// A link was found somewhere in the chain `plan` checked — the path
    /// of the link itself, never followed or removed.
    Link(PathBuf),
    /// A knotra folder is equal to, inside, or holds a project — a
    /// registered one (D4), or any `.git`/`.jj` folder at all, registered
    /// or not (Amendment A2). Always the knotra folder's own path, never
    /// the project's: the user is told which of *knotra's* folders is
    /// implicated, not where the conflicting project happens to live.
    Project(PathBuf),
}

/// What [`plan`] found safe to remove: the folders D2 lists in full, and
/// the files [`execute`] actually removes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovalPlan {
    pub folders: Vec<PathBuf>,
    pub entries: Vec<PathBuf>,
}

/// Walks from `path` itself up through every parent to the filesystem
/// root, returning the first path `check` answers for. Shared by the link
/// check and Amendment A2's project check — both are "does this exact
/// path, or anything above it, already have the property" questions, and
/// both must look at `path` itself first: a `.jj` *at* a knotra folder, or
/// a knotra folder that *is itself* a link, must refuse exactly as
/// certainly as one found higher up.
fn first_match_in_ancestry<T>(path: &Path, mut check: impl FnMut(&Path) -> Option<T>) -> Option<T> {
    let mut current = path;
    loop {
        if let Some(found) = check(current) {
            return Some(found);
        }
        match current.parent() {
            Some(parent) if parent != current => current = parent,
            _ => return None,
        }
    }
}

fn first_link_in_ancestry(path: &Path) -> Option<PathBuf> {
    first_match_in_ancestry(path, |p| {
        std::fs::symlink_metadata(p)
            .ok()
            .filter(std::fs::Metadata::is_symlink)
            .map(|_| p.to_path_buf())
    })
}

fn any_project_in_ancestry(path: &Path) -> bool {
    first_match_in_ancestry(path, knotra_vcs::scan::project_kind_at).is_some()
}

/// `fs::canonicalize`, falling back to `path` itself (made absolute
/// against the current directory if it was relative) when the folder is
/// gone — RFC-072 D4: "a project whose folder is gone is compared by its
/// stored path, made absolute". Every project's own `path` is already
/// documented as absolute (`knotra_vcs::model::project::Project::path`),
/// so the relative branch is a defensive fallback, not the normal case.
fn canonical_or_absolute(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir()
                .map(|cwd| cwd.join(path))
                .unwrap_or_else(|_| path.to_path_buf())
        }
    })
}

/// Whether `a` and `b` are the same folder, or one holds the other — D4's
/// "equal to, inside, or holds". `canonical_or_absolute` already resolves
/// as certainly as the filesystem allows; a prefix match on its result is
/// what "a path that cannot be compared with certainty counts as a match"
/// asks for on the uncertain side too — falling back to an uncanonicalised
/// absolute path only ever makes this comparison *more* likely to match,
/// never less, since it compares the same string knotra itself would have
/// resolved the link through had the folder existed.
fn folders_conflict(a: &Path, b: &Path) -> bool {
    a == b || a.starts_with(b) || b.starts_with(a)
}

/// Every path `plan` must run the link check and Amendment A2's project
/// check against: each knotra root, `workspaces_dir`, `history_dir`
/// (whichever root each belongs to), and every entry [`knotra_entries`]
/// found — "every entry inside the knotra folders" the handoff names.
fn checked_paths(paths: &AppPaths, entries: &[PathBuf]) -> Vec<PathBuf> {
    let mut checked: Vec<PathBuf> = paths
        .knotra_roots()
        .into_iter()
        .map(|root| root.path)
        .collect();
    checked.push(paths.workspaces_dir.clone());
    checked.push(paths.history_dir.clone());
    checked.extend(entries.iter().cloned());
    checked
}

/// Which knotra root (by its own path) a `checked_paths` entry lies under
/// — Amendment A2's refusal names the *root*, never the deeper path the
/// conflict was actually found at.
fn owning_root(paths: &AppPaths, path: &Path) -> PathBuf {
    paths
        .knotra_roots()
        .into_iter()
        .map(|root| root.path)
        .find(|root| path.starts_with(root))
        .unwrap_or_else(|| path.to_path_buf())
}

/// D4, R2: builds the removal plan, or refuses — the plan's own checks,
/// run once here and again by `execute` immediately before anything is
/// removed (RFC-072 D4: "after Remove and close is pressed... knotra
/// checks again").
///
/// `busy` is `OperationInterlock::is_busy()` — passed in rather than an
/// `&AppState`, so this module depends on nothing but `AppPaths` and
/// `Workspace`. `all_workspaces` is every workspace knotra could load
/// (`persistence::load_workspaces`'s own return, errors set aside by the
/// caller) — not only the open one, per D4.
pub fn plan(
    paths: &AppPaths,
    all_workspaces: &[Workspace],
    busy: bool,
) -> Result<RemovalPlan, Refusal> {
    let roots = paths.knotra_roots();
    if roots.iter().any(|root| root.fell_back) {
        return Err(Refusal::Fallback);
    }
    if busy {
        return Err(Refusal::Busy);
    }

    let entries = knotra_entries(paths);
    let checked = checked_paths(paths, &entries);

    for path in &checked {
        if let Some(link) = first_link_in_ancestry(path) {
            return Err(Refusal::Link(link));
        }
    }

    // D4: every project in every workspace, compared by canonical path.
    for workspace in all_workspaces {
        for project in &workspace.projects {
            let project_path = canonical_or_absolute(Path::new(&project.path));
            for root in &roots {
                let root_path = canonical_or_absolute(&root.path);
                if folders_conflict(&root_path, &project_path) {
                    return Err(Refusal::Project(root.path.clone()));
                }
            }
        }
    }

    // Amendment A2: any `.git`/`.jj` folder, registered or not, anywhere
    // from each checked path up to the filesystem root.
    for path in &checked {
        if any_project_in_ancestry(path) {
            return Err(Refusal::Project(owning_root(paths, path)));
        }
    }

    Ok(RemovalPlan {
        folders: roots.into_iter().map(|root| root.path).collect(),
        entries,
    })
}

// ---------------------------------------------------------------------------
// §4-§5 (D3, D5): the removal, and nothing written after.
// ---------------------------------------------------------------------------

/// What the removal actually did — D6's "Done"/"Partly done" are built
/// from this (stage 2's own job).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemovalOutcome {
    pub removed: Vec<PathBuf>,
    /// Anything found that was not on the plan's own list — a foreign
    /// file, or a foreign subfolder (never descended into) — plus a
    /// folder that could not be removed because one of these is still
    /// inside it.
    pub left_in_place: Vec<PathBuf>,
    pub failed: Vec<(PathBuf, io::ErrorKind)>,
}

/// Removes exactly `plan`'s own entries, then each of `workspaces_dir`,
/// `history_dir` and the knotra root folders — each only if it is truly
/// empty once its own entries are gone. One failure never stops the rest
/// (RFC-072 D3: "removing as much as possible serves the user's
/// privacy").
fn remove(paths: &AppPaths, removal_plan: &RemovalPlan) -> RemovalOutcome {
    let mut outcome = RemovalOutcome::default();
    let known: HashSet<&PathBuf> = removal_plan.entries.iter().collect();

    for entry in &removal_plan.entries {
        match std::fs::symlink_metadata(entry) {
            Ok(_) => match std::fs::remove_file(entry) {
                Ok(()) => outcome.removed.push(entry.clone()),
                Err(e) => outcome.failed.push((entry.clone(), e.kind())),
            },
            // Never existed -- most entries' own `.tmp` sibling, almost
            // always. Not reported: nothing was there to remove, left
            // alone, or fail at.
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => outcome.failed.push((entry.clone(), e.kind())),
        }
    }

    for dir in [&paths.workspaces_dir, &paths.history_dir] {
        name_foreign_entries(dir, &known, &mut outcome.left_in_place);
        remove_if_empty(dir, &mut outcome);
    }
    for root in paths.knotra_roots() {
        remove_if_empty(&root.path, &mut outcome);
    }

    outcome
}

/// Lists `dir`'s own current contents not in `known` — D3: "anything not
/// on the list stays, including any subfolder, which is not descended".
fn name_foreign_entries(dir: &Path, known: &HashSet<&PathBuf>, left_in_place: &mut Vec<PathBuf>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        if !known.contains(&path) {
            left_in_place.push(path);
        }
    }
}

/// `remove_dir` on `dir`, only if it exists. A non-empty directory
/// (`io::ErrorKind::DirectoryNotEmpty`) is not reported again here — its
/// own foreign survivor was already named by `name_foreign_entries`, and
/// the directory simply staying because of it is not a new fact.
fn remove_if_empty(dir: &Path, outcome: &mut RemovalOutcome) {
    match std::fs::symlink_metadata(dir) {
        Ok(_) => match std::fs::remove_dir(dir) {
            Ok(()) => outcome.removed.push(dir.to_path_buf()),
            Err(e) if e.kind() == io::ErrorKind::DirectoryNotEmpty => {}
            Err(e) => outcome.failed.push((dir.to_path_buf(), e.kind())),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => outcome.failed.push((dir.to_path_buf(), e.kind())),
    }
}

/// D3-D5's own order: re-run every one of [`plan`]'s checks at once,
/// immediately before anything is removed; only then close the write gate
/// ([`AppPaths::close_write_gate`]); only then remove. The gate closes
/// between the second check and the removal itself — not before it, since
/// the check's own refusal paths must still be able to report "nothing
/// touched" truthfully, and not after, since nothing must be able to write
/// into what `remove` is about to act on.
pub fn execute(
    paths: &AppPaths,
    all_workspaces: &[Workspace],
    busy: bool,
) -> Result<RemovalOutcome, Refusal> {
    let removal_plan = plan(paths, all_workspaces, busy)?;
    paths.close_write_gate();
    Ok(remove(paths, &removal_plan))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use knotra_vcs::model::operation::{OperationId, OperationKind, OperationLog, OperationResult};
    use knotra_vcs::model::project::Project;
    use std::collections::BTreeMap;

    /// RFC-076 stage 1 §4's own safety check, duplicated here rather than
    /// shared — this project's established precedent (`knotra-vcs/src/
    /// scan.rs`'s own copy) for a small guard every fixture-writing test
    /// module carries independently.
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

    fn fallback_paths(base: &Path, config_fell_back: bool, data_fell_back: bool) -> AppPaths {
        AppPaths {
            config_file: base.join("config").join("config.toml"),
            workspaces_dir: base.join("config").join("workspaces"),
            history_dir: base.join("data").join("history"),
            config_root_fell_back: config_fell_back,
            data_root_fell_back: data_fell_back,
            ..Default::default()
        }
    }

    /// The two knotra roots merged into one — macOS's own shape.
    fn equal_root_paths(base: &Path) -> AppPaths {
        let root = base.join("knotra");
        AppPaths {
            config_file: root.join("config.toml"),
            workspaces_dir: root.join("workspaces"),
            history_dir: root.join("history"),
            ..Default::default()
        }
    }

    fn log_at(seconds: i64) -> OperationLog {
        let ts = jiff::Timestamp::from_second(seconds).unwrap();
        OperationLog {
            result: OperationResult {
                operation_id: OperationId::new(),
                kind: OperationKind::Fetch,
                started_at: ts,
                finished_at: ts,
                per_project: Vec::new(),
                rollback_attempted: false,
                rollback_succeeded: None,
            },
            recovery_hints: Vec::new(),
        }
    }

    /// Writes one of each kind through the real save functions — exactly
    /// R1's own round trip — plus a left-over `.tmp` sibling of
    /// `config.toml`, simulating an interrupted write.
    fn populate_one_of_each(paths: &AppPaths) {
        crate::config::save_config(&AppConfig::default(), paths).expect("save config");
        crate::persistence::save_workspace(&Workspace::new("Main"), paths).expect("save workspace");
        crate::persistence::save_operation_log(&log_at(1), paths).expect("save log");
        let tmp = crate::atomic_write::temp_sibling(&paths.config_file).expect("temp sibling");
        std::fs::write(&tmp, "stale, left by an interrupted write").expect("seed leftover temp");
    }

    /// Every regular file under `root`, recursively, with its own bytes —
    /// `std::fs::read_dir` order is unspecified, so collecting into a
    /// `BTreeMap` (keyed by path) is what makes two snapshots comparable.
    fn snapshot_tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut out = BTreeMap::new();
        fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
            let Ok(read) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in read.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out);
                } else if let Ok(bytes) = std::fs::read(&path) {
                    out.insert(path, bytes);
                }
            }
        }
        walk(root, &mut out);
        out
    }

    /// R2's own "nothing touched": every file's bytes, before and after,
    /// identical — not merely the same *count* of files, which a removal
    /// that deleted one file and left an unrelated new one behind would
    /// still pass.
    fn assert_tree_unchanged(root: &Path, before: &BTreeMap<PathBuf, Vec<u8>>) {
        let after = snapshot_tree(root);
        assert_eq!(
            &after,
            before,
            "nothing under {} may change",
            root.display()
        );
    }

    // -----------------------------------------------------------------------
    // §7 row 1: every kind written, then removed.
    // -----------------------------------------------------------------------

    #[test]
    fn every_kind_written_then_removed_leaves_both_folders_gone() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        populate_one_of_each(&paths);

        let outcome = execute(&paths, &[], false).expect("nothing here refuses");

        assert!(outcome.failed.is_empty(), "{:?}", outcome.failed);
        assert!(
            outcome.left_in_place.is_empty(),
            "{:?}",
            outcome.left_in_place
        );
        // 4 files (config.toml, its own leftover .tmp, the workspace
        // toml, the history json) + 4 folders (workspaces/, history/,
        // and each of the two knotra roots).
        assert_eq!(outcome.removed.len(), 8, "{:?}", outcome.removed);

        let config_root = paths.config_file.parent().unwrap();
        let data_root = paths.history_dir.parent().unwrap();
        assert!(!config_root.exists(), "{}", config_root.display());
        assert!(!data_root.exists(), "{}", data_root.display());
    }

    // -----------------------------------------------------------------------
    // §7 row 2: the config and data roots equal.
    // -----------------------------------------------------------------------

    #[test]
    fn equal_roots_are_listed_once_and_all_removed() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = equal_root_paths(tmp.path());
        populate_one_of_each(&paths);

        let removal_plan = plan(&paths, &[], false).expect("nothing here refuses");
        assert_eq!(removal_plan.folders.len(), 1, "{:?}", removal_plan.folders);

        let outcome = execute(&paths, &[], false).expect("nothing here refuses");
        assert!(outcome.failed.is_empty(), "{:?}", outcome.failed);
        assert!(
            outcome.left_in_place.is_empty(),
            "{:?}",
            outcome.left_in_place
        );
        let root = paths.config_file.parent().unwrap();
        assert!(!root.exists(), "{}", root.display());
    }

    // -----------------------------------------------------------------------
    // §7 row 3: fallback, on each root.
    // -----------------------------------------------------------------------

    #[test]
    fn config_root_fallback_refuses_and_touches_nothing() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = fallback_paths(tmp.path(), true, false);
        populate_one_of_each(&paths);
        let before = snapshot_tree(tmp.path());

        assert_eq!(plan(&paths, &[], false), Err(Refusal::Fallback));
        assert!(execute(&paths, &[], false).is_err());
        assert_tree_unchanged(tmp.path(), &before);
    }

    #[test]
    fn data_root_fallback_refuses_and_touches_nothing() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = fallback_paths(tmp.path(), false, true);
        populate_one_of_each(&paths);
        let before = snapshot_tree(tmp.path());

        assert_eq!(plan(&paths, &[], false), Err(Refusal::Fallback));
        assert_tree_unchanged(tmp.path(), &before);
    }

    // -----------------------------------------------------------------------
    // §7 row 4: a link at each of the knotra folder, workspaces/,
    // history/, config.toml, and a parent.
    // -----------------------------------------------------------------------

    #[cfg(unix)]
    mod links {
        use super::*;

        fn linked_elsewhere(tmp: &Path, name: &str) -> PathBuf {
            let target = tmp.join(format!("real-{name}"));
            std::fs::create_dir_all(&target).expect("create link target");
            target
        }

        #[test]
        fn link_at_the_knotra_folder_refuses_naming_the_link() {
            let tmp = tempfile::tempdir().expect("tempdir");
            assert_safe_root(tmp.path());
            let base = tmp.path().join("base");
            std::fs::create_dir_all(&base).expect("create base");
            let knotra_dir = base.join("knotra");
            let target = linked_elsewhere(tmp.path(), "config");
            std::os::unix::fs::symlink(&target, &knotra_dir).expect("link knotra dir");

            let paths = AppPaths {
                config_file: knotra_dir.join("config.toml"),
                workspaces_dir: knotra_dir.join("workspaces"),
                history_dir: base.join("data-knotra").join("history"),
                ..Default::default()
            };
            let before = snapshot_tree(tmp.path());

            match plan(&paths, &[], false) {
                Err(Refusal::Link(link)) => assert_eq!(link, knotra_dir),
                other => panic!("expected Refusal::Link, got {other:?}"),
            }
            assert_tree_unchanged(tmp.path(), &before);
        }

        #[test]
        fn link_at_workspaces_dir_refuses_naming_the_link() {
            let tmp = tempfile::tempdir().expect("tempdir");
            assert_safe_root(tmp.path());
            let paths = AppPaths::under(tmp.path().to_path_buf());
            std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
            let target = linked_elsewhere(tmp.path(), "workspaces");
            std::os::unix::fs::symlink(&target, &paths.workspaces_dir)
                .expect("link workspaces dir");
            let before = snapshot_tree(tmp.path());

            match plan(&paths, &[], false) {
                Err(Refusal::Link(link)) => assert_eq!(link, paths.workspaces_dir),
                other => panic!("expected Refusal::Link, got {other:?}"),
            }
            assert_tree_unchanged(tmp.path(), &before);
        }

        #[test]
        fn link_at_history_dir_refuses_naming_the_link() {
            let tmp = tempfile::tempdir().expect("tempdir");
            assert_safe_root(tmp.path());
            let paths = AppPaths::under(tmp.path().to_path_buf());
            std::fs::create_dir_all(paths.history_dir.parent().unwrap()).expect("data dir");
            let target = linked_elsewhere(tmp.path(), "history");
            std::os::unix::fs::symlink(&target, &paths.history_dir).expect("link history dir");
            let before = snapshot_tree(tmp.path());

            match plan(&paths, &[], false) {
                Err(Refusal::Link(link)) => assert_eq!(link, paths.history_dir),
                other => panic!("expected Refusal::Link, got {other:?}"),
            }
            assert_tree_unchanged(tmp.path(), &before);
        }

        #[test]
        fn link_at_config_file_refuses_naming_the_link() {
            let tmp = tempfile::tempdir().expect("tempdir");
            assert_safe_root(tmp.path());
            let paths = AppPaths::under(tmp.path().to_path_buf());
            std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
            let real = tmp.path().join("real-config.toml");
            std::fs::write(&real, "theme = \"dark\"\n").expect("seed real config");
            std::os::unix::fs::symlink(&real, &paths.config_file).expect("link config file");
            let before = snapshot_tree(tmp.path());

            match plan(&paths, &[], false) {
                Err(Refusal::Link(link)) => assert_eq!(link, paths.config_file),
                other => panic!("expected Refusal::Link, got {other:?}"),
            }
            assert_tree_unchanged(tmp.path(), &before);
        }

        /// `~/.config` itself may be a link to a dotfiles folder (RFC-072's
        /// own motivating example) — a parent several levels above any of
        /// knotra's own named paths.
        #[test]
        fn link_at_a_parent_above_the_knotra_folder_refuses_naming_the_link() {
            let tmp = tempfile::tempdir().expect("tempdir");
            assert_safe_root(tmp.path());
            let real_config_parent = tmp.path().join("real-dotfiles");
            std::fs::create_dir_all(&real_config_parent).expect("create real dotfiles dir");
            let linked_config_parent = tmp.path().join("config-link");
            std::os::unix::fs::symlink(&real_config_parent, &linked_config_parent)
                .expect("link the parent itself");

            let paths = AppPaths {
                config_file: linked_config_parent.join("knotra").join("config.toml"),
                workspaces_dir: linked_config_parent.join("knotra").join("workspaces"),
                history_dir: tmp.path().join("data").join("knotra").join("history"),
                ..Default::default()
            };
            let before = snapshot_tree(tmp.path());

            match plan(&paths, &[], false) {
                Err(Refusal::Link(link)) => assert_eq!(link, linked_config_parent),
                other => panic!("expected Refusal::Link, got {other:?}"),
            }
            assert_tree_unchanged(tmp.path(), &before);
        }
    }

    // -----------------------------------------------------------------------
    // §7 rows 5-6: projects (D4).
    // -----------------------------------------------------------------------

    #[test]
    fn a_project_holding_the_knotra_folder_in_another_workspace_refuses() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let config_root = tmp.path().join("cfg");
        let paths = AppPaths {
            config_file: config_root.join("knotra").join("config.toml"),
            workspaces_dir: config_root.join("knotra").join("workspaces"),
            history_dir: tmp.path().join("data").join("knotra").join("history"),
            ..Default::default()
        };
        populate_one_of_each(&paths);

        // The project is the knotra folder's own parent -- "holds" the
        // knotra folder, in a *different* workspace from the one normally
        // open (D4: "every project in every workspace, not only the open
        // one" -- nothing here ever marks one workspace "the open one" at
        // all, so a second, unrelated workspace is enough to prove this).
        let other_workspace = Workspace {
            projects: vec![Project::new("dotfiles", config_root.display().to_string())],
            ..Workspace::new("Other")
        };
        let before = snapshot_tree(tmp.path());

        match plan(&paths, &[other_workspace], false) {
            Err(Refusal::Project(folder)) => {
                assert_eq!(folder, paths.config_file.parent().unwrap())
            }
            other => panic!("expected Refusal::Project, got {other:?}"),
        }
        assert_tree_unchanged(tmp.path(), &before);
    }

    #[test]
    fn a_gone_projects_stored_path_under_a_knotra_folder_refuses() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        populate_one_of_each(&paths);

        let knotra_folder = paths.config_file.parent().unwrap().to_path_buf();
        // Never created on disk -- "gone", per the test's own name --
        // compared by its *stored* path, made absolute, since
        // `canonicalize` has nothing to resolve.
        let gone_project_path = knotra_folder.join("inside-but-never-created");
        let workspace = Workspace {
            projects: vec![Project::new(
                "gone",
                gone_project_path.display().to_string(),
            )],
            ..Workspace::new("Main")
        };

        match plan(&paths, &[workspace], false) {
            Err(Refusal::Project(folder)) => assert_eq!(folder, knotra_folder),
            other => panic!("expected Refusal::Project, got {other:?}"),
        }
    }

    // -----------------------------------------------------------------------
    // §7 row 7: busy, at the plan and at the second check.
    // -----------------------------------------------------------------------

    #[test]
    fn busy_at_the_plan_refuses_and_touches_nothing() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        populate_one_of_each(&paths);
        let before = snapshot_tree(tmp.path());

        assert_eq!(plan(&paths, &[], true), Err(Refusal::Busy));
        assert!(execute(&paths, &[], true).is_err());
        assert_tree_unchanged(tmp.path(), &before);
    }

    /// RFC-072 D4: "an operation started [after the confirmation]" -- the
    /// first assessment (as `plan` alone, imagining the dialog already
    /// open) is not busy, but `execute`'s own re-check is -- the one
    /// `execute` actually runs before removing anything, so nothing here
    /// needs two separate `AppPaths`/fixtures to prove: the same call,
    /// with `busy` now true, stands for "started in the meantime".
    #[test]
    fn busy_only_at_the_second_check_refuses_and_touches_nothing() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        populate_one_of_each(&paths);
        let before = snapshot_tree(tmp.path());

        assert!(
            plan(&paths, &[], false).is_ok(),
            "not busy at the first assessment"
        );
        assert_eq!(execute(&paths, &[], true), Err(Refusal::Busy));
        assert_tree_unchanged(tmp.path(), &before);
    }

    // -----------------------------------------------------------------------
    // §7 row 8: a foreign file, and a foreign subfolder.
    // -----------------------------------------------------------------------

    #[test]
    fn a_foreign_file_and_a_foreign_subfolder_both_survive_named() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        populate_one_of_each(&paths);

        let foreign_file = paths.workspaces_dir.join("not-ours.txt");
        std::fs::write(&foreign_file, "a user's own file").expect("seed foreign file");
        let foreign_subfolder = paths.history_dir.join("not-ours-either");
        std::fs::create_dir_all(foreign_subfolder.join("deeper")).expect("seed foreign subfolder");
        let inside_foreign_subfolder = foreign_subfolder.join("deeper").join("kept.txt");
        std::fs::write(&inside_foreign_subfolder, "never descended into")
            .expect("seed file inside the foreign subfolder");

        let outcome = execute(&paths, &[], false).expect("nothing here refuses");

        assert!(outcome.left_in_place.contains(&foreign_file));
        assert!(outcome.left_in_place.contains(&foreign_subfolder));
        assert!(
            !outcome
                .left_in_place
                .iter()
                .any(|p| p == &foreign_subfolder.join("deeper")),
            "never descended into the foreign subfolder: {:?}",
            outcome.left_in_place
        );
        assert!(foreign_file.exists());
        assert!(inside_foreign_subfolder.exists());
        // The folders holding a survivor stay, for the same reason.
        assert!(paths.workspaces_dir.exists());
        assert!(paths.history_dir.exists());
    }

    // -----------------------------------------------------------------------
    // §7 row 9 (Unix: a read-only folder): a file that cannot be removed.
    // -----------------------------------------------------------------------

    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_removed_is_named_failed_and_the_rest_still_removed() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        populate_one_of_each(&paths);

        // A directory with no write permission refuses to let any of its
        // own entries be removed, regardless of their own permissions.
        std::fs::set_permissions(
            &paths.workspaces_dir,
            std::fs::Permissions::from_mode(0o500),
        )
        .expect("lock down workspaces dir");

        let outcome = execute(&paths, &[], false).expect("nothing here refuses");

        std::fs::set_permissions(
            &paths.workspaces_dir,
            std::fs::Permissions::from_mode(0o700),
        )
        .expect("restore permission for cleanup");

        assert!(
            !outcome.failed.is_empty(),
            "the locked workspace file must fail to remove"
        );
        assert!(
            outcome
                .failed
                .iter()
                .any(|(p, _)| p.parent() == Some(paths.workspaces_dir.as_path())),
            "{:?}",
            outcome.failed
        );
        // config.toml and the history log, outside the locked directory,
        // are removed regardless -- one failure does not stop the rest.
        assert!(!paths.config_file.exists());
        assert!(!paths.history_dir.exists());
    }

    // -----------------------------------------------------------------------
    // Amendment A2 (commit 3): any `.git`/`.jj` folder, registered or not.
    // -----------------------------------------------------------------------

    #[test]
    fn a_dotgit_above_the_knotra_folders_refuses() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let home = tmp.path().join("home");
        std::fs::create_dir_all(home.join(".git")).expect("create .git marker");
        let paths = AppPaths {
            config_file: home.join(".config").join("knotra").join("config.toml"),
            workspaces_dir: home.join(".config").join("knotra").join("workspaces"),
            history_dir: home
                .join(".local")
                .join("share")
                .join("knotra")
                .join("history"),
            ..Default::default()
        };
        populate_one_of_each(&paths);
        let before = snapshot_tree(tmp.path());

        match plan(&paths, &[], false) {
            Err(Refusal::Project(folder)) => {
                assert_eq!(folder, paths.config_file.parent().unwrap())
            }
            other => panic!("expected Refusal::Project, got {other:?}"),
        }
        assert_tree_unchanged(tmp.path(), &before);
    }

    #[test]
    fn a_dotjj_inside_a_knotra_folder_refuses() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        populate_one_of_each(&paths);
        let knotra_folder = paths.config_file.parent().unwrap().to_path_buf();
        std::fs::create_dir(knotra_folder.join(".jj")).expect("create .jj marker");
        let before = snapshot_tree(tmp.path());

        match plan(&paths, &[], false) {
            Err(Refusal::Project(folder)) => assert_eq!(folder, knotra_folder),
            other => panic!("expected Refusal::Project, got {other:?}"),
        }
        assert_tree_unchanged(tmp.path(), &before);
    }

    /// Amendment A2's own motivating gap: a workspace file knotra cannot
    /// read carries projects nothing here can see — but the ancestor walk
    /// never depended on parsed workspace data at all, so it refuses
    /// anyway. `all_workspaces` is deliberately `&[]` here, simulating
    /// exactly what a real caller would have after `load_workspaces`
    /// returned an error for this one file.
    #[test]
    fn an_unregistered_repository_holding_the_knotra_folder_refuses_even_with_no_workspaces_loaded()
    {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let home = tmp.path().join("home");
        std::fs::create_dir_all(home.join(".git")).expect("create .git marker");
        let paths = AppPaths {
            config_file: home.join(".config").join("knotra").join("config.toml"),
            workspaces_dir: home.join(".config").join("knotra").join("workspaces"),
            history_dir: home
                .join(".local")
                .join("share")
                .join("knotra")
                .join("history"),
            ..Default::default()
        };
        populate_one_of_each(&paths);
        // A workspace file knotra cannot read: unparsable, so
        // `load_workspaces` would report it as an error and return no
        // projects for it at all -- modelled here by passing `&[]`.
        std::fs::write(
            paths.workspaces_dir.join("broken.toml"),
            "this is not valid toml {{{",
        )
        .expect("seed an unreadable workspace file");

        assert_eq!(
            plan(&paths, &[], false),
            Err(Refusal::Project(
                paths.config_file.parent().unwrap().to_path_buf()
            ))
        );
    }
}

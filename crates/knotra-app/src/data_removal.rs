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
    let mut entries: HashSet<PathBuf> = HashSet::new();
    entries.insert(paths.config_file.clone());
    if let Some(tmp) = crate::atomic_write::temp_sibling(&paths.config_file) {
        entries.insert(tmp);
    }

    for (dir, extension) in [
        (&paths.workspaces_dir, "toml"),
        (&paths.history_dir, "json"),
    ] {
        let Ok(read) = std::fs::read_dir(dir) else {
            continue;
        };
        for path in read.flatten().map(|entry| entry.path()) {
            match path.extension().and_then(|e| e.to_str()) {
                Some(ext) if ext == extension => {
                    if let Some(tmp) = crate::atomic_write::temp_sibling(&path) {
                        entries.insert(tmp);
                    }
                    entries.insert(path);
                }
                // Review 340 F5: an orphan temp -- a crash during the
                // very first save of some name leaves `<name>.<ext>.tmp`
                // with no `<name>.<ext>` beside it, so the branch above
                // never finds it (nothing of the right extension to
                // compute its sibling *from*). Recognised the same way
                // `write` itself would have named it, never by string
                // surgery of its own: strip the `.tmp` suffix, and keep
                // it only if recomputing `temp_sibling` on what's left
                // gives this exact path back, with the right extension
                // underneath.
                Some("tmp") if is_orphan_temp_of_this_kind(&path, extension) => {
                    entries.insert(path);
                }
                _ => {}
            }
        }
    }

    let mut entries: Vec<PathBuf> = entries.into_iter().collect();
    entries.sort();
    entries
}

fn is_orphan_temp_of_this_kind(path: &Path, extension: &str) -> bool {
    let Some(stem) = strip_tmp_suffix(path) else {
        return false;
    };
    if stem.extension().and_then(|e| e.to_str()) != Some(extension) {
        return false;
    }
    crate::atomic_write::temp_sibling(&stem).as_deref() == Some(path)
}

fn strip_tmp_suffix(path: &Path) -> Option<PathBuf> {
    let file_name = path.file_name()?.to_str()?;
    let stripped = file_name.strip_suffix(".tmp")?;
    Some(path.with_file_name(stripped))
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

/// Amendment A3: whether `path` *itself* is a link — never its parents.
/// The link check now covers only a knotra folder and what is below it
/// ([`checked_paths`]'s own list), so there is no ancestry left to walk;
/// a link above is RFC-072's own business only once something real (a
/// project) is found through it, which the project checks below decide.
fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_symlink())
}

fn any_project_in_ancestry(path: &Path) -> bool {
    first_match_in_ancestry(path, knotra_vcs::scan::project_kind_at).is_some()
}

/// Review 340 F2: one form of path on every platform, even when `path`
/// itself does not exist. `fs::canonicalize` needs a real path — a gone
/// path has nothing for it to resolve — but the two sides of
/// [`folders_conflict`] must still end up in the *same* form to compare
/// correctly, on every platform: on Windows, `fs::canonicalize` returns
/// the extended-length `\\?\C:\…` form, which a merely-absolute, never-
/// canonicalised fallback (this function's own first version) would
/// never match against. So this canonicalises the **nearest existing
/// ancestor** of `path` (walking up until something is actually there —
/// at worst the filesystem root, which always exists) and joins the rest
/// of `path`'s own components back on unchanged. A path that exists in
/// full canonicalises exactly as `fs::canonicalize` alone would; a path
/// that does not exist at all gets its existing parent's real form, with
/// its own never-created tail appended — the same prefix
/// `canonical_or_absolute` of the *parent itself* would produce, which is
/// exactly what `folders_conflict`'s `starts_with` needs to be able to
/// match it.
fn canonical_or_absolute(path: &Path) -> PathBuf {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };

    let mut existing: &Path = &absolute;
    let mut tail: Vec<&std::ffi::OsStr> = Vec::new();
    while !existing.exists() {
        tail.push(existing.file_name().unwrap_or_default());
        match existing.parent() {
            Some(parent) => existing = parent,
            None => break,
        }
    }

    let mut resolved = std::fs::canonicalize(existing).unwrap_or_else(|_| existing.to_path_buf());
    for component in tail.into_iter().rev() {
        resolved.push(component);
    }
    resolved
}

/// Whether `a` and `b` are the same folder, or one holds the other — D4's
/// "equal to, inside, or holds". Both sides are already
/// `canonical_or_absolute`'s own result, so a prefix match on them is as
/// certain as the filesystem allows on every platform — including a gone
/// path, whose existing ancestor is canonicalised the same way the other
/// side's own folder is.
fn folders_conflict(a: &Path, b: &Path) -> bool {
    a == b || a.starts_with(b) || b.starts_with(a)
}

/// Amendment A3: every path the link check runs against — each knotra
/// root, `workspaces_dir`, `history_dir`, and every entry
/// [`knotra_entries`] found — "a knotra folder and what is below it", and
/// no further up. The project checks no longer use this list: they run
/// once per root instead, on that root's own real place (see `plan`).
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

    // Amendment A3: the link check covers a knotra folder and what is
    // below it -- each checked path's own `symlink_metadata`, never a
    // parent above it. Ordinary systems put a link above a real folder
    // without it meaning anything about what knotra itself owns there
    // (macOS's `/var` -> `/private/var`; Fedora's atomic desktops'
    // `/home` -> `/var/home`) -- Review 340 measured 13 of 18 of this
    // module's own tests failing under exactly that shape before this
    // fix.
    for path in &checked {
        if is_link(path) {
            return Err(Refusal::Link(path.clone()));
        }
    }

    // D4 + Amendment A2, under A3: the project checks run on each
    // knotra root's own *real* place, resolved once here -- a link
    // above a knotra folder no longer refuses by itself (the check
    // above no longer walks that far), but the repository it may lead
    // to still does, found by canonicalising the root the same way a
    // gone project's own stored path already is. A2's own walk also
    // checks the root's as-written path, alongside the canonical one,
    // rather than canonical alone.
    for root in &roots {
        let canonical = canonical_or_absolute(&root.path);

        for workspace in all_workspaces {
            for project in &workspace.projects {
                let project_path = canonical_or_absolute(Path::new(&project.path));
                if folders_conflict(&canonical, &project_path) {
                    return Err(Refusal::Project(root.path.clone()));
                }
            }
        }

        if any_project_in_ancestry(&canonical) || any_project_in_ancestry(&root.path) {
            return Err(Refusal::Project(root.path.clone()));
        }
    }

    // Review 341 §2: Amendment A2 refuses for a repository *inside* a
    // knotra folder too, not only above one -- A3's own rewrite kept the
    // "above" half (the loop over `roots` above) but dropped this half
    // when it moved the project checks off the flattened `checked_paths`
    // list. `workspaces_dir` and `history_dir` are the two folders below
    // a root whose own files the removal actually deletes; checked
    // directly here, not by another ancestry walk -- a project further
    // inside one of their own subfolders needs no check, since the
    // removal never enters a foreign subfolder at all (D3).
    for dir in [&paths.workspaces_dir, &paths.history_dir] {
        if knotra_vcs::scan::project_kind_at(dir).is_some() {
            let owning_root = dir.parent().unwrap_or(dir).to_path_buf();
            return Err(Refusal::Project(owning_root));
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
            // Review 340 F4: only a regular file goes by `remove_file` —
            // `is_file()` on `symlink_metadata`'s own result is already
            // `false` for a symlink (even one pointing at a real file)
            // and for a directory, so neither needs its own separate
            // check. Anything else found at an entry's own path (a
            // folder, or a link appearing there after the plan's own
            // check already ran) is left exactly as it is: neither
            // followed, nor removed, nor counted as a failure, since
            // nothing here actually went wrong.
            Ok(meta) if meta.is_file() => match std::fs::remove_file(entry) {
                Ok(()) => outcome.removed.push(entry.clone()),
                Err(e) => outcome.failed.push((entry.clone(), e.kind())),
            },
            Ok(_) => outcome.left_in_place.push(entry.clone()),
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

    // Review 340 F3: a foreign entry directly inside a knotra root (not
    // only inside `workspaces/`/`history/`) is named too — `workspaces/`
    // and `history/` themselves are each root's own legitimate children,
    // reported their own way above, so they join `known` here rather than
    // being named a second time as if they were foreign.
    let mut root_known = known.clone();
    root_known.insert(&paths.workspaces_dir);
    root_known.insert(&paths.history_dir);
    for root in paths.knotra_roots() {
        name_foreign_entries(&root.path, &root_known, &mut outcome.left_in_place);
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
        AppPaths::for_test_with_fallback(
            base.join("config").join("config.toml"),
            base.join("config").join("workspaces"),
            base.join("data").join("history"),
            config_fell_back,
            data_fell_back,
        )
    }

    /// The two knotra roots merged into one — macOS's own shape.
    fn equal_root_paths(base: &Path) -> AppPaths {
        let root = base.join("knotra");
        AppPaths::for_test(
            root.join("config.toml"),
            root.join("workspaces"),
            root.join("history"),
        )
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

            let paths = AppPaths::for_test(
                knotra_dir.join("config.toml"),
                knotra_dir.join("workspaces"),
                base.join("data-knotra").join("history"),
            );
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

        // Amendment A3 (replaces the rule the removed test
        // `link_at_a_parent_above_the_knotra_folder_refuses_naming_the_link`
        // asserted, not merely a fix to it): a link *above* a knotra
        // folder — `~/.config` itself being a link to a dotfiles folder,
        // RFC-072's own motivating example — no longer refuses by
        // itself. Ordinary systems have one there (macOS's `/var`,
        // Fedora atomic desktops' `/home`); the folder is resolved to
        // where it really is, and it is *that* place's own status, not
        // the link above it, that decides.

        /// §2 row 2 (A3): a parent link to an ordinary folder — the plan
        /// succeeds, and the removal actually removes knotra's files
        /// through it.
        #[test]
        fn link_at_a_parent_above_an_ordinary_knotra_folder_does_not_refuse() {
            let tmp = tempfile::tempdir().expect("tempdir");
            assert_safe_root(tmp.path());
            let real_config_parent = tmp.path().join("real-dotfiles");
            std::fs::create_dir_all(&real_config_parent).expect("create real dotfiles dir");
            let linked_config_parent = tmp.path().join("config-link");
            std::os::unix::fs::symlink(&real_config_parent, &linked_config_parent)
                .expect("link the parent itself");

            let paths = AppPaths::for_test(
                linked_config_parent.join("knotra").join("config.toml"),
                linked_config_parent.join("knotra").join("workspaces"),
                tmp.path().join("data").join("knotra").join("history"),
            );
            populate_one_of_each(&paths);

            let outcome = execute(&paths, &[], false).expect("an ordinary folder never refuses");

            assert!(!paths.config_file.exists());
            assert!(!real_config_parent.join("knotra").exists());
            assert!(outcome.failed.is_empty(), "{:?}", outcome.failed);
        }

        /// §2 row 3 (A3): a parent link into a folder inside a repository
        /// whose `.git` sits above the link's own target — still
        /// refuses, by Amendment A2's own walk, now run on the folder's
        /// canonical (fully resolved) place. Named by the knotra folder
        /// itself, as written, not by the link or the repository.
        #[test]
        fn link_at_a_parent_above_a_knotra_folder_inside_a_repository_refuses_naming_the_knotra_folder()
         {
            let tmp = tempfile::tempdir().expect("tempdir");
            assert_safe_root(tmp.path());
            let repo = tmp.path().join("repo");
            std::fs::create_dir_all(repo.join(".git")).expect("create .git marker");
            let real_config_parent = repo.join("sub").join("real-dotfiles");
            std::fs::create_dir_all(&real_config_parent).expect("create real dotfiles dir");
            let linked_config_parent = tmp.path().join("config-link");
            std::os::unix::fs::symlink(&real_config_parent, &linked_config_parent)
                .expect("link the parent itself");

            let paths = AppPaths::for_test(
                linked_config_parent.join("knotra").join("config.toml"),
                linked_config_parent.join("knotra").join("workspaces"),
                tmp.path().join("data").join("knotra").join("history"),
            );
            let before = snapshot_tree(tmp.path());

            match plan(&paths, &[], false) {
                Err(Refusal::Project(folder)) => {
                    assert_eq!(folder, paths.config_file.parent().unwrap())
                }
                other => panic!("expected Refusal::Project, got {other:?}"),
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
        let paths = AppPaths::for_test(
            config_root.join("knotra").join("config.toml"),
            config_root.join("knotra").join("workspaces"),
            tmp.path().join("data").join("knotra").join("history"),
        );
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
    // Review 340 F3: a foreign entry directly inside a knotra folder (not
    // only inside workspaces/ or history/) is named too.
    // -----------------------------------------------------------------------

    #[test]
    fn a_foreign_file_directly_in_a_knotra_folder_survives_named_with_distinct_roots() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        populate_one_of_each(&paths);

        let config_root = paths.config_file.parent().unwrap().to_path_buf();
        let data_root = paths.history_dir.parent().unwrap().to_path_buf();
        let foreign_in_config_root = config_root.join("notes.txt");
        std::fs::write(&foreign_in_config_root, "a user's own file")
            .expect("seed foreign file in the config root");
        let foreign_in_data_root = data_root.join("notes.txt");
        std::fs::write(&foreign_in_data_root, "a user's own file")
            .expect("seed foreign file in the data root");

        let outcome = execute(&paths, &[], false).expect("nothing here refuses");

        assert!(outcome.left_in_place.contains(&foreign_in_config_root));
        assert!(outcome.left_in_place.contains(&foreign_in_data_root));
        assert!(foreign_in_config_root.exists());
        assert!(foreign_in_data_root.exists());
        // Neither root is itself reported as foreign, nor removed, since
        // each still holds a survivor.
        assert!(config_root.exists());
        assert!(data_root.exists());
        assert!(
            !outcome.left_in_place.contains(&config_root),
            "{:?}",
            outcome.left_in_place
        );
        assert!(
            !outcome.left_in_place.contains(&data_root),
            "{:?}",
            outcome.left_in_place
        );
    }

    #[test]
    fn a_foreign_file_directly_in_the_merged_knotra_folder_survives_named() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = equal_root_paths(tmp.path());
        populate_one_of_each(&paths);

        let root = paths.config_file.parent().unwrap().to_path_buf();
        let foreign = root.join("notes.txt");
        std::fs::write(&foreign, "a user's own file").expect("seed foreign file");

        let outcome = execute(&paths, &[], false).expect("nothing here refuses");

        assert!(outcome.left_in_place.contains(&foreign));
        assert!(foreign.exists());
        assert!(root.exists());
    }

    // -----------------------------------------------------------------------
    // Review 340 F4: only a regular file is removed -- anything else at
    // an entry's own path stays, named, not failed.
    // -----------------------------------------------------------------------

    #[test]
    fn a_folder_named_like_a_workspace_file_stays_named_and_the_rest_is_removed() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        populate_one_of_each(&paths);

        let folder_shaped_like_a_workspace_file = paths.workspaces_dir.join("x.toml");
        std::fs::create_dir(&folder_shaped_like_a_workspace_file)
            .expect("seed a folder named like a workspace file");

        let outcome = execute(&paths, &[], false).expect("nothing here refuses");

        assert!(
            outcome
                .left_in_place
                .contains(&folder_shaped_like_a_workspace_file)
        );
        assert!(
            !outcome
                .failed
                .iter()
                .any(|(p, _)| p == &folder_shaped_like_a_workspace_file),
            "{:?}",
            outcome.failed
        );
        assert!(folder_shaped_like_a_workspace_file.exists());
        // config.toml and the real workspace file, outside this folder,
        // are removed regardless.
        assert!(!paths.config_file.exists());
        assert!(outcome.failed.is_empty(), "{:?}", outcome.failed);
    }

    // -----------------------------------------------------------------------
    // Review 340 F5: an orphan temp file is knotra's own.
    // -----------------------------------------------------------------------

    #[test]
    fn an_orphan_temp_file_in_each_folder_is_knotras_own_and_is_removed() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        std::fs::create_dir_all(&paths.workspaces_dir).expect("create workspaces dir");
        std::fs::create_dir_all(&paths.history_dir).expect("create history dir");
        // No `never-existed.toml`/`.json` beside either -- a crash during
        // the very first save of some name, before the rename that would
        // have produced it.
        let orphan_workspace_tmp = paths.workspaces_dir.join("never-existed.toml.tmp");
        std::fs::write(&orphan_workspace_tmp, "orphan").expect("seed orphan workspace temp");
        let orphan_history_tmp = paths.history_dir.join("never-existed.json.tmp");
        std::fs::write(&orphan_history_tmp, "orphan").expect("seed orphan history temp");

        let entries = knotra_entries(&paths);
        assert!(entries.contains(&orphan_workspace_tmp), "{entries:?}");
        assert!(entries.contains(&orphan_history_tmp), "{entries:?}");

        let outcome = execute(&paths, &[], false).expect("nothing here refuses");

        assert!(outcome.removed.contains(&orphan_workspace_tmp));
        assert!(outcome.removed.contains(&orphan_history_tmp));
        assert!(!orphan_workspace_tmp.exists());
        assert!(!orphan_history_tmp.exists());
    }

    // -----------------------------------------------------------------------
    // §7 row 9 (Unix: a read-only folder): a file that cannot be removed.
    // -----------------------------------------------------------------------

    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_removed_is_named_failed_and_the_rest_still_removed() {
        use std::os::unix::fs::PermissionsExt;

        // Review 340 F9: restores the locked-down directory's permissions
        // in a drop guard, not only after a successful run — a panic
        // between locking it down and the manual restore this test used
        // to have would otherwise leave a folder nothing later (not even
        // this very test's own next run) could delete.
        struct RestorePermissionsOnDrop {
            path: PathBuf,
            mode: u32,
        }
        impl Drop for RestorePermissionsOnDrop {
            fn drop(&mut self) {
                let _ = std::fs::set_permissions(
                    &self.path,
                    std::fs::Permissions::from_mode(self.mode),
                );
            }
        }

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
        let _restore = RestorePermissionsOnDrop {
            path: paths.workspaces_dir.clone(),
            mode: 0o700,
        };

        let outcome = execute(&paths, &[], false).expect("nothing here refuses");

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
        let paths = AppPaths::for_test(
            home.join(".config").join("knotra").join("config.toml"),
            home.join(".config").join("knotra").join("workspaces"),
            home.join(".local")
                .join("share")
                .join("knotra")
                .join("history"),
        );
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

    // -----------------------------------------------------------------------
    // Review 341 §2: Amendment A2 inside the knotra folders again -- a
    // repository in `workspaces/` or `history/`, which A3's own rewrite
    // stopped checking.
    // -----------------------------------------------------------------------

    #[test]
    fn a_dotgit_inside_workspaces_refuses_naming_the_config_root() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        populate_one_of_each(&paths);
        std::fs::create_dir(paths.workspaces_dir.join(".git")).expect("create .git marker");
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
    fn a_dotjj_inside_history_with_distinct_roots_refuses_naming_the_data_root() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        populate_one_of_each(&paths);
        std::fs::create_dir(paths.history_dir.join(".jj")).expect("create .jj marker");
        let before = snapshot_tree(tmp.path());

        match plan(&paths, &[], false) {
            Err(Refusal::Project(folder)) => {
                assert_eq!(folder, paths.history_dir.parent().unwrap())
            }
            other => panic!("expected Refusal::Project, got {other:?}"),
        }
        assert_tree_unchanged(tmp.path(), &before);
    }

    #[test]
    fn a_dotgit_inside_workspaces_with_equal_roots_refuses_naming_the_one_root() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = equal_root_paths(tmp.path());
        populate_one_of_each(&paths);
        std::fs::create_dir(paths.workspaces_dir.join(".git")).expect("create .git marker");
        let before = snapshot_tree(tmp.path());

        match plan(&paths, &[], false) {
            Err(Refusal::Project(folder)) => {
                assert_eq!(folder, paths.config_file.parent().unwrap());
                assert_eq!(folder, paths.history_dir.parent().unwrap());
            }
            other => panic!("expected Refusal::Project, got {other:?}"),
        }
        assert_tree_unchanged(tmp.path(), &before);
    }

    #[test]
    fn a_dotjj_inside_history_with_equal_roots_refuses_naming_the_one_root() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = equal_root_paths(tmp.path());
        populate_one_of_each(&paths);
        std::fs::create_dir(paths.history_dir.join(".jj")).expect("create .jj marker");
        let before = snapshot_tree(tmp.path());

        match plan(&paths, &[], false) {
            Err(Refusal::Project(folder)) => {
                assert_eq!(folder, paths.config_file.parent().unwrap());
                assert_eq!(folder, paths.history_dir.parent().unwrap());
            }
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
        let paths = AppPaths::for_test(
            home.join(".config").join("knotra").join("config.toml"),
            home.join(".config").join("knotra").join("workspaces"),
            home.join(".local")
                .join("share")
                .join("knotra")
                .join("history"),
        );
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

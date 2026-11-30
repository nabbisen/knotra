//! RFC-072 stage 1 — the removal, with no interface (D3, D4, D5; R1-R4).
//!
//! No process, no shell, no catalog text (stage 2's own job once Amendment
//! A1 lands). [`knotra_entries`] (D3, R1) is the first piece: the list of
//! knotra's own files, built fresh from disk every time, never a fixed set
//! of names. The plan, the refusals, and the removal itself follow in this
//! branch's next commit.

use std::path::PathBuf;

use crate::config::AppPaths;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use knotra_vcs::model::operation::{OperationId, OperationKind, OperationLog, OperationResult};
    use knotra_vcs::model::workspace::Workspace;
    use std::path::Path;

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

    /// R1's own round trip: every kind written through the real save
    /// functions, then removed using nothing but `knotra_entries`'s own
    /// list (no shared removal function exists yet on this branch — that
    /// is this branch's next commit) — proves the *list* is complete and
    /// accurate on its own, independent of how a later commit uses it.
    #[test]
    fn knotra_entries_round_trip_removes_both_folders() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        populate_one_of_each(&paths);

        let entries = knotra_entries(&paths);
        assert_eq!(
            entries.len(),
            6,
            "config.toml, the workspace toml and the history json, each paired with its own \
             .tmp sibling: {entries:?}"
        );
        for entry in &entries {
            let _ = std::fs::remove_file(entry);
        }
        let _ = std::fs::remove_dir(&paths.workspaces_dir);
        let _ = std::fs::remove_dir(&paths.history_dir);
        for root in paths.knotra_roots() {
            let _ = std::fs::remove_dir(&root.path);
        }

        let config_root = paths.config_file.parent().unwrap();
        let data_root = paths.history_dir.parent().unwrap();
        assert!(!config_root.exists(), "{}", config_root.display());
        assert!(!data_root.exists(), "{}", data_root.display());
    }

    #[test]
    fn knotra_entries_names_each_workspace_and_history_file_with_its_own_temp_sibling() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        crate::persistence::save_workspace(&Workspace::new("Main"), &paths)
            .expect("save workspace");
        crate::persistence::save_workspace(&Workspace::new("Lab"), &paths)
            .expect("save second workspace");

        let entries = knotra_entries(&paths);
        // config.toml (never written here) + its own .tmp sibling, plus
        // two workspace files each paired with its own .tmp sibling.
        assert_eq!(entries.len(), 6, "{entries:?}");
        for workspace_file in std::fs::read_dir(&paths.workspaces_dir)
            .expect("read workspaces dir")
            .flatten()
            .map(|e| e.path())
        {
            assert!(entries.contains(&workspace_file), "{entries:?}");
            let tmp_sibling = crate::atomic_write::temp_sibling(&workspace_file).unwrap();
            assert!(entries.contains(&tmp_sibling), "{entries:?}");
        }
    }

    #[test]
    fn knotra_entries_reads_a_missing_directory_as_no_files_there() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_safe_root(tmp.path());
        let paths = AppPaths::under(tmp.path().to_path_buf());
        // Nothing ever created under `tmp` -- neither `workspaces/` nor
        // `history/` exists.
        let entries = knotra_entries(&paths);
        assert_eq!(
            entries,
            vec![
                paths.config_file.clone(),
                crate::atomic_write::temp_sibling(&paths.config_file).unwrap(),
            ]
        );
    }
}

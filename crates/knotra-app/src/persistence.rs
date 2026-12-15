//! Workspace definition and operation history persistence.

use knotra_vcs::model::{operation::OperationLog, workspace::Workspace};
use serde::{Deserialize, Serialize};

use crate::config::AppPaths;

/// Whether `dir`, after some directory operation has already failed to
/// reach it with `NotFound`, should still be treated as though it genuinely
/// does not exist. Windows's `read_dir` queries a compound path
/// (`dir.join("*")`, `library/std/src/sys/fs/windows.rs:1185-1196`), so a
/// directory blocked by a plain file can report the same `NotFound` kind a
/// directory that was never created reports — the same ambiguity Task 081
/// removed from `delete_workspace_file`. Resolved here the same way: by
/// asking the filesystem about `dir` itself rather than trusting the error
/// kind the failed operation happened to return. `pub(crate)` rather than
/// private: Task 083 reuses this from `config.rs::load_config`, the same
/// ambiguity one directory up again — one implementation, not two.
pub(crate) fn treat_missing_directory_as_absent(dir: &std::path::Path) -> bool {
    match std::fs::metadata(dir) {
        Ok(meta) => meta.is_dir(),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

// ---------------------------------------------------------------------------
// Workspace persistence
// ---------------------------------------------------------------------------

/// On-disk representation of a workspace (TOML).
#[derive(Debug, Serialize, Deserialize)]
struct WorkspaceFile {
    workspace: Workspace,
}

/// Load all workspaces from the workspaces directory.
/// Returns an empty list (not an error) when the directory does not exist.
/// A directory that exists but is blocked by something other than a
/// directory (see `treat_missing_directory_as_absent`) is an error, same as
/// any other unreadable directory.
pub fn load_workspaces(paths: &AppPaths) -> (Vec<Workspace>, Vec<String>) {
    let dir = &paths.workspaces_dir;
    let mut workspaces = Vec::new();
    let mut errors = Vec::new();

    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e)
            if e.kind() == std::io::ErrorKind::NotFound
                && treat_missing_directory_as_absent(dir) =>
        {
            return (workspaces, errors);
        }
        Err(e) => {
            errors.push(format!("cannot read workspaces dir: {e}"));
            return (workspaces, errors);
        }
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("toml") {
            continue;
        }
        match std::fs::read_to_string(&path) {
            Ok(text) => match toml::from_str::<WorkspaceFile>(&text) {
                Ok(wf) => workspaces.push(wf.workspace),
                Err(e) => errors.push(format!("{}: parse error: {e}", path.display())),
            },
            Err(e) => errors.push(format!("{}: read error: {e}", path.display())),
        }
    }

    (workspaces, errors)
}

/// Persist a workspace to disk, atomically (Handoff 033 Task A) — overwrites
/// the same `<uuid>.toml` on every edit.
pub fn save_workspace(workspace: &Workspace, paths: &AppPaths) -> Result<(), String> {
    std::fs::create_dir_all(&paths.workspaces_dir)
        .map_err(|e| format!("cannot create workspaces dir: {e}"))?;

    let file_name = format!("{}.toml", workspace.id);
    let path = paths.workspaces_dir.join(file_name);

    let wf = WorkspaceFile {
        workspace: workspace.clone(),
    };
    let text = toml::to_string_pretty(&wf).map_err(|e| format!("serialization error: {e}"))?;
    crate::atomic_write::write(&path, text).map_err(|e| format!("write error: {e}"))
}

/// Remove a persisted workspace file.
///
/// Missing files are treated as already removed so in-memory cleanup can
/// proceed for workspaces loaded before the file disappeared. `NotFound`
/// alone cannot carry that distinction on every platform: Windows maps both
/// "file not found" and "path not found" (a parent component that is not a
/// directory) to the same `NotFound` kind, where Unix reports the latter
/// distinctly. So a `NotFound` from `remove_file` is only accepted as
/// "already removed" once the workspaces directory itself is confirmed to
/// really be a directory; a workspaces directory that does not exist at all
/// is still treated as already removed, matching `load_workspaces`'s own
/// contract for that case.
pub fn delete_workspace_file(workspace: &Workspace, paths: &AppPaths) -> Result<(), String> {
    let file_name = format!("{}.toml", workspace.id);
    let path = paths.workspaces_dir.join(file_name);
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            match std::fs::metadata(&paths.workspaces_dir) {
                Ok(meta) if meta.is_dir() => Ok(()),
                Ok(_) => Err(format!(
                    "delete error: {} is not a directory",
                    paths.workspaces_dir.display()
                )),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(format!("delete error: {e}")),
            }
        }
        Err(e) => Err(format!("delete error: {e}")),
    }
}

// ---------------------------------------------------------------------------
// Operation history persistence
// ---------------------------------------------------------------------------

/// Persist one operation log entry as a JSON file, atomically (Handoff 033
/// Task A) — lower severity than the config/workspace sites since each call
/// targets a fresh timestamped filename rather than overwriting one, but
/// fixed for uniformity: a torn write would otherwise leave a partial file
/// `load_recent_logs` has to skip on parse failure instead of never
/// producing one.
pub fn save_operation_log(log: &OperationLog, paths: &AppPaths) -> Result<(), String> {
    std::fs::create_dir_all(&paths.history_dir)
        .map_err(|e| format!("cannot create history dir: {e}"))?;

    let ts = log.result.started_at.strftime("%Y%m%dT%H%M%SZ");
    let file_name = format!("{}_{}.json", ts, log.result.operation_id);
    let path = paths.history_dir.join(file_name);

    let text =
        serde_json::to_string_pretty(log).map_err(|e| format!("serialization error: {e}"))?;
    crate::atomic_write::write(&path, text).map_err(|e| format!("write error: {e}"))
}

/// `load_recent_logs`'s result (RFC-047 D2/D3): the logs themselves plus
/// what could not be produced, so a caller can state the loss instead of
/// rendering it as silence.
#[derive(Debug, Clone)]
pub struct LoadedLogs {
    pub logs: Vec<OperationLog>,
    /// Directory entries that could not be read or parsed as an
    /// `OperationLog`, within the most-recent-`limit` window actually
    /// requested (RFC-047 D1) — not a count of every bad file that may sit
    /// further back in the directory, unrequested.
    pub unreadable: usize,
    /// The history directory itself could not be read (e.g. a permissions
    /// failure, a missing mount, or the directory blocked by something
    /// other than a directory) — distinct from the directory never having
    /// been created, which is genuinely "no history yet" (RFC-047 D3):
    /// `save_operation_log` creates the directory on first write, so a
    /// `NotFound` here is a first run, not a loss, once confirmed by
    /// `treat_missing_directory_as_absent`.
    pub directory_unreadable: bool,
}

/// Load the most recent `limit` operation logs from the history directory.
///
/// RFC-047 D1: filters before taking. `read_dir` yields every directory
/// entry — a corrupt file, a stray `.DS_Store`, a half-written file — and
/// the previous `.take(limit)` ran before parsing, so any one of those
/// consumed a slot a valid older entry could have filled. This walks
/// entries newest-first and keeps going until `limit` *valid* logs are
/// collected (or the directory is exhausted), so `limit` means what its
/// name says.
pub fn load_recent_logs(paths: &AppPaths, limit: usize) -> LoadedLogs {
    let dir = &paths.history_dir;
    let mut entries: Vec<_> = match std::fs::read_dir(dir) {
        Ok(e) => e.flatten().collect(),
        Err(e)
            if e.kind() == std::io::ErrorKind::NotFound
                && treat_missing_directory_as_absent(dir) =>
        {
            return LoadedLogs {
                logs: Vec::new(),
                unreadable: 0,
                directory_unreadable: false,
            };
        }
        Err(_) => {
            return LoadedLogs {
                logs: Vec::new(),
                unreadable: 0,
                directory_unreadable: true,
            };
        }
    };

    // Sort descending by file name (timestamp prefix).
    entries.sort_by_key(|b| std::cmp::Reverse(b.file_name()));

    let mut logs = Vec::new();
    let mut unreadable = 0;
    for entry in entries {
        if logs.len() >= limit {
            break;
        }
        let parsed = std::fs::read_to_string(entry.path())
            .ok()
            .and_then(|text| serde_json::from_str::<OperationLog>(&text).ok());
        match parsed {
            Some(log) => logs.push(log),
            None => unreadable += 1,
        }
    }

    LoadedLogs {
        logs,
        unreadable,
        directory_unreadable: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use knotra_vcs::model::operation::{
        OperationId, OperationKind, OperationResult, ProjectOperationOutcome,
        ProjectOperationResult,
    };

    fn paths_in(tmp: &tempfile::TempDir) -> AppPaths {
        AppPaths {
            config_file: tmp.path().join("config.toml"),
            workspaces_dir: tmp.path().join("workspaces"),
            history_dir: tmp.path().join("history"),
        }
    }

    /// A minimal, valid log at an explicit, controllable timestamp — RFC-047's
    /// tests need deterministic newest-first ordering, which `Utc::now()`
    /// calls a few microseconds apart cannot reliably guarantee at
    /// second-resolution filenames.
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

    // RFC-079 D4: `load_workspaces` is read-only — it never writes a file
    // it could not parse, since workspace files are named by id, not by
    // content, and overwriting one is never this function's job. Proven
    // by byte comparison, not by reading the function's own source.

    #[test]
    fn load_workspaces_with_one_unreadable_file_loads_the_other_and_leaves_it_unchanged() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = paths_in(&tmp);
        std::fs::create_dir_all(&paths.workspaces_dir).expect("workspaces dir");

        let good_ws = Workspace::new("Readable");
        save_workspace(&good_ws, &paths).expect("save the readable workspace");

        let broken_path = paths.workspaces_dir.join("broken.toml");
        let broken_bytes = b"workspace = [this is not valid toml\n".to_vec();
        std::fs::write(&broken_path, &broken_bytes).expect("write the broken workspace");

        let (loaded, errors) = load_workspaces(&paths);

        assert_eq!(loaded.len(), 1, "{loaded:?}");
        assert_eq!(loaded[0].name, "Readable");
        assert_eq!(errors.len(), 1, "{errors:?}");

        let on_disk = std::fs::read(&broken_path).expect("read the broken file back");
        assert_eq!(
            on_disk, broken_bytes,
            "an unreadable workspace file must never be written to"
        );
    }

    /// D4's other half: when *every* workspace file is unreadable,
    /// `load_workspaces` reports every one of them and loads none — the
    /// empty result that `app::init()`'s own, pre-existing fallback reads
    /// as "make a fresh My Workspace, so the app can still be used".
    #[test]
    fn load_workspaces_with_every_file_unreadable_loads_none_and_reports_each() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = paths_in(&tmp);
        std::fs::create_dir_all(&paths.workspaces_dir).expect("workspaces dir");
        std::fs::write(paths.workspaces_dir.join("a.toml"), b"not valid [\n").expect("write a");
        std::fs::write(paths.workspaces_dir.join("b.toml"), b"not valid [\n").expect("write b");

        let (loaded, errors) = load_workspaces(&paths);

        assert!(loaded.is_empty(), "{loaded:?}");
        assert_eq!(errors.len(), 2, "{errors:?}");
    }

    /// Task 113: `save_operation_log`'s filename timestamp prefix — the
    /// order every history read depends on — must not change byte for
    /// byte across the chrono -> jiff move. Fixed instant: 1_709_528_767
    /// = 2024-03-04T05:06:07Z.
    #[test]
    fn save_operation_log_filename_timestamp_prefix_is_stable() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = paths_in(&tmp);
        let log = log_at(1_709_528_767);

        save_operation_log(&log, &paths).expect("save must succeed");

        let names: Vec<String> = std::fs::read_dir(&paths.history_dir)
            .expect("history dir must exist")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
        assert!(
            names[0].starts_with("20240304T050607Z_"),
            "expected the filename to start with \"20240304T050607Z_\"; got {:?}",
            names[0]
        );
    }

    /// A file `load_recent_logs` will encounter and fail to parse, named to
    /// sort at the given position among real log files (same
    /// `{timestamp}_{suffix}.json` shape `save_operation_log` uses).
    fn write_corrupt_file(paths: &AppPaths, seconds: i64) {
        std::fs::create_dir_all(&paths.history_dir).expect("create history dir");
        let ts = jiff::Timestamp::from_second(seconds)
            .unwrap()
            .strftime("%Y%m%dT%H%M%SZ");
        let path = paths.history_dir.join(format!("{ts}_corrupt.json"));
        std::fs::write(path, "not valid json").expect("write corrupt file");
    }

    /// RFC-046 D4/R7: an entry written before D1's contract was enforced
    /// holds rendered prose in `skip_reason`, not a code. D4 chose not to
    /// migrate existing log files — this pins that decision as a test, so a
    /// later change cannot quietly start discarding or mangling pre-fix
    /// records. Covers the full chain R7 names: the record survives
    /// `save_operation_log` -> `load_recent_logs` (no panic, not dropped),
    /// and still renders through the same fallback the on-screen path uses.
    #[test]
    fn a_pre_fix_prose_skip_reason_round_trips_and_still_renders() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = paths_in(&tmp);
        let now = jiff::Timestamp::now();
        let prose = "このプロジェクトは今は確認できません。";

        let log = OperationLog {
            result: OperationResult {
                operation_id: OperationId::new(),
                kind: OperationKind::Fetch,
                started_at: now,
                finished_at: now,
                per_project: vec![ProjectOperationResult {
                    project_id: knotra_vcs::ProjectId::new(),
                    // Task 103: `None` deliberately — this test's whole
                    // point is a record written before a later field
                    // existed, the same reason `skip_reason` above is
                    // prose, not a code.
                    project_name: None,
                    outcome: ProjectOperationOutcome::Skipped,
                    success: true,
                    skip_reason: Some(prose.to_owned()),
                    commands_executed: Vec::new(),
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: None,
                    error_message: None,
                }],
                rollback_attempted: false,
                rollback_succeeded: None,
            },
            recovery_hints: Vec::new(),
        };

        save_operation_log(&log, &paths).expect("save a pre-fix record");

        let loaded = load_recent_logs(&paths, 10).logs;
        assert_eq!(loaded.len(), 1, "a pre-fix record must not be dropped");
        assert_eq!(
            loaded[0].result.per_project[0].skip_reason.as_deref(),
            Some(prose),
            "a pre-fix prose value must round-trip byte-for-byte"
        );

        let state = crate::state::AppState::new(crate::config::AppConfig::default());
        let rendered = crate::view::skip_reason_display(
            &state,
            loaded[0].result.per_project[0]
                .skip_reason
                .as_deref()
                .unwrap(),
        );
        assert_eq!(
            rendered, prose,
            "an unrecognised value must render verbatim -- no panic, no blank"
        );
    }

    /// RFC-047 D1, the reordering fix itself. Five valid logs plus one
    /// corrupt file *newer than all of them*, `limit` smaller than the
    /// total file count. At `9db1296` (before this handoff)
    /// `.take(limit)` ran before parsing, so the corrupt file — sorted
    /// first — consumed one of the 3 requested slots and this assertion
    /// failed with `left: 2, right: 3`. Confirmed by running this exact
    /// scenario against the unmodified baseline before writing the fix,
    /// reported verbatim in the review request per the handoff's request —
    /// a reordering fix whose test passes before the change was not
    /// testing the reorder.
    #[test]
    fn load_recent_logs_fills_the_limit_with_valid_logs_despite_a_newer_corrupt_file() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = paths_in(&tmp);

        for s in [100, 101, 102, 103, 104] {
            save_operation_log(&log_at(s), &paths).expect("save a valid log");
        }
        write_corrupt_file(&paths, 105); // newer than every valid log

        let loaded = load_recent_logs(&paths, 3);
        assert_eq!(
            loaded.logs.len(),
            3,
            "expected the 3 most recent VALID logs, not limit - 1"
        );
        assert_eq!(loaded.unreadable, 1);
        assert!(!loaded.directory_unreadable);
    }

    /// RFC-047 D2: a corrupt file among valid ones is reported, not just
    /// silently absorbed — the valid ones all still load (D1's slot
    /// behaviour), and the skipped count says one entry could not be read.
    #[test]
    fn load_recent_logs_reports_the_unreadable_count() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = paths_in(&tmp);

        for s in [100, 101, 102] {
            save_operation_log(&log_at(s), &paths).expect("save a valid log");
        }
        write_corrupt_file(&paths, 103);

        let loaded = load_recent_logs(&paths, 10);
        assert_eq!(loaded.logs.len(), 3, "all three valid logs must load");
        assert_eq!(loaded.unreadable, 1);
        assert!(!loaded.directory_unreadable);
    }

    /// RFC-047 D3: an unreadable directory is its own, distinct state, not
    /// indistinguishable from "no history yet". A directory that was never
    /// created (no prior `save_operation_log` call) is the first-run case
    /// and must NOT report `directory_unreadable` — only a directory that
    /// exists but genuinely cannot be read should.
    #[test]
    #[cfg(unix)]
    fn load_recent_logs_reports_an_unreadable_directory_distinctly() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = paths_in(&tmp);
        std::fs::create_dir_all(&paths.history_dir).expect("create history dir");
        std::fs::set_permissions(&paths.history_dir, std::fs::Permissions::from_mode(0o000))
            .expect("remove read permission");

        let loaded = load_recent_logs(&paths, 10);

        // Restore permissions before the tempdir is dropped, or cleanup fails.
        std::fs::set_permissions(&paths.history_dir, std::fs::Permissions::from_mode(0o755))
            .expect("restore permission for cleanup");

        assert!(loaded.logs.is_empty());
        assert_eq!(loaded.unreadable, 0);
        assert!(
            loaded.directory_unreadable,
            "a permissions failure must be reported, not read as an empty directory"
        );
    }

    /// The other half of D3: a directory that has simply never been
    /// created is genuinely "no history yet", not an error.
    #[test]
    fn load_recent_logs_treats_a_missing_directory_as_no_history_not_an_error() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = paths_in(&tmp); // history_dir never created

        let loaded = load_recent_logs(&paths, 10);

        assert!(loaded.logs.is_empty());
        assert_eq!(loaded.unreadable, 0);
        assert!(!loaded.directory_unreadable);
    }

    /// Task 082: a history directory blocked by a plain file must not read
    /// as "no history yet" — the same ambiguity Task 081 removed from
    /// `delete_workspace_file`, one directory up. Not gated to any
    /// platform: unlike the permissions-based test above, this fixture
    /// (a plain file where the directory should be) works identically on
    /// both.
    #[test]
    fn load_recent_logs_reports_a_directory_blocked_by_a_plain_file() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let mut paths = paths_in(&tmp);
        paths.history_dir = tmp.path().join("not-a-directory");
        std::fs::write(&paths.history_dir, "file").expect("create blocking file");

        let loaded = load_recent_logs(&paths, 10);

        assert!(loaded.logs.is_empty());
        assert_eq!(loaded.unreadable, 0);
        assert!(
            loaded.directory_unreadable,
            "a blocked directory must be reported, not read as no history yet"
        );
    }

    // -----------------------------------------------------------------
    // Task 113: three real chrono-written logs must still load under
    // jiff. `with-nanoseconds.json`/`without-nanoseconds.json` are a
    // modern-shape log (built with today's `OperationLog`, including
    // `project_name`), generated from this file's own chrono-era
    // `OperationLog`/`OperationResult` construction before the move.
    // `v0.27.0-prose-skip-reason.json` is a genuine artifact of knotra
    // 0.27.0 (`777839d`, the commit immediately before RFC-046's own
    // `3102098` retired prose `skip_reason` for a stable code) — run for
    // real in a worktree at that commit, not hand-written: its own
    // `ProjectOperationResult` has no `project_name` field at all (added
    // later, Task 103) and a prose `skip_reason` RFC-046 later replaced
    // with a code (`a_pre_fix_prose_skip_reason_round_trips_and_still_
    // renders`, below, already covers that field's own compatibility in
    // memory — this fixture backs it with a file chrono actually wrote).
    // -----------------------------------------------------------------

    fn fixture(name: &str) -> &'static str {
        match name {
            "with-nanoseconds" => {
                include_str!("../tests/fixtures/chrono-log-fixtures/with-nanoseconds.json")
            }
            "without-nanoseconds" => {
                include_str!("../tests/fixtures/chrono-log-fixtures/without-nanoseconds.json")
            }
            "v0.27.0-prose-skip-reason" => {
                include_str!("../tests/fixtures/chrono-log-fixtures/v0.27.0-prose-skip-reason.json")
            }
            "v0.38.0-pre-situation-kind" => {
                include_str!(
                    "../tests/fixtures/chrono-log-fixtures/v0.38.0-pre-situation-kind.json"
                )
            }
            other => panic!("unknown fixture {other}"),
        }
    }

    #[test]
    fn a_chrono_written_log_with_nanoseconds_still_loads() {
        let log: OperationLog = serde_json::from_str(fixture("with-nanoseconds")).unwrap();
        assert_eq!(log.result.started_at.as_second(), 1_709_528_767);
        assert_eq!(log.result.started_at.subsec_nanosecond(), 123_456_789);
    }

    #[test]
    fn a_chrono_written_log_without_nanoseconds_still_loads() {
        let log: OperationLog = serde_json::from_str(fixture("without-nanoseconds")).unwrap();
        assert_eq!(log.result.started_at.as_second(), 1_709_528_767);
        assert_eq!(log.result.started_at.subsec_nanosecond(), 0);
    }

    #[test]
    fn a_chrono_written_v027_prose_skip_reason_log_still_loads() {
        let log: OperationLog = serde_json::from_str(fixture("v0.27.0-prose-skip-reason")).unwrap();
        assert_eq!(log.result.started_at.as_second(), 1_709_528_767);
        assert_eq!(
            log.result.per_project[0].skip_reason.as_deref(),
            Some("このプロジェクトは今は確認できません。")
        );
        assert_eq!(log.result.per_project[0].project_name, None);
    }

    /// RFC-081 S6: a `RecoveryHint` written before `situation_kind`
    /// existed (knotra 0.38.0, generated for real from a worktree at
    /// `b22ebbf` — the last commit before this field was added, same
    /// "genuine artifact, not hand-written" precedent as
    /// `v0.27.0-prose-skip-reason.json` above — actually running the
    /// stopped-restore scenario through `b22ebbf`'s real `smart_pull`
    /// and dumping the `OperationLog` it produces, not hand-written)
    /// still loads: the missing field is absent from the JSON entirely
    /// (not `null`), so it becomes `None` (`#[serde(default)]`), not a
    /// parse failure, and every other field survives untouched.
    ///
    /// This fixture is also, incidentally, a real specimen of the exact
    /// defect RFC-081 D1 fixes: at `b22ebbf`, the merge itself succeeded
    /// (`outcome: Succeeded, success: true`) even though the stash pop
    /// after it failed and a step was attached — D1's result rule
    /// (commit 2) only changes what a *new* run records; it does not
    /// retroactively reinterpret an old log, so this one keeps reading
    /// `Succeeded` exactly as written, same forward/backward-
    /// compatibility precedent `RFC-046 D4` already set for this file.
    #[test]
    fn a_pre_situation_kind_hint_still_loads() {
        let log: OperationLog =
            serde_json::from_str(fixture("v0.38.0-pre-situation-kind")).unwrap();
        assert_eq!(log.recovery_hints.len(), 1);
        let hint = &log.recovery_hints[0];
        assert_eq!(hint.situation_kind, None);
        assert_eq!(
            hint.situation,
            "your saved work could not be restored after getting the latest, because the \
             latest changed the same places"
        );
        assert_eq!(
            hint.see_also.as_deref(),
            Some("https://git-scm.com/docs/git-stash")
        );
        assert_eq!(
            log.result.per_project[0].outcome,
            ProjectOperationOutcome::Succeeded,
            "the old log keeps reading exactly as it was written -- RFC-081's fix governs \
             new runs, it does not rewrite history"
        );
        assert_eq!(
            log.result.per_project[0].project_id, log.recovery_hints[0].project_id,
            "the hint must still be attributed to the same project the old log recorded"
        );
    }

    /// A log jiff writes must load again to the same value — the other
    /// half of the round trip, exercised through the real
    /// `save_operation_log` (serialize) and a direct `serde_json::
    /// from_str` (deserialize), the same two halves `load_recent_logs`
    /// itself calls.
    #[test]
    fn a_freshly_saved_log_round_trips_through_the_real_save_path() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        let paths = paths_in(&tmp);
        let log = log_at(1_709_528_767);

        save_operation_log(&log, &paths).expect("save must succeed");

        let entry = std::fs::read_dir(&paths.history_dir)
            .expect("history dir")
            .next()
            .expect("one entry")
            .expect("readable entry");
        let text = std::fs::read_to_string(entry.path()).expect("read back");
        let loaded: OperationLog = serde_json::from_str(&text).expect("must parse");
        assert_eq!(loaded.result.started_at, log.result.started_at);
    }
}

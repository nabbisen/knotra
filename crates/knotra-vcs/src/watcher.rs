//! File-system change detection for registered repositories.
//!
//! This module provides a **polling-based** watcher that checks a small set
//! of Git/jj sentinels for a change. It is deliberately simple and does not
//! rely on OS-level inotify/kqueue/ReadDirectoryChanges to keep
//! cross-platform behaviour predictable and the dependency footprint small.
//!
//! The watcher is optional and disabled by default. It can be enabled in
//! application settings and runs as part of the iced `Subscription`.
//!
//! # Design
//!
//! For Git, we watch a small set of sentinel files whose mtime changes
//! whenever the user performs a relevant VCS action:
//!
//! | File | Indicates |
//! |---|---|
//! | `.git/HEAD` | Branch switch, commit, reset |
//! | `.git/index` | Stage/unstage |
//! | `.git/refs/` (dir mtime) | Branch creation/deletion, tag |
//!
//! For Jujutsu, mtime does not work (RFC-089 Amendment A4 §1): every jj
//! command that reads the working copy, including knotra's own status read,
//! creates and removes `working_copy.lock` inside `.jj/working_copy`, so
//! that folder's mtime moves on every read, not only on a real change. We
//! instead watch **what jj itself records a change as** — the set of
//! operation-head names (hexadecimal file names, excluding jj's own `lock`
//! file) in `<repo>/op_heads/heads`, where `<repo>` is ordinarily
//! `.jj/repo`, or — in a further jj work area — the real `.jj/repo` folder
//! named by the **file** `.jj/repo` holds. A read that finds nothing new
//! adds no operation; only a real write adds one.
//!
//! The poller runs at a configurable interval (default 2 s) and emits a
//! `FsChangeEvent` for each repository where its sentinel changed.

use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    time::SystemTime,
};

use crate::model::project::ProjectId;

/// A file-system change detected in one repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FsChangeEvent {
    pub project_id: ProjectId,
    pub project_path: String,
}

/// Snapshot of whatever this module currently watches for one repository —
/// equality alone decides "did this change" (`FsPoller::poll`), so adding a
/// sentinel here never needs a second, hand-written comparison to match.
#[derive(Debug, Clone, PartialEq, Eq)]
enum RepoSnapshot {
    /// Git: per-sentinel path → last-seen mtime.
    Git(HashMap<PathBuf, Option<SystemTime>>),
    /// Jujutsu: the set of operation-head names in `<repo>/op_heads/heads`
    /// — `None` when that folder could not be read at all. A read error is
    /// a value like any other here, not a panic: two consecutive `None`s
    /// are "no change", the same as two equal sets.
    Jujutsu(Option<BTreeSet<String>>),
    /// Neither a Git nor a jj repository was found at this path.
    None,
}

impl RepoSnapshot {
    fn for_repo(repo_path: &Path) -> Self {
        let jj_dir = repo_path.join(".jj");
        if jj_dir.is_dir() {
            return RepoSnapshot::Jujutsu(op_head_names(&jj_dir));
        }
        let git_dir = repo_path.join(".git");
        if git_dir.is_dir() || git_dir.is_file() {
            let real_git = if git_dir.is_file() {
                // Worktree: read the gitdir file to find the real .git location.
                std::fs::read_to_string(&git_dir)
                    .ok()
                    .map(|s| PathBuf::from(s.trim().trim_start_matches("gitdir: ")))
                    .unwrap_or_else(|| git_dir.clone())
            } else {
                git_dir
            };
            let sentinels = [
                real_git.join("HEAD"),
                real_git.join("index"),
                real_git.join("refs"),
            ]
            .into_iter()
            .map(|p| {
                let mtime = std::fs::metadata(&p).ok().and_then(|m| m.modified().ok());
                (p, mtime)
            })
            .collect();
            return RepoSnapshot::Git(sentinels);
        }
        RepoSnapshot::None
    }
}

/// The real `<repo>/op_heads/heads` folder for a `.jj` directory. `.jj/repo`
/// is ordinarily that folder directly; in a further jj work area
/// (`jj workspace add`) it is instead a **file** holding the path to the
/// real `.jj/repo`, written relative to `.jj` itself or absolute — joined
/// to `jj_dir` either way, since a relative path there is read relative to
/// `.jj`, not to the work area's own project folder.
fn op_heads_dir(jj_dir: &Path) -> PathBuf {
    let repo = jj_dir.join("repo");
    let repo = if repo.is_file() {
        match std::fs::read_to_string(&repo) {
            Ok(target) => {
                let target = PathBuf::from(target.trim());
                if target.is_absolute() {
                    target
                } else {
                    jj_dir.join(target)
                }
            }
            Err(_) => repo,
        }
    } else {
        repo
    };
    repo.join("op_heads").join("heads")
}

/// The set of operation-head names in `<repo>/op_heads/heads` for `jj_dir`
/// — only names made entirely of hexadecimal digits; jj also writes a file
/// named `lock` there, which must never count as a head. `None` when the
/// folder cannot be read at all (not a panic): the watcher reports no event
/// while it stays so.
fn op_head_names(jj_dir: &Path) -> Option<BTreeSet<String>> {
    let entries = std::fs::read_dir(op_heads_dir(jj_dir)).ok()?;
    let mut names = BTreeSet::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.is_empty() && name.bytes().all(|b| b.is_ascii_hexdigit()) {
            names.insert(name);
        }
    }
    Some(names)
}

/// Stateful poller: holds the last-seen snapshots per project.
#[derive(Debug, Default)]
pub struct FsPoller {
    snapshots: HashMap<ProjectId, RepoSnapshot>,
}

impl FsPoller {
    /// Poll all given projects. Returns one `FsChangeEvent` per changed repo.
    ///
    /// The first call always returns empty (establishes the baseline).
    pub fn poll(
        &mut self,
        projects: &[(ProjectId, String)], // (id, path)
    ) -> Vec<FsChangeEvent> {
        let mut changed = Vec::new();

        for (id, path) in projects {
            let current = RepoSnapshot::for_repo(Path::new(path));
            if let Some(prev) = self.snapshots.get(id)
                && &current != prev
            {
                changed.push(FsChangeEvent {
                    project_id: id.clone(),
                    project_path: path.clone(),
                });
            }
            // Update snapshot (first call establishes baseline, no event).
            self.snapshots.insert(id.clone(), current);
        }

        changed
    }

    /// Remove stale entries for projects that are no longer registered.
    pub fn prune(&mut self, active_ids: &[ProjectId]) {
        self.snapshots.retain(|id, _| active_ids.contains(id));
    }

    /// Force-invalidate the snapshot for one project (call after write ops).
    pub fn invalidate(&mut self, id: &ProjectId) {
        self.snapshots.remove(id);
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests;

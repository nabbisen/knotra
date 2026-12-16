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
mod tests;

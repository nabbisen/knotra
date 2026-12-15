//! Git-specific read and write operations.
//!
//! All reads delegate to `endringer-async` (`AsyncRepository` →
//! `GitBackend` → `gix`). Write operations (fetch, tag, push, stash) still
//! use the `git` CLI because gix does not expose mutation APIs at this level.
//!
//! Phase split:
//!   - Read : `AsyncRepository::open` → gix (lock-free, `spawn_blocking`)
//!   - Write: `std::process::Command` with `git`

use jiff::Timestamp;
use std::path::Path;

use endringer_async::AsyncRepository;
use endringer_core::types::SortOrder;

use crate::model::{
    conflict::{GitOperation, OperationInProgress, OperationStage},
    operation::{ProjectOperationOutcome, ProjectOperationResult, RecoveryHint, RecoverySituation},
    project::Project,
    status::{
        ConflictStatus, ContextTarget, ProjectStatus, RemoteStatus, RepositoryIdentity, VcsContext,
        VcsKind, WorkingTreeStatus,
    },
};

// ---------------------------------------------------------------------------
// Helpers: raw git CLI (used only for writes)
// ---------------------------------------------------------------------------

fn git_cmd(args: &[&str], cwd: &str) -> std::io::Result<std::process::Output> {
    crate::process::host_command("git", Some(Path::new(cwd)))
        .args(args)
        .output()
}

fn git_stdout(args: &[&str], cwd: &str) -> Option<String> {
    let out = git_cmd(args, cwd).ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        None
    }
}

async fn run_git(project: &Project, args: &[&str]) -> ProjectOperationResult {
    let cmd_str = format!("git {}", args.join(" "));
    let path = project.path.clone();
    let args_owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let project_id = project.id.clone();
    let project_name = project.name.clone();

    tokio::task::spawn_blocking(move || {
        let result = crate::process::host_command("git", Some(Path::new(&path)))
            .args(&args_owned)
            .output();
        match result {
            Ok(output) => {
                let code = output.status.code().unwrap_or(-1);
                ProjectOperationResult {
                    project_id: project_id.clone(),
                    project_name: Some(project_name.clone()),
                    outcome: ProjectOperationOutcome::from_success(output.status.success()),
                    success: output.status.success(),
                    skip_reason: None,
                    commands_executed: vec![cmd_str.clone()],
                    stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
                    stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
                    exit_code: Some(code),
                    error_message: if output.status.success() {
                        None
                    } else {
                        Some(format!("exit code {code}"))
                    },
                }
            }
            Err(e) => ProjectOperationResult {
                project_id,
                project_name: Some(project_name),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec![cmd_str],
                stdout: String::new(),
                stderr: String::new(),
                exit_code: None,
                error_message: Some(format!("failed to spawn git: {e}")),
            },
        }
    })
    .await
    .unwrap_or_else(|e| ProjectOperationResult {
        project_id: project.id.clone(),
        project_name: Some(project.name.clone()),
        outcome: ProjectOperationOutcome::Failed,
        success: false,
        skip_reason: None,
        commands_executed: vec![],
        stdout: String::new(),
        stderr: String::new(),
        exit_code: None,
        error_message: Some(format!("task join error: {e}")),
    })
}

// ---------------------------------------------------------------------------
// Read — via endringer-async (gix)
// ---------------------------------------------------------------------------

pub async fn read_status(project: &Project) -> ProjectStatus {
    let path = std::path::Path::new(&project.path);

    match AsyncRepository::open(path).await {
        Err(e) => ProjectStatus {
            project_id: project.id.clone(),
            identity: RepositoryIdentity {
                path: project.path.clone(),
                vcs_kind: VcsKind::Git,
            },
            context: None,
            remote: Default::default(),
            working_tree: Default::default(),
            conflict: Default::default(),
            refreshed_at: Timestamp::now(),
            read_error: Some(format!("cannot open repository: {e}")),
        },
        Ok(repo) => {
            // StatusDigest — branch + HEAD commit. Fails when HEAD names a
            // branch with no commits yet, as well as for a genuinely
            // unreadable HEAD — `unborn_branch_or_read_error` (RFC-073
            // Amendment A6 §2) tells the two apart via
            // `repository_info().head`.
            let digest = repo.status_digest().await.ok();
            let (context, head_read_error) = if let Some(d) = digest {
                (
                    Some(VcsContext {
                        label: d.current_branch.clone(),
                        branch: if d.current_branch.starts_with("(detached") {
                            None
                        } else {
                            Some(d.current_branch.clone())
                        },
                        jj_change_id: None,
                        jj_bookmark: None,
                        is_detached: d.current_branch.starts_with("(detached"),
                        unborn: false,
                    }),
                    None,
                )
            } else {
                let head = repo.repository_info().await.ok().map(|info| info.head);
                match super::unborn_branch_or_read_error(head) {
                    Ok(branch) => (
                        Some(VcsContext {
                            label: branch.clone(),
                            branch: Some(branch),
                            jj_change_id: None,
                            jj_bookmark: None,
                            is_detached: false,
                            unborn: true,
                        }),
                        None,
                    ),
                    Err(reason) => (None, Some(reason.to_owned())),
                }
            };

            // Working tree — dirty / untracked via is_dirty + worktree_status.
            // Task 115 §1: a failed read must never read as "nothing
            // changed" — `.ok()`/`unwrap_or_default()` used to silently
            // turn any error here into an empty `WorkingTreeStatus`
            // (reading as "All set" on the dashboard, for a project whose
            // files knotra never actually looked at). A failure here now
            // becomes `read_error` too, same as `head_read_error` above —
            // `classify` (`state/dashboard.rs`) already turns any
            // `read_error` into `NeedsHelp`/`ReadUnavailable`, so this
            // alone routes it there without any change on the `knotra-app`
            // side. `head_read_error` wins if both failed, since it is
            // read first and is the more fundamental of the two facts.
            let (working_tree, working_tree_read_error) = match repo.worktree_status().await {
                Ok(ws) => (
                    WorkingTreeStatus {
                        uncommitted_count: (ws.staged.len() + ws.unstaged.len()) as u32,
                        untracked_count: ws.untracked.len() as u32,
                    },
                    None,
                ),
                Err(e) => (
                    WorkingTreeStatus::default(),
                    Some(format!("cannot read working tree: {e}")),
                ),
            };

            // Ahead/Behind via gix (falls back to all-zero on error).
            let remote = gix_ahead_behind(&project.path);

            // Conflict via sentinel files
            let conflict = read_conflict_cli(&project.path);

            ProjectStatus {
                project_id: project.id.clone(),
                identity: RepositoryIdentity {
                    path: project.path.clone(),
                    vcs_kind: VcsKind::Git,
                },
                context,
                remote,
                working_tree,
                conflict,
                refreshed_at: Timestamp::now(),
                read_error: head_read_error.or(working_tree_read_error),
            }
        }
    }
}

/// Compute ahead/behind counts using gix (no `git` subprocess).
///
/// Resolves the upstream tracking branch from HEAD's branch config,
/// finds the merge-base, then counts reachable commits on each side.
/// Returns `RemoteStatus::default()` on any error (no upstream, shallow
/// clone, offline, etc.) — callers must not treat zeros as meaningful
/// without checking `upstream`.
pub(crate) fn gix_ahead_behind(repo_path: &str) -> RemoteStatus {
    let inner = || -> Option<RemoteStatus> {
        use endringer_core::backend::VcsBackend;

        let repo = endringer_git::GitBackend::open(std::path::Path::new(repo_path)).ok()?;

        // Get current branch name via gix.
        let digest = repo.status_digest().ok()?;
        let branch = &digest.current_branch;
        if branch.starts_with("(detached") {
            return None;
        }

        // Resolve the upstream tracking ref name via git CLI config read
        // (`git rev-parse --abbrev-ref --symbolic-full-name @{u}`).
        // This is the one remaining CLI call in the read path for Git; it is
        // only invoked after gix confirms a non-detached HEAD exists.
        let upstream_name = git_stdout(
            &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
            repo_path,
        )?;

        // Count ahead/behind relative to the upstream using gix merge_base
        // + a lightweight CLI rev-list --count (no worktree traversal).
        let head_id = digest.last_commit_id.short();
        let ahead = count_commits_to_base_gix(repo_path, &head_id, &upstream_name).unwrap_or(0);
        let behind = count_commits_to_base_gix(repo_path, &upstream_name, &head_id).unwrap_or(0);

        Some(RemoteStatus {
            ahead,
            behind,
            upstream: Some(upstream_name),
        })
    };

    inner().unwrap_or_default()
}

/// Count commits in `from` NOT reachable from `exclude`.
/// Equivalent to `git rev-list --count <from> ^<exclude>`.
fn count_commits_to_base_gix(path: &str, from: &str, exclude: &str) -> Option<u32> {
    let out = crate::process::host_command("git", Some(Path::new(path)))
        .args(["rev-list", "--count", from, &format!("^{exclude}")])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

/// Resolve the real Git directory for `path`, exactly as `read_conflict_cli`
/// and [`git_operations_in_progress_cli`] both need it: `git rev-parse
/// --git-dir` already answers correctly for a linked worktree (it returns
/// that worktree's own `.git/worktrees/<name>` directory, where its
/// `MERGE_HEAD`/`rebase-merge`/etc. markers actually live — not the common
/// `.git` the main worktree shares), so no separate linked-worktree case is
/// needed here.
fn find_git_dir(path: &str) -> Option<std::path::PathBuf> {
    let d = git_stdout(&["rev-parse", "--git-dir"], path)?;
    let p = std::path::Path::new(d.as_str());
    Some(if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::path::Path::new(path).join(p)
    })
}

/// RFC-077 Amendment A1 (Review 349 F1): mirrors git's own
/// `sequencer_get_last_command` (`sequencer.c:2886-2906`) — reads
/// `.git/sequencer/todo` (`git_path_todo_file`, `sequencer.c:71`, literally
/// `"sequencer/todo"`) and matches only its very first line, after leading
/// whitespace (git strips no comments or blank entries before this check,
/// so neither does this), against the command names `is_command` accepts
/// (`sequencer.c:2660-2671`, `todo_command_info[]` at `sequencer.c:1826-1827`:
/// `pick`/its nickname `p`, and `revert`, which has no nickname).
fn sequencer_fallback(git_dir: &std::path::Path) -> Option<GitOperation> {
    let todo = std::fs::read_to_string(git_dir.join("sequencer").join("todo")).ok()?;
    let first_word = todo.lines().next()?.split_whitespace().next()?;
    match first_word {
        "pick" | "p" => Some(GitOperation::CherryPick),
        "revert" => Some(GitOperation::Revert),
        _ => None,
    }
}

/// Every [`GitOperation`] in progress, with its [`OperationStage`], read
/// from `git_dir`'s own marker files/directories and — for a cherry-pick or
/// revert between its own steps — [`sequencer_fallback`]. The one detection
/// path [`GitOperation`]'s own doc comment cites, shared by
/// `read_conflict_cli`'s `has_conflict` and
/// [`git_operations_in_progress_detailed_cli`] so detection is never
/// duplicated.
///
/// Task 146 §2: this corrects a casing bug in the directory names this
/// function's predecessor used (`REBASE_MERGE`/`REBASE_APPLY`, which never
/// exist on disk — git actually creates `rebase-merge`/`rebase-apply`,
/// confirmed by triggering a real rebase conflict). A conflicted rebase or
/// `am` was therefore never reported as `has_conflict` by the old code, on
/// any platform (the names differ by more than case-folding: `_` vs `-`).
fn detect_operations_detailed(git_dir: &std::path::Path) -> Vec<OperationInProgress> {
    let mut ops = Vec::new();
    let at_step = |operation| OperationInProgress::new(operation, OperationStage::AtStep);
    if git_dir.join("MERGE_HEAD").exists() {
        ops.push(at_step(GitOperation::Merge));
    }
    let cherry_pick_head = git_dir.join("CHERRY_PICK_HEAD").exists();
    if cherry_pick_head {
        ops.push(at_step(GitOperation::CherryPick));
    }
    let revert_head = git_dir.join("REVERT_HEAD").exists();
    if revert_head {
        ops.push(at_step(GitOperation::Revert));
    }
    if git_dir.join("rebase-apply").is_dir() {
        if git_dir.join("rebase-apply").join("applying").exists() {
            ops.push(at_step(GitOperation::Am));
        } else {
            ops.push(at_step(GitOperation::Rebase));
        }
    } else if git_dir.join("rebase-merge").is_dir() {
        ops.push(at_step(GitOperation::Rebase));
    }
    // Mirrors `wt_status_get_state`'s own `!state->cherry_pick_in_progress`/
    // `!state->revert_in_progress` guards: the sequencer fallback only adds
    // an operation its own marker file did not already report.
    match sequencer_fallback(git_dir) {
        Some(GitOperation::CherryPick) if !cherry_pick_head => {
            ops.push(OperationInProgress::new(
                GitOperation::CherryPick,
                OperationStage::BetweenSteps,
            ));
        }
        Some(GitOperation::Revert) if !revert_head => {
            ops.push(OperationInProgress::new(
                GitOperation::Revert,
                OperationStage::BetweenSteps,
            ));
        }
        _ => {}
    }
    ops
}

fn detect_operations(git_dir: &std::path::Path) -> Vec<GitOperation> {
    detect_operations_detailed(git_dir)
        .into_iter()
        .map(|o| o.operation)
        .collect()
}

/// Every Git operation in progress for the repository at `path` (linked
/// worktrees included — see [`find_git_dir`]). Returns an empty list when
/// the Git directory cannot be resolved, matching `read_conflict_cli`'s
/// `has_conflict: false` for the same case (detection is unavailable, which
/// callers of [`ConflictStatus::detection_unavailable`] already surface
/// separately; this function has no such flag because [`VcsAdapter::stop_in_progress`](crate::VcsAdapter::stop_in_progress)
/// only needs "how many", and an unresolved repository already fails
/// upstream of it).
fn git_operations_in_progress_detailed_cli(path: &str) -> Vec<OperationInProgress> {
    match find_git_dir(path) {
        Some(git_dir) => detect_operations_detailed(&git_dir),
        None => Vec::new(),
    }
}

fn git_operations_in_progress_cli(path: &str) -> Vec<GitOperation> {
    git_operations_in_progress_detailed_cli(path)
        .into_iter()
        .map(|o| o.operation)
        .collect()
}

/// Every Git operation in progress, for [`VcsAdapter::operations_in_progress`](crate::VcsAdapter::operations_in_progress).
pub fn operations_in_progress(project: &Project) -> Vec<GitOperation> {
    git_operations_in_progress_cli(&project.path)
}

/// Every Git operation in progress, with its stage, for
/// [`VcsAdapter::operations_in_progress_detailed`](crate::VcsAdapter::operations_in_progress_detailed).
pub fn operations_in_progress_detailed(project: &Project) -> Vec<OperationInProgress> {
    git_operations_in_progress_detailed_cli(&project.path)
}

/// The exact arguments that abort `op`, per git's own documentation
/// (`git-merge(1)`, `git-cherry-pick(1)`, `git-revert(1)`, `git-rebase(1)`,
/// `git-am(1)`) — one `--abort` each; `git rebase --abort` is the correct
/// command whether the rebase is interactive or not, since both leave their
/// state under `rebase-merge/` or `rebase-apply/` and both only answer to
/// `rebase --abort`/`--continue`/`--skip`.
fn abort_args(op: GitOperation) -> &'static [&'static str] {
    // Exhaustive without a wildcard: `#[non_exhaustive]` only constrains
    // matches outside this crate, and this crate defines all five variants
    // above — a wildcard here would be dead code (`unreachable_patterns`)
    // until a sixth variant is actually added, at which point this match
    // fails to compile and is the right place to decide its abort command.
    match op {
        GitOperation::Merge => &["merge", "--abort"],
        GitOperation::CherryPick => &["cherry-pick", "--abort"],
        GitOperation::Revert => &["revert", "--abort"],
        GitOperation::Rebase => &["rebase", "--abort"],
        GitOperation::Am => &["am", "--abort"],
    }
}

fn operations_label(ops: &[GitOperation]) -> String {
    ops.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn stop_failure(project: &Project, message: impl Into<String>) -> ProjectOperationResult {
    ProjectOperationResult {
        project_id: project.id.clone(),
        project_name: Some(project.name.clone()),
        outcome: ProjectOperationOutcome::Failed,
        success: false,
        skip_reason: None,
        commands_executed: vec![],
        stdout: String::new(),
        stderr: String::new(),
        exit_code: None,
        error_message: Some(message.into()),
    }
}

/// Stop whichever single Git operation is in progress (RFC-026, Task 146):
/// runs that operation's own `--abort`, through [`run_git`] like every other
/// write in this module. **Never guesses** which to abort when more than one
/// is in progress — it fails, naming them, rather than picking.
///
/// RFC-077 Amendment A1: a cherry-pick or revert [`OperationStage::BetweenSteps`]
/// also runs nothing and fails, naming its reason — `--abort` would clear
/// the sequencer's own bookkeeping, but cannot undo the step already
/// committed, so it would not honestly "stop and discard edits" as every
/// [`OperationStage::AtStep`] case does.
pub async fn stop_in_progress(project: &Project) -> ProjectOperationResult {
    let ops = git_operations_in_progress_detailed_cli(&project.path);
    match ops.as_slice() {
        [one] if one.stage == OperationStage::AtStep => {
            run_git(project, abort_args(one.operation)).await
        }
        [one] => stop_failure(
            project,
            format!(
                "some steps of the {} are already committed, so this cannot be undone safely; finish or stop it in your own Git tool",
                one.operation
            ),
        ),
        [] => stop_failure(project, "no Git operation is in progress to stop"),
        many => stop_failure(
            project,
            format!(
                "more than one Git operation is in progress ({}); stop them in your own Git tool",
                operations_label(&many.iter().map(|o| o.operation).collect::<Vec<_>>())
            ),
        ),
    }
}

fn read_conflict_cli(path: &str) -> ConflictStatus {
    let git_dir = match find_git_dir(path) {
        Some(d) => d,
        None => {
            // RFC-065 Amendment A1.1/R14: `git rev-parse --git-dir` failing
            // means conflict state could not be determined — not "no
            // conflict". A caller that folded this into "clean" (the freeze
            // validator did, before this RFC) could ready a release this
            // repository was never actually checked for.
            return ConflictStatus {
                has_conflict: false,
                conflict_count: None,
                detection_unavailable: true,
            };
        }
    };
    let operation_in_progress = !detect_operations(&git_dir).is_empty();
    // RFC-077 D1: the same `git diff --diff-filter=U` the Resolve sheet
    // lists (`list_conflicted_files`), so the dashboard row and the
    // sheet's own list can never disagree about which files still need a
    // choice. `Some(0)` with `has_conflict: true` is "Ready to finish":
    // an operation is in progress, but no file is unmerged.
    let conflict_count = git_stdout(&["diff", "--diff-filter=U", "--name-only"], path)
        .map(|out| out.lines().filter(|l| !l.trim().is_empty()).count() as u32);

    // RFC-081 D1 detection rule: a project needs a choice when an
    // operation is in progress, **or** when any file is unmerged even with
    // no operation in progress (a stopped `git stash pop` leaves files this
    // way, with no `MERGE_HEAD`/rebase/etc. marker at all — P2). "Ready to
    // finish" is unchanged: it still needs `operation_in_progress`, which
    // alone already makes `has_conflict` true regardless of the count.
    //
    // RFC-081 D9 S2: when no operation is in progress, `has_conflict`
    // depends on `conflict_count` actually being read. If the read itself
    // fails, that is `detection_unavailable`, never a silent "no files" —
    // the old code never reached this branch, since `has_conflict` used to
    // come from `operation_in_progress` alone.
    let (has_conflict, detection_unavailable) = if operation_in_progress {
        (true, false)
    } else {
        match conflict_count {
            Some(n) => (n > 0, false),
            None => (false, true),
        }
    };

    ConflictStatus {
        has_conflict,
        conflict_count,
        detection_unavailable,
    }
}

// ---------------------------------------------------------------------------
// Context listing — via backend-async
// ---------------------------------------------------------------------------

pub async fn list_contexts(project: &Project) -> crate::model::status::ContextList {
    use crate::model::status::{ContextCandidate, ContextList, ContextTarget};

    let path = std::path::Path::new(&project.path);
    match AsyncRepository::open(path).await {
        Err(e) => ContextList {
            project_id: project.id.clone(),
            vcs_kind: VcsKind::Git,
            candidates: vec![],
            warning: Some(format!("cannot open: {e}")),
        },
        Ok(repo) => {
            let current = repo
                .status_digest()
                .await
                .ok()
                .map(|d| d.current_branch)
                .unwrap_or_default();

            let mut candidates: Vec<ContextCandidate> = Vec::new();
            let mut seen = std::collections::HashSet::new();

            if let Ok(branches) = repo.local_branches().await {
                for b in branches {
                    let is_current = b.name == current;
                    seen.insert(b.name.clone());
                    candidates.push(ContextCandidate {
                        label: b.name.clone(),
                        target: ContextTarget::GitLocalBranch { name: b.name },
                        is_current,
                    });
                }
            }
            if let Ok(remotes) = repo.remote_branches().await {
                for b in remotes {
                    let local_name = b
                        .name
                        .split_once('/')
                        .map(|(_, n)| n.to_owned())
                        .unwrap_or(b.name.clone());
                    if seen.contains(&local_name) {
                        continue;
                    }
                    let (remote, branch) = b
                        .name
                        .split_once('/')
                        .map(|(remote, branch)| (remote.to_owned(), branch.to_owned()))
                        .unwrap_or_else(|| (String::new(), b.name.clone()));
                    candidates.push(ContextCandidate {
                        label: local_name,
                        target: ContextTarget::GitRemoteBranch {
                            remote,
                            branch,
                            full_name: b.name,
                        },
                        is_current: false,
                    });
                }
            }

            candidates.sort_by(|a, b| {
                b.is_current
                    .cmp(&a.is_current)
                    .then(
                        a.target
                            .is_remote_git_branch()
                            .cmp(&b.target.is_remote_git_branch()),
                    )
                    .then(a.label.cmp(&b.label))
            });

            ContextList {
                project_id: project.id.clone(),
                vcs_kind: VcsKind::Git,
                candidates,
                warning: None,
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Changelog — via backend-async
// ---------------------------------------------------------------------------

pub async fn log_since(
    project: &Project,
    since_ref: &str,
    until_ref: Option<&str>,
) -> crate::model::changelog::ProjectCommits {
    use crate::model::changelog::{CommitEntry, ProjectCommits};

    let path = project.path.clone();
    let since = since_ref.to_owned();
    let until = until_ref.unwrap_or("HEAD").to_owned();
    let project_id = project.id.clone();
    let project_name = project.name.clone();

    tokio::task::spawn_blocking(move || {
        // Use `git log <since>..<until>` — ref-based, no timestamp ambiguity.
        let range = format!("{since}..{until}");
        let fmt = "%H|%s|%an|%aI";
        let output = crate::process::host_command("git", Some(Path::new(&path)))
            .args(["log", &range, &format!("--format={fmt}"), "--no-merges"])
            .output();

        match output {
            Err(e) => ProjectCommits {
                project_id,
                project_name,
                since_ref: since,
                entries: vec![],
                error: Some(e.to_string()),
            },
            Ok(o) if !o.status.success() => {
                let stderr = String::from_utf8_lossy(&o.stderr).trim().to_owned();
                ProjectCommits {
                    project_id,
                    project_name,
                    since_ref: since,
                    entries: vec![],
                    error: Some(stderr),
                }
            }
            Ok(o) => {
                let text = String::from_utf8_lossy(&o.stdout);
                let entries = text
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .filter_map(|l| {
                        let mut p = l.splitn(4, '|');
                        let hash = p.next()?.to_owned();
                        let subject = p.next()?.to_owned();
                        let author = p.next()?.to_owned();
                        let date = p.next()?.trim().parse::<jiff::Timestamp>().ok()?;
                        Some(CommitEntry {
                            hash,
                            subject,
                            author,
                            date,
                        })
                    })
                    .collect();
                ProjectCommits {
                    project_id,
                    project_name,
                    since_ref: since,
                    entries,
                    error: None,
                }
            }
        }
    })
    .await
    .unwrap_or_else(|e| crate::model::changelog::ProjectCommits {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        since_ref: since_ref.to_owned(),
        entries: vec![],
        error: Some(format!("task join error: {e}")),
    })
}

/// RFC-039 D1: the most recent `limit` commits, no since-ref — `log_since`
/// requires one and this query does not have one. Same `--format` shape
/// `log_since` uses (`%H|%s|%an|%aI`, `--no-merges`) so the parser below is
/// identical; only the range selector changes, from `<since>..<until>` to
/// `-n <limit>`.
pub async fn recent_commits(
    project: &Project,
    limit: usize,
) -> crate::model::changelog::RecentCommits {
    use crate::model::changelog::{CommitEntry, RecentCommits};

    let path = project.path.clone();
    let project_id = project.id.clone();

    tokio::task::spawn_blocking(move || {
        let fmt = "%H|%s|%an|%aI";
        let output = crate::process::host_command("git", Some(Path::new(&path)))
            .args([
                "log",
                &format!("-n{limit}"),
                &format!("--format={fmt}"),
                "--no-merges",
            ])
            .output();

        match output {
            Err(e) => RecentCommits {
                project_id,
                entries: vec![],
                error: Some(e.to_string()),
            },
            Ok(o) if !o.status.success() => {
                let stderr = String::from_utf8_lossy(&o.stderr).trim().to_owned();
                RecentCommits {
                    project_id,
                    entries: vec![],
                    error: Some(stderr),
                }
            }
            Ok(o) => {
                let text = String::from_utf8_lossy(&o.stdout);
                let entries = text
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .filter_map(|l| {
                        let mut p = l.splitn(4, '|');
                        let hash = p.next()?.to_owned();
                        let subject = p.next()?.to_owned();
                        let author = p.next()?.to_owned();
                        let date = p.next()?.trim().parse::<jiff::Timestamp>().ok()?;
                        Some(CommitEntry {
                            hash,
                            subject,
                            author,
                            date,
                        })
                    })
                    .collect();
                RecentCommits {
                    project_id,
                    entries,
                    error: None,
                }
            }
        }
    })
    .await
    .unwrap_or_else(|e| crate::model::changelog::RecentCommits {
        project_id: project.id.clone(),
        entries: vec![],
        error: Some(format!("task join error: {e}")),
    })
}

// ---------------------------------------------------------------------------
// Tag operations — via backend-async
// ---------------------------------------------------------------------------

pub async fn list_tags_blocking(path: &str) -> Vec<String> {
    let p = std::path::Path::new(path).to_path_buf();
    tokio::task::spawn_blocking(move || {
        let repo = endringer_git::GitBackend::open(&p).ok()?;
        use endringer_core::backend::VcsBackend;
        repo.list_tags_sorted(SortOrder::NewestFirst)
            .ok()
            .map(|tags| tags.into_iter().map(|t| t.name).collect())
    })
    .await
    .ok()
    .flatten()
    .unwrap_or_default()
}

pub async fn tag_create(project: &Project, tag_name: &str) -> ProjectOperationResult {
    let path = std::path::Path::new(&project.path).to_path_buf();
    let name = tag_name.to_owned();
    let project_id = project.id.clone();
    let project_id2 = project.id.clone();
    let project_name = project.name.clone();
    let project_name2 = project.name.clone();

    tokio::task::spawn_blocking(move || {
        use endringer_core::backend::VcsBackend;
        match endringer_git::GitBackend::open(&path) {
            Err(e) => ProjectOperationResult {
                project_id: project_id.clone(),
                project_name: Some(project_name.clone()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec![format!("git tag {name}")],
                stdout: String::new(),
                stderr: e.to_string(),
                exit_code: None,
                error_message: Some(e.to_string()),
            },
            Ok(backend) => match backend.create_tag(&name) {
                Ok(()) => ProjectOperationResult {
                    project_id: project_id.clone(),
                    project_name: Some(project_name.clone()),
                    outcome: ProjectOperationOutcome::Succeeded,
                    success: true,
                    skip_reason: None,
                    commands_executed: vec![format!("git tag {name}")],
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: Some(0),
                    error_message: None,
                },
                Err(e) => ProjectOperationResult {
                    project_id,
                    project_name: Some(project_name),
                    outcome: ProjectOperationOutcome::Failed,
                    success: false,
                    skip_reason: None,
                    commands_executed: vec![format!("git tag {name}")],
                    stdout: String::new(),
                    stderr: e.to_string(),
                    exit_code: Some(1),
                    error_message: Some(e.to_string()),
                },
            },
        }
    })
    .await
    .unwrap_or_else(|e| ProjectOperationResult {
        project_id: project_id2,
        project_name: Some(project_name2),
        outcome: ProjectOperationOutcome::Failed,
        success: false,
        skip_reason: None,
        commands_executed: vec![],
        stdout: String::new(),
        stderr: String::new(),
        exit_code: None,
        error_message: Some(format!("task join error: {e}")),
    })
}

pub(crate) async fn tag_create_annotated(
    project: &Project,
    tag_name: &str,
    message: &str,
) -> ProjectOperationResult {
    let path = std::path::Path::new(&project.path).to_path_buf();
    let name = tag_name.to_owned();
    let msg = message.to_owned();
    let pid = project.id.clone();
    let pid2 = project.id.clone();
    let pname = project.name.clone();
    let pname2 = project.name.clone();

    tokio::task::spawn_blocking(move || {
        use endringer_core::backend::VcsBackend;
        match endringer_git::GitBackend::open(&path) {
            Err(e) => ProjectOperationResult {
                project_id: pid,
                project_name: Some(pname),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec![format!("git tag -a {name} -m ...")],
                stdout: String::new(),
                stderr: e.to_string(),
                exit_code: None,
                error_message: Some(e.to_string()),
            },
            Ok(b) => match b.create_annotated_tag(&name, &msg) {
                Ok(()) => ProjectOperationResult {
                    project_id: pid,
                    project_name: Some(pname),
                    outcome: ProjectOperationOutcome::Succeeded,
                    success: true,
                    skip_reason: None,
                    commands_executed: vec![format!("git tag -a {name} -m ...")],
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: Some(0),
                    error_message: None,
                },
                Err(e) => ProjectOperationResult {
                    project_id: pid,
                    project_name: Some(pname),
                    outcome: ProjectOperationOutcome::Failed,
                    success: false,
                    skip_reason: None,
                    commands_executed: vec![format!("git tag -a {name} -m ...")],
                    stdout: String::new(),
                    stderr: e.to_string(),
                    exit_code: Some(1),
                    error_message: Some(e.to_string()),
                },
            },
        }
    })
    .await
    .unwrap_or_else(|e| ProjectOperationResult {
        project_id: pid2,
        project_name: Some(pname2),
        outcome: ProjectOperationOutcome::Failed,
        success: false,
        skip_reason: None,
        commands_executed: vec![],
        stdout: String::new(),
        stderr: String::new(),
        exit_code: None,
        error_message: Some(format!("task join: {e}")),
    })
}

pub async fn tag_delete(project: &Project, tag_name: &str) -> ProjectOperationResult {
    // Use CLI for delete (simpler, avoids reflog complexities)
    run_git(project, &["tag", "-d", tag_name]).await
}

// ---------------------------------------------------------------------------
// Stash entries — NEW via backend
// ---------------------------------------------------------------------------

pub async fn stash_entries(project: &Project) -> Vec<crate::model::status::StashEntry> {
    use crate::model::status::StashEntry as KnotraStash;
    let path = std::path::Path::new(&project.path).to_path_buf();
    tokio::task::spawn_blocking(move || {
        use endringer_core::backend::VcsBackend;
        endringer_git::GitBackend::open(&path)
            .ok()
            .and_then(|b| b.stash_entries().ok())
            .map(|entries| {
                entries
                    .into_iter()
                    .map(|e| KnotraStash {
                        index: e.index,
                        commit_id: e.commit_id.short(),
                        message: e.message,
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
    .await
    .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Write: fetch, smart pull, conflict ops, push
// ---------------------------------------------------------------------------

pub async fn fetch(project: &Project) -> ProjectOperationResult {
    run_git(project, &["fetch", "--prune"]).await
}

pub async fn smart_pull(
    project: &Project,
    stash_dirty: bool,
) -> (ProjectOperationResult, Option<RecoveryHint>) {
    // Read dirty state via gix. Task 115 §1: an unreadable dirty state
    // must never be treated as "not dirty" — the old
    // `.ok()...unwrap_or(false)` chain let a read failure merge a
    // fast-forward over local changes it never actually saw. A failure
    // here now stops the operation, the same "could not read" shape
    // `validate_for_freeze` below already uses.
    let path = std::path::Path::new(&project.path).to_path_buf();
    let is_dirty = match tokio::task::spawn_blocking(move || {
        use endringer_core::backend::VcsBackend;
        endringer_git::GitBackend::open(&path)
            .map_err(|e| e.to_string())
            .and_then(|b| b.is_dirty().map_err(|e| e.to_string()))
    })
    .await
    {
        Ok(Ok(dirty)) => dirty,
        Ok(Err(e)) => {
            return (
                ProjectOperationResult {
                    project_id: project.id.clone(),
                    project_name: Some(project.name.clone()),
                    outcome: ProjectOperationOutcome::Failed,
                    success: false,
                    skip_reason: None,
                    commands_executed: vec![],
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: None,
                    error_message: Some(format!("could not read working tree: {e}")),
                },
                None,
            );
        }
        Err(e) => {
            return (
                ProjectOperationResult {
                    project_id: project.id.clone(),
                    project_name: Some(project.name.clone()),
                    outcome: ProjectOperationOutcome::Failed,
                    success: false,
                    skip_reason: None,
                    commands_executed: vec![],
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: None,
                    error_message: Some(format!("task join error: {e}")),
                },
                None,
            );
        }
    };

    let fetch_res = run_git(project, &["fetch", "--prune"]).await;
    if !fetch_res.success {
        let hint = RecoveryHint {
            project_id: project.id.clone(),
            situation: "fetch failed".to_owned(),
            situation_kind: Some(RecoverySituation::FetchFailed),
            suggested_commands: vec![super::command_line::git_command_line(
                &project.path,
                &["fetch", "--prune"],
            )],
            see_also: None,
        };
        return (fetch_res, Some(hint));
    }

    if is_dirty && !stash_dirty {
        return (
            ProjectOperationResult {
                project_id: project.id.clone(),
                project_name: Some(project.name.clone()),
                outcome: ProjectOperationOutcome::Succeeded,
                success: true,
                skip_reason: None,
                commands_executed: fetch_res.commands_executed,
                stdout: fetch_res.stdout,
                stderr: format!("{}[knotra] dirty — merge skipped", fetch_res.stderr),
                exit_code: Some(0),
                error_message: None,
            },
            None,
        );
    }

    // RFC-081 D9 S1 / Amendment A2 F3: knotra restores only the work it
    // saved, in this run. `refs/stash` is read before and after `git
    // stash push`, so the entry `git stash push` just created — if any —
    // is known by its own commit id, never by "whatever is on top of the
    // stack now" (which could be a user's own older entry: Git itself
    // does not refuse to push "no local changes to save" and still leave
    // an older entry on top). `before`/`after` are told apart as `Absent`,
    // `Present(id)` or `Unreadable` (never collapsed to one `None`, which
    // let an unreadable read before the save silently take the user's own
    // entry for knotra's, and let an unreadable read after a real save
    // report nothing to restore).
    let stash_commit_id = if is_dirty && stash_dirty {
        let before = read_refs_stash(&project.path);
        if before == StashRead::Unreadable {
            // Decision::DoNotSave: a read this unreliable must not be
            // trusted to tell "nothing there yet" from "something there
            // already" — knotra never pushes without that answer.
            return (
                ProjectOperationResult {
                    project_id: project.id.clone(),
                    project_name: Some(project.name.clone()),
                    outcome: ProjectOperationOutcome::Failed,
                    success: false,
                    skip_reason: None,
                    commands_executed: vec![],
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: None,
                    error_message: Some(
                        "could not read refs/stash before saving, so nothing was saved".to_owned(),
                    ),
                },
                Some(RecoveryHint {
                    project_id: project.id.clone(),
                    situation: "could not get the latest for this project".to_owned(),
                    situation_kind: Some(RecoverySituation::GetLatestFailed),
                    suggested_commands: vec![],
                    see_also: None,
                }),
            );
        }

        let push_res = run_git(project, &["stash", "push", "-m", "knotra-smart-pull"]).await;
        if !push_res.success {
            // Decision::SaveFailed — no step is attached here: Amendment
            // A2 §2's fallback gives every Failed row with none its
            // operation's generic step.
            return (push_res, None);
        }

        let mut after = read_refs_stash(&project.path);
        if after == StashRead::Unreadable {
            // Read once more before accepting it — a single flaky read
            // must not throw away a save that genuinely just happened.
            after = read_refs_stash(&project.path);
        }

        match decide_stash_push(&before, true, &after) {
            StashPushDecision::AfterUnreadable => {
                // The push itself succeeded, but the read after it still
                // cannot say what is on `refs/stash` now — knotra cannot
                // tell whether its own entry is on top, moved, or already
                // gone, so it does not guess: no merge, no pop.
                return (
                    ProjectOperationResult {
                        project_id: project.id.clone(),
                        project_name: Some(project.name.clone()),
                        outcome: ProjectOperationOutcome::Failed,
                        success: false,
                        skip_reason: None,
                        commands_executed: push_res.commands_executed,
                        stdout: push_res.stdout,
                        stderr: push_res.stderr,
                        exit_code: push_res.exit_code,
                        error_message: Some(
                            "the work was saved as \"knotra-smart-pull\" and not restored, \
                             because refs/stash could not be read back afterward"
                                .to_owned(),
                        ),
                    },
                    Some(RecoveryHint {
                        project_id: project.id.clone(),
                        situation: "could not get the latest for this project".to_owned(),
                        situation_kind: Some(RecoverySituation::GetLatestFailed),
                        suggested_commands: vec![super::command_line::git_command_line(
                            &project.path,
                            &["stash", "list"],
                        )],
                        see_also: None,
                    }),
                );
            }
            StashPushDecision::NothingSaved => {
                // "No local changes to save" (Git still exits 0): nothing
                // was saved, so getting the latest must not run at all —
                // there is nothing of the user's for a later restore to
                // protect, and continuing would make the row look like
                // Get latest reached the merge when it never did.
                return (
                    ProjectOperationResult {
                        project_id: project.id.clone(),
                        project_name: Some(project.name.clone()),
                        outcome: ProjectOperationOutcome::Failed,
                        success: false,
                        skip_reason: None,
                        commands_executed: push_res.commands_executed,
                        stdout: push_res.stdout,
                        stderr: push_res.stderr,
                        exit_code: push_res.exit_code,
                        error_message: Some(
                            "stash push reported no local changes to save, so get latest was not run"
                                .to_owned(),
                        ),
                    },
                    Some(RecoveryHint {
                        project_id: project.id.clone(),
                        situation: "could not get the latest for this project".to_owned(),
                        situation_kind: Some(RecoverySituation::GetLatestFailed),
                        suggested_commands: vec![],
                        see_also: None,
                    }),
                );
            }
            StashPushDecision::Saved(id) => Some(id),
            // `before` was already checked above; the push already
            // returned on failure above — the decision function cannot
            // reach either variant from this call site.
            StashPushDecision::DoNotSave | StashPushDecision::SaveFailed => unreachable!(
                "decide_stash_push: before and save-success were already handled above"
            ),
        }
    } else {
        None
    };

    let merge = run_git(project, &["merge", "--ff-only", "@{u}"]).await;

    if let Some(commit_id) = stash_commit_id {
        let list = git_stdout(&["stash", "list", "--format=%H"], &project.path);
        match list
            .as_deref()
            .and_then(|out| stash_slot_for(out, &commit_id))
        {
            Some(slot) => {
                // RFC-081 D9 S1: pop exactly the entry knotra just saved,
                // never bare `stash pop` (which would act on whatever is
                // on top *now* — possibly moved if another entry was
                // pushed meanwhile).
                let pop = run_git(project, &["stash", "pop", &slot]).await;
                if !pop.success {
                    // RFC-081 D1: the latest changed the same places, so
                    // restoring stopped — Git leaves the stash entry and
                    // the conflict markers exactly as it always has. knotra
                    // never drops, applies or pops anything else here.
                    let hint = RecoveryHint {
                        project_id: project.id.clone(),
                        situation:
                            "your saved work could not be restored after getting the latest, \
                             because the latest changed the same places"
                                .to_owned(),
                        situation_kind: Some(RecoverySituation::WorkNotRestored),
                        suggested_commands: vec![],
                        see_also: Some("https://git-scm.com/docs/git-stash".to_owned()),
                    };
                    return (merge, Some(hint));
                }
            }
            None => {
                // RFC-081 D9 S1: the entry knotra saved is no longer where
                // it was saved — knotra restores nothing (never touches a
                // different entry) and reports `work_not_found`.
                let hint = RecoveryHint {
                    project_id: project.id.clone(),
                    situation:
                        "got the latest, but knotra did not restore your saved work, because it \
                         is no longer where knotra saved it in Git's stash"
                            .to_owned(),
                    situation_kind: Some(RecoverySituation::WorkNotFound),
                    // RFC-081 handoff Amendment A1 §1: a read-only command
                    // to list the copies of work Git keeps — the stash
                    // guard's allowed list already permits `stash list`.
                    suggested_commands: vec![super::command_line::git_command_line(
                        &project.path,
                        &["stash", "list"],
                    )],
                    see_also: Some("https://git-scm.com/docs/git-stash".to_owned()),
                };
                return (merge, Some(hint));
            }
        }
    }

    if !merge.success {
        // RFC-081 D2 S4: classifying the failure only reads — run after
        // `merge --ff-only` was refused, using read-only commands, with a
        // fallback to the generic default if it cannot tell.
        let (situation, situation_kind) = if is_history_split(&project.path) {
            (
                "history has split: both this project and the shared source have new commits"
                    .to_owned(),
                RecoverySituation::HistorySplit,
            )
        } else {
            (
                "could not get the latest for this project".to_owned(),
                RecoverySituation::GetLatestFailed,
            )
        };
        let hint = RecoveryHint {
            project_id: project.id.clone(),
            situation,
            situation_kind: Some(situation_kind),
            suggested_commands: vec![],
            see_also: None,
        };
        return (merge, Some(hint));
    }

    (merge, None)
}

/// RFC-081 D2: true when both this project's branch and the shared
/// source have commits the other lacks — `merge --ff-only` was already
/// refused by the time this runs, so this only explains why, through
/// read-only `git rev-list --left-right --count HEAD...@{u}` (S4: never
/// a write). Any other shape (a read failure, or either side at zero) is
/// not history having split and falls back to the generic default.
fn is_history_split(path: &str) -> bool {
    let Some(out) = git_stdout(
        &["rev-list", "--left-right", "--count", "HEAD...@{u}"],
        path,
    ) else {
        return false;
    };
    let mut counts = out.split_whitespace();
    let (Some(ahead), Some(behind)) = (counts.next(), counts.next()) else {
        return false;
    };
    let (Ok(ahead), Ok(behind)) = (ahead.parse::<u32>(), behind.parse::<u32>()) else {
        return false;
    };
    ahead > 0 && behind > 0
}

/// `git rev-parse -q --verify refs/stash`'s own answer about the stash
/// stack's top, told apart into three shapes (RFC-081 Amendment A2 F3):
/// a plain "there is no entry" must never be confused with "the read
/// itself did not work" — the first means knotra's own save, if any, is
/// genuinely the only thing there; the second means knotra does not know
/// and must not guess.
#[derive(Debug, Clone, PartialEq, Eq)]
enum StashRead {
    /// Exit code 1, empty stdout and empty stderr — `-q` makes "no such
    /// ref" a plain, silent non-zero exit with nothing to parse.
    Absent,
    /// Exit code 0 — the commit id on stdout.
    Present(String),
    /// Anything else, including the command failing to start at all.
    Unreadable,
}

fn read_refs_stash(path: &str) -> StashRead {
    match git_cmd(&["rev-parse", "-q", "--verify", "refs/stash"], path) {
        Ok(out) if out.status.success() => {
            StashRead::Present(String::from_utf8_lossy(&out.stdout).trim().to_owned())
        }
        Ok(out)
            if out.status.code() == Some(1) && out.stdout.is_empty() && out.stderr.is_empty() =>
        {
            StashRead::Absent
        }
        _ => StashRead::Unreadable,
    }
}

/// What `smart_pull` does after `git stash push`, decided from the
/// `refs/stash` read taken before the push, whether the push itself
/// succeeded, and the read taken after it (RFC-081 Amendment A2 F3). Pure
/// and exhaustively unit-tested — no I/O, no retry: a caller that gets an
/// `Unreadable` `after` back from Git decides for itself whether to read
/// again before calling this.
#[derive(Debug, Clone, PartialEq, Eq)]
enum StashPushDecision {
    /// `before` was `Unreadable`: knotra cannot tell "nothing there yet"
    /// from "something there already", so it must not push at all.
    DoNotSave,
    /// `git stash push` itself failed.
    SaveFailed,
    /// The push succeeded, but `after` is still `Unreadable`: knotra
    /// cannot tell whether its own entry is on top, moved, or already
    /// gone, so it restores nothing.
    AfterUnreadable,
    /// `after` resolves to the same value as `before` ("No local changes
    /// to save", which Git still exits 0 for): nothing was saved.
    NothingSaved,
    /// `after` is a new, different `Present` id: knotra's own entry.
    Saved(String),
}

fn decide_stash_push(
    before: &StashRead,
    save_succeeded: bool,
    after: &StashRead,
) -> StashPushDecision {
    if *before == StashRead::Unreadable {
        return StashPushDecision::DoNotSave;
    }
    if !save_succeeded {
        return StashPushDecision::SaveFailed;
    }
    if *after == StashRead::Unreadable {
        return StashPushDecision::AfterUnreadable;
    }
    if after == before {
        return StashPushDecision::NothingSaved;
    }
    match after {
        StashRead::Present(id) => StashPushDecision::Saved(id.clone()),
        // `after` differs from `before` and is not `Unreadable`, so by
        // elimination it is `Present` — `Absent` can only equal an
        // already-`Absent` `before` (a successful push cannot un-create a
        // stash entry), which `after == before` above already returned.
        StashRead::Absent | StashRead::Unreadable => StashPushDecision::NothingSaved,
    }
}

/// Finds `commit_id` in `git stash list --format=%H`'s output (newest
/// first, `stash@{0}` on the first line) and returns its `stash@{n}`
/// reference — by position, not by assuming it is still `stash@{0}`,
/// since another entry may have been pushed since (RFC-081 D9 S1: "a
/// moved entry... is found by id").
fn stash_slot_for(list_output: &str, commit_id: &str) -> Option<String> {
    list_output
        .lines()
        .position(|line| line.trim() == commit_id)
        .map(|idx| format!("stash@{{{idx}}}"))
}

pub async fn switch_context(
    project: &Project,
    target: &ContextTarget,
) -> (ProjectOperationResult, Option<RecoveryHint>) {
    // Check dirty via gix. Task 115 §1: an unreadable working tree must
    // never be treated as a clean one — the old `.ok().flatten()` chain
    // let a switch proceed on a project whose uncommitted/untracked state
    // was never actually known, the same risk `smart_pull` above had.
    let path = std::path::Path::new(&project.path).to_path_buf();
    let wt_status = match tokio::task::spawn_blocking(move || {
        use endringer_core::backend::VcsBackend;
        endringer_git::GitBackend::open(&path)
            .map_err(|e| e.to_string())
            .and_then(|b| b.worktree_status().map_err(|e| e.to_string()))
    })
    .await
    {
        Ok(Ok(status)) => status,
        Ok(Err(e)) => {
            return (
                ProjectOperationResult {
                    project_id: project.id.clone(),
                    project_name: Some(project.name.clone()),
                    outcome: ProjectOperationOutcome::Failed,
                    success: false,
                    skip_reason: None,
                    commands_executed: vec![],
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: None,
                    error_message: Some(format!("could not read working tree: {e}")),
                },
                None,
            );
        }
        Err(e) => {
            return (
                ProjectOperationResult {
                    project_id: project.id.clone(),
                    project_name: Some(project.name.clone()),
                    outcome: ProjectOperationOutcome::Failed,
                    success: false,
                    skip_reason: None,
                    commands_executed: vec![],
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: None,
                    error_message: Some(format!("task join error: {e}")),
                },
                None,
            );
        }
    };

    let uncommitted = wt_status.staged.len() + wt_status.unstaged.len();
    let untracked = wt_status.untracked.len();

    if uncommitted > 0 {
        // RFC-081 D5/Decision 4: no command here. A `git stash push`
        // suggestion would hide the user's work in a stash without saying
        // how to get it back, and the plan's own reason (commit or clear
        // first) offers no such command — and D9 S1's own guard requires
        // that knotra never even *suggest* a stash subcommand beyond the
        // three `smart_pull` uses it actually runs and accounts for.
        let hint = RecoveryHint {
            project_id: project.id.clone(),
            situation: format!(
                "working tree is dirty ({uncommitted} uncommitted, {untracked} untracked)"
            ),
            situation_kind: Some(RecoverySituation::SwitchBlockedByChanges),
            suggested_commands: vec![],
            see_also: None,
        };
        return (
            ProjectOperationResult {
                project_id: project.id.clone(),
                project_name: Some(project.name.clone()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec![],
                stdout: String::new(),
                stderr: "[knotra] blocked: dirty working tree".to_owned(),
                exit_code: Some(1),
                error_message: Some("dirty working tree".to_owned()),
            },
            Some(hint),
        );
    }

    let target_text = target.display_target();
    let result = match target {
        ContextTarget::GitLocalBranch { name } => run_git(project, &["switch", name]).await,
        ContextTarget::GitRemoteBranch {
            branch, full_name, ..
        } => {
            if local_branch_exists(project, branch).await {
                run_git(project, &["switch", branch]).await
            } else {
                run_git(project, &["switch", "-c", branch, "--track", full_name]).await
            }
        }
        ContextTarget::Manual { vcs_kind, input } if *vcs_kind == VcsKind::Git => {
            run_git(project, &["switch", input]).await
        }
        _ => ProjectOperationResult {
            project_id: project.id.clone(),
            project_name: Some(project.name.clone()),
            outcome: ProjectOperationOutcome::Failed,
            success: false,
            skip_reason: None,
            commands_executed: vec![],
            stdout: String::new(),
            stderr: String::new(),
            exit_code: None,
            error_message: Some("target is not a Git work area".to_owned()),
        },
    };

    let hint = if !result.success {
        Some(RecoveryHint {
            project_id: project.id.clone(),
            situation: format!("switch to '{}' failed", target_text),
            situation_kind: Some(RecoverySituation::SwitchFailed),
            suggested_commands: vec![super::command_line::git_command_line(
                &project.path,
                &["switch", &target_text],
            )],
            see_also: None,
        })
    } else {
        None
    };

    (result, hint)
}

async fn local_branch_exists(project: &Project, branch: &str) -> bool {
    let path = project.path.clone();
    let branch_ref = format!("refs/heads/{branch}");
    tokio::task::spawn_blocking(move || {
        crate::process::host_command("git", Some(Path::new(&path)))
            .args(["show-ref", "--verify", "--quiet", &branch_ref])
            .status()
            .is_ok_and(|status| status.success())
    })
    .await
    .unwrap_or(false)
}

pub async fn list_conflicted_files(
    project: &Project,
) -> crate::model::conflict::ProjectConflictDetail {
    use crate::model::conflict::{ConflictMarker, ConflictedFile, ProjectConflictDetail};

    // worktree_status gives us staged/unstaged, but for conflicts we need
    // the raw porcelain (UU/AA/UD markers). Keep CLI for this.
    let path = project.path.clone();
    let project_id = project.id.clone();
    let project_name = project.name.clone();

    tokio::task::spawn_blocking(move || {
        let out = crate::process::host_command("git", Some(Path::new(&path)))
            .args(["diff", "--name-status", "--diff-filter=U"])
            .output();
        match out {
            Err(e) => ProjectConflictDetail {
                project_id,
                project_name,
                conflicted_files: vec![],
                read_error: Some(e.to_string()),
            },
            Ok(o) => {
                let text = String::from_utf8_lossy(&o.stdout);
                let files = text
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .map(|l| {
                        let mut parts = l.splitn(2, '\t');
                        let status = parts.next().unwrap_or("").trim();
                        let path = parts.next().unwrap_or("").trim().to_owned();
                        let marker = match status {
                            "UU" => ConflictMarker::BothModified,
                            "AA" => ConflictMarker::BothAdded,
                            "UD" | "DU" => ConflictMarker::DeleteModify,
                            _ => ConflictMarker::Other,
                        };
                        ConflictedFile { path, marker }
                    })
                    .collect();
                ProjectConflictDetail {
                    project_id,
                    project_name,
                    conflicted_files: files,
                    read_error: None,
                }
            }
        }
    })
    .await
    .unwrap_or_else(|e| crate::model::conflict::ProjectConflictDetail {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        conflicted_files: vec![],
        read_error: Some(format!("task join error: {e}")),
    })
}

pub async fn mark_resolved(project: &Project, file_path: &str) -> ProjectOperationResult {
    run_git(project, &["add", file_path]).await
}

/// Replaced by [`stop_in_progress`], which runs the abort command for
/// *whichever* operation is actually in progress (RFC-026, Task 146) — this
/// function always ran `git merge --abort`, which is the wrong command for a
/// cherry-pick, revert, rebase or `am`. This module is `pub(crate)`, so the
/// externally visible deprecation attribute lives on `VcsAdapter::abort_merge`
/// (`adapter.rs`), which still calls this directly — deprecating both would
/// need a suppression at that call site for no benefit, since nothing
/// outside this crate can name this function at all.
pub async fn abort_merge(project: &Project) -> ProjectOperationResult {
    run_git(project, &["merge", "--abort"]).await
}

pub async fn push_tags(project: &Project, tag_name: &str) -> ProjectOperationResult {
    run_git(project, &["push", "origin", tag_name]).await
}

// ---------------------------------------------------------------------------
// Freeze validation — via gix (is_dirty) + tag check
// ---------------------------------------------------------------------------

pub async fn validate_for_freeze(
    project: &crate::model::project::Project,
    freeze_name: &str,
) -> crate::model::operation::FreezeValidationEntry {
    use crate::model::operation::{FreezeBlocker, FreezeNote, FreezeValidationEntry};

    let path = std::path::Path::new(&project.path).to_path_buf();
    let name = freeze_name.to_owned();
    let err_id = project.id.clone();
    let err_name = project.name.clone();
    let project = project.clone();

    tokio::task::spawn_blocking(move || {
        use endringer_core::backend::VcsBackend;

        let backend = match endringer_git::GitBackend::open(&path) {
            Ok(b) => b,
            Err(e) => {
                return FreezeValidationEntry::unreadable(
                    project.id.clone(),
                    project.name.clone(),
                    format!("cannot open repository: {e}"),
                );
            }
        };

        let wt_status = match backend.worktree_status() {
            Ok(s) => s,
            Err(e) => {
                return FreezeValidationEntry::unreadable(
                    project.id.clone(),
                    project.name.clone(),
                    format!("could not read working tree: {e}"),
                );
            }
        };

        let conflict = read_conflict_cli(path.to_str().unwrap_or(""));
        if conflict.detection_unavailable {
            return FreezeValidationEntry::unreadable(
                project.id.clone(),
                project.name.clone(),
                "could not determine conflict state: git rev-parse --git-dir failed".to_owned(),
            );
        }

        let tags = match backend.list_tags() {
            Ok(t) => t,
            Err(e) => {
                return FreezeValidationEntry::unreadable(
                    project.id.clone(),
                    project.name.clone(),
                    format!("could not list tags: {e}"),
                );
            }
        };

        let uncommitted = wt_status.staged.len() + wt_status.unstaged.len();
        let untracked = wt_status.untracked.len();
        let tag_exists = tags.iter().any(|t| t.name == name);

        let mut blockers = vec![];
        let mut notes = vec![];

        if conflict.has_conflict {
            // RFC-073 A8 handoff §1: a conflict whose files are all marked
            // done (`conflict_count` read as exactly zero) blocks for a
            // different reason than one still needing a choice.
            blockers.push(if conflict.conflict_count == Some(0) {
                FreezeBlocker::ReadyToFinish
            } else {
                FreezeBlocker::UnresolvedConflict
            });
        }
        if uncommitted > 0 {
            blockers.push(FreezeBlocker::UncommittedChanges);
        }
        if tag_exists {
            blockers.push(FreezeBlocker::NameInUse);
        }
        if untracked > 0 {
            notes.push(FreezeNote::UntrackedFiles(untracked));
        }

        FreezeValidationEntry {
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            notes,
            blockers,
        }
    })
    .await
    .unwrap_or_else(|e| {
        FreezeValidationEntry::unreadable(err_id, err_name, format!("task join error: {e}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC-065 Amendment A1.1/R14: `read_conflict_cli` reports
    /// `detection_unavailable: true` when `git rev-parse --git-dir` fails
    /// — a path that is not a Git repository at all is the honest way to
    /// make that happen, same shape as `knotra-vcs/tests/git_integration.rs`'s
    /// `a_broken_git_repository_is_unreadable_not_ready` one layer up.
    /// Before this fix, this case reported `has_conflict: false,
    /// detection_unavailable: false` — a silent "clean" on a check that
    /// never ran.
    #[test]
    fn read_conflict_cli_reports_unavailable_when_git_dir_cannot_be_found() {
        let dir = tempfile::tempdir().expect("create tempdir");
        let status = read_conflict_cli(dir.path().to_str().expect("utf8 path"));

        assert!(
            status.detection_unavailable,
            "a non-repository path must report detection_unavailable, got: {status:?}"
        );
        assert!(
            !status.has_conflict,
            "an unavailable detection must not also claim a conflict"
        );
    }

    // -----------------------------------------------------------------
    // RFC-081 D9 S1: `stash_slot_for` — the stash-entry lookup `smart_pull`
    // uses at restore time, by commit id rather than by always assuming
    // `stash@{0}`.
    // -----------------------------------------------------------------

    /// The common case: knotra's entry is still on top, `stash@{0}`.
    #[test]
    fn stash_slot_for_finds_the_entry_on_top() {
        let list = "aaa111\nbbb222\nccc333\n";
        assert_eq!(stash_slot_for(list, "aaa111"), Some("stash@{0}".to_owned()));
    }

    /// RFC-081 D9 S1's "a moved entry... is found by id": another entry
    /// was pushed after knotra's own, so knotra's entry is no longer on
    /// top — it must still be found, by position, not assumed to be
    /// `stash@{0}`.
    #[test]
    fn stash_slot_for_finds_a_moved_entry_by_position() {
        let list = "zzz999\naaa111\nbbb222\n";
        assert_eq!(stash_slot_for(list, "aaa111"), Some("stash@{1}".to_owned()));
    }

    /// RFC-081 D9 S1's "a dropped one gives `work_not_found`": knotra's
    /// entry is no longer in the list at all (someone else popped or
    /// dropped it) — the lookup must report "not found", never guess at a
    /// different entry.
    #[test]
    fn stash_slot_for_reports_none_when_the_entry_is_gone() {
        let list = "zzz999\nbbb222\n";
        assert_eq!(stash_slot_for(list, "aaa111"), None);
    }

    #[test]
    fn stash_slot_for_handles_an_empty_stash() {
        assert_eq!(stash_slot_for("", "aaa111"), None);
    }

    // -----------------------------------------------------------------
    // RFC-081 Amendment A2 F3: `decide_stash_push` — every combination of
    // (before, save succeeded, after) the three-way `StashRead` makes
    // possible, decided by one pure function.
    // -----------------------------------------------------------------

    #[test]
    fn before_unreadable_never_saves_regardless_of_the_rest() {
        assert_eq!(
            decide_stash_push(
                &StashRead::Unreadable,
                true,
                &StashRead::Present("after".to_owned())
            ),
            StashPushDecision::DoNotSave
        );
        assert_eq!(
            decide_stash_push(&StashRead::Unreadable, false, &StashRead::Absent),
            StashPushDecision::DoNotSave
        );
    }

    #[test]
    fn a_failed_push_is_reported_as_such_regardless_of_after() {
        assert_eq!(
            decide_stash_push(&StashRead::Absent, false, &StashRead::Unreadable),
            StashPushDecision::SaveFailed
        );
        assert_eq!(
            decide_stash_push(
                &StashRead::Present("before".to_owned()),
                false,
                &StashRead::Present("before".to_owned())
            ),
            StashPushDecision::SaveFailed
        );
    }

    #[test]
    fn after_unreadable_following_a_successful_push_restores_nothing() {
        assert_eq!(
            decide_stash_push(&StashRead::Absent, true, &StashRead::Unreadable),
            StashPushDecision::AfterUnreadable
        );
        assert_eq!(
            decide_stash_push(
                &StashRead::Present("before".to_owned()),
                true,
                &StashRead::Unreadable
            ),
            StashPushDecision::AfterUnreadable
        );
    }

    #[test]
    fn after_equal_to_before_is_nothing_saved() {
        assert_eq!(
            decide_stash_push(&StashRead::Absent, true, &StashRead::Absent),
            StashPushDecision::NothingSaved
        );
        assert_eq!(
            decide_stash_push(
                &StashRead::Present("same".to_owned()),
                true,
                &StashRead::Present("same".to_owned())
            ),
            StashPushDecision::NothingSaved
        );
    }

    #[test]
    fn after_a_new_present_id_is_knotra_s_own_save() {
        assert_eq!(
            decide_stash_push(
                &StashRead::Absent,
                true,
                &StashRead::Present("new".to_owned())
            ),
            StashPushDecision::Saved("new".to_owned())
        );
        // A user's own entry already existed before knotra's push; the
        // push still finds its own by id (RFC-081 D9 S1), not by assuming
        // the stack was empty.
        assert_eq!(
            decide_stash_push(
                &StashRead::Present("user-s-old-entry".to_owned()),
                true,
                &StashRead::Present("knotra-s-new-entry".to_owned())
            ),
            StashPushDecision::Saved("knotra-s-new-entry".to_owned())
        );
    }

    /// Review 385 F3's first consequence, reproduced directly: "the read
    /// before the save fails while the user has an entry, and the save
    /// saves nothing" (the reachable case commit 1 already covers end to
    /// end — a submodule's own dirty working tree that plain `git stash
    /// push` does not recurse into). The new, three-way read correctly
    /// refuses to push at all. The *old* logic — `Option<String>`,
    /// `before == after` deciding "pop" vs. "nothing saved" — is ported
    /// here verbatim as a reference and shown choosing "pop": it collapses
    /// "could not read" and "nothing there" to the same `None`, so an
    /// unreadable `before` reads as an empty stack, and the user's
    /// pre-existing, completely untouched entry (now the first readable
    /// `after`) looks like a brand-new one knotra itself must have saved.
    #[test]
    fn before_unreadable_with_a_real_user_entry_and_nothing_saved_chooses_do_not_save_where_the_old_logic_chose_pop()
     {
        let new_decision = decide_stash_push(
            &StashRead::Unreadable,
            true,
            &StashRead::Present("user-s-pre-existing-entry".to_owned()),
        );
        assert_eq!(
            new_decision,
            StashPushDecision::DoNotSave,
            "an unreadable `before` must refuse to push, never guess"
        );

        /// `smart_pull`'s own logic before RFC-081 Amendment A2 (ported
        /// verbatim as a reference, not used anywhere outside this test):
        /// `stash_top_commit_id` returned `Option<String>`, `None` for
        /// both "absent" and "unreadable" alike.
        fn old_decide(before: Option<&str>, after: Option<&str>) -> &'static str {
            if before == after {
                "nothing_saved"
            } else {
                "pop"
            }
        }
        let old_before: Option<&str> = None; // unreadable, collapsed to "absent"
        let old_after: Option<&str> = Some("user-s-pre-existing-entry");
        assert_eq!(
            old_decide(old_before, old_after),
            "pop",
            "the old Option-based comparison took the user's own, untouched entry for knotra's \
             own save and would have popped it"
        );
    }

    // -----------------------------------------------------------------
    // RFC-081 D2 S4: `is_history_split` — read-only, run only after
    // `merge --ff-only` was already refused, to say whether that was
    // because both sides have new commits.
    // -----------------------------------------------------------------

    struct HistorySplitRepo {
        dir: tempfile::TempDir,
        // RFC-081 D2 S4: `/dev/null` has no equivalent on Windows
        // (`git_integration.rs`'s own `nonexistent_global_gitconfig`
        // doc comment) — a path inside this repo's own tempdir that is
        // never created works identically on every platform.
        nonexistent_global_gitconfig: std::path::PathBuf,
    }

    impl HistorySplitRepo {
        fn run(&self, args: &[&str]) -> String {
            let output = crate::process::host_command("git", Some(self.dir.path()))
                .args(args)
                .env("GIT_CONFIG_GLOBAL", &self.nonexistent_global_gitconfig)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_AUTHOR_NAME", "Test")
                .env("GIT_AUTHOR_EMAIL", "test@test.local")
                .env("GIT_COMMITTER_NAME", "Test")
                .env("GIT_COMMITTER_EMAIL", "test@test.local")
                .output()
                .expect("git command failed to spawn");
            assert!(
                output.status.success(),
                "git {args:?} failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8_lossy(&output.stdout).trim().to_owned()
        }

        fn path(&self) -> &str {
            self.dir.path().to_str().expect("utf8 path")
        }

        /// A repo with one shared commit, `@{u}` tracking a remote ref
        /// pinned at that same commit — no divergence yet.
        fn new_at_common_base() -> Self {
            let dir = tempfile::tempdir().expect("create tempdir");
            let nonexistent_global_gitconfig = dir.path().join("no-such-gitconfig");
            let repo = Self {
                dir,
                nonexistent_global_gitconfig,
            };
            repo.run(&["init", "-b", "main"]);
            std::fs::write(repo.dir.path().join("base.txt"), "base\n").unwrap();
            repo.run(&["add", "base.txt"]);
            repo.run(&["commit", "-m", "base"]);
            let base = repo.run(&["rev-parse", "HEAD"]);
            // `@{u}` needs `remote.origin.fetch`'s refspec to map
            // `branch.main.merge` to `refs/remotes/origin/main` — a
            // configured remote is enough; nothing here ever fetches
            // from it.
            repo.run(&["remote", "add", "origin", "/does/not/exist"]);
            repo.run(&["update-ref", "refs/remotes/origin/main", &base]);
            repo.run(&["config", "branch.main.remote", "origin"]);
            repo.run(&["config", "branch.main.merge", "refs/heads/main"]);
            repo
        }

        /// Advances local `main` with one new commit, diverged from the
        /// shared base.
        fn advance_local(&self) {
            std::fs::write(self.dir.path().join("local.txt"), "local\n").unwrap();
            self.run(&["add", "local.txt"]);
            self.run(&["commit", "-m", "local change"]);
        }

        /// Advances `@{u}` (the remote-tracking ref) to a commit made
        /// from the shared base on a throwaway branch — never an
        /// ancestor of whatever `advance_local` added, and vice versa,
        /// so the two sides genuinely diverge.
        fn advance_upstream(&self) {
            let base = self.run(&["rev-parse", "refs/remotes/origin/main"]);
            self.run(&["checkout", "-b", "tmp-upstream", &base]);
            std::fs::write(self.dir.path().join("upstream.txt"), "upstream\n").unwrap();
            self.run(&["add", "upstream.txt"]);
            self.run(&["commit", "-m", "upstream change"]);
            let new_upstream = self.run(&["rev-parse", "HEAD"]);
            self.run(&["checkout", "main"]);
            self.run(&["update-ref", "refs/remotes/origin/main", &new_upstream]);
        }
    }

    #[test]
    fn is_history_split_is_false_when_neither_side_has_anything_new() {
        let repo = HistorySplitRepo::new_at_common_base();
        assert!(!is_history_split(repo.path()));
    }

    #[test]
    fn is_history_split_is_false_when_only_the_local_side_is_ahead() {
        let repo = HistorySplitRepo::new_at_common_base();
        repo.advance_local();
        assert!(!is_history_split(repo.path()));
    }

    #[test]
    fn is_history_split_is_true_when_both_sides_have_new_commits() {
        let repo = HistorySplitRepo::new_at_common_base();
        repo.advance_local();
        repo.advance_upstream();
        assert!(is_history_split(repo.path()));
    }

    #[test]
    fn is_history_split_is_false_when_the_read_fails() {
        let dir = tempfile::tempdir().expect("create tempdir");
        assert!(!is_history_split(dir.path().to_str().expect("utf8 path")));
    }
}

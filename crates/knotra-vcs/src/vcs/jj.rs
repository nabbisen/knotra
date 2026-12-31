//! Jujutsu-specific read and write operations.
//!
//! All reads delegate to `endringer-async` (`AsyncRepository` →
//! `JjBackend` → gix, no `jj` binary required).
//! Writes still use the `jj` CLI where gix doesn't expose mutation APIs.

use jiff::Timestamp;
use std::path::Path;

use endringer_async::AsyncRepository;

use crate::model::{
    operation::{ProjectOperationOutcome, ProjectOperationResult, RecoveryHint, RecoverySituation},
    project::Project,
    status::{
        ContextTarget, ProjectStatus, RemoteStatus, RepositoryIdentity, VcsContext, VcsKind,
        WorkingTreeStatus,
    },
};

// ---------------------------------------------------------------------------
// CLI helper
// ---------------------------------------------------------------------------

/// The one place every jj call whose output knotra **parses** (as opposed
/// to a command only ever shown for the user to run themselves, which
/// knotra never reads back) goes through — RFC-090 Amendment A1 §3:
/// `--color never` here, always, regardless of the caller's own settings.
/// Without it, a user's own `ui.color = "always"` colours `jj`'s stdout
/// with ANSI escapes, so an exact-string read (`detect_jj_conflict`'s
/// `"true"`/`"false"`, `list_conflicted_files`'s one-path-per-line,
/// `log_since`/`recent_commits`'s `|`-joined template fields,
/// `local_bookmark_names`'s own names) silently stops matching — before
/// this, a real conflict under that setting could read as no conflict at
/// all, not merely as unavailable. A developer running the test suite on
/// their own computer still has `jj` see their own, real settings: no
/// `KNOTRA_REQUIRE_JJ`/`JJ_CONFIG` override happens outside CI, so this
/// defect is only provable, and only guarded against by CI's own
/// `ui.color = "always"` `JJ_CONFIG` (`require_jj_or_skip`'s own module
/// doc, `crates/knotra-vcs/tests/git_integration.rs`).
fn run_jj(args: &[&str], cwd: &str) -> std::io::Result<std::process::Output> {
    let mut full = vec!["--color", "never"];
    full.extend_from_slice(args);
    crate::process::host_command("jj", Some(Path::new(cwd)))
        .args(&full)
        .output()
}

async fn run_jj_command(project: &Project, args: &[&str]) -> ProjectOperationResult {
    let cmd_str = format!("jj {}", args.join(" "));
    let path = project.path.clone();
    let args_owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let project_id = project.id.clone();
    let project_name = project.name.clone();

    tokio::task::spawn_blocking(move || {
        match crate::process::host_command("jj", Some(Path::new(&path)))
            .args(&args_owned)
            .output()
        {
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
                        Some(format!("exit {code}"))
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
                error_message: Some(format!("failed to spawn jj: {e}")),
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

/// RFC-090 Amendment A1 §4: `detect_jj_conflict`'s own decision, pulled out
/// as a function of two plain values — no process, no `jj`, so this is
/// testable on every machine regardless of whether `jj` is installed.
/// `succeeded` is the run's own exit status; `stdout` is its output,
/// already trimmed. Only a *successful* run that prints exactly `true` or
/// `false` is an answer (RFC-090 §3/D5) — a `jj` that starts and then
/// fails, printing nothing, used to be read as `flag == false`, i.e. "no
/// conflict", which could let a release point be called ready for a
/// project whose conflict state could not actually be read.
fn classify_jj_conflict_output(
    succeeded: bool,
    stdout: &str,
) -> crate::model::status::ConflictStatus {
    let unavailable = || crate::model::status::ConflictStatus {
        has_conflict: false,
        conflict_count: None,
        detection_unavailable: true,
    };
    if !succeeded {
        return unavailable();
    }
    match stdout {
        "true" => crate::model::status::ConflictStatus {
            has_conflict: true,
            conflict_count: None,
            detection_unavailable: false,
        },
        "false" => crate::model::status::ConflictStatus {
            has_conflict: false,
            conflict_count: None,
            detection_unavailable: false,
        },
        _ => unavailable(),
    }
}

/// Detect jj conflict status for the working copy — runs `jj` and hands
/// its two relevant facts to [`classify_jj_conflict_output`]. Requires the
/// `jj` binary; when absent, or when `jj` ran but did not succeed, reads
/// as `detection_unavailable: true` so the UI shows "Unknown" rather than
/// a false "No conflict".
fn detect_jj_conflict(path: &str) -> crate::model::status::ConflictStatus {
    match run_jj(&["log", "-r", "@", "--no-graph", "-T", "conflict\n"], path) {
        Err(_) => classify_jj_conflict_output(false, ""),
        Ok(o) => classify_jj_conflict_output(
            o.status.success(),
            String::from_utf8_lossy(&o.stdout).trim(),
        ),
    }
}

// ---------------------------------------------------------------------------
// Read — via endringer-async (JjBackend → gix, no jj binary)
// ---------------------------------------------------------------------------

pub async fn read_status(project: &Project) -> ProjectStatus {
    let path = std::path::Path::new(&project.path);

    match AsyncRepository::open_jj(path).await {
        Err(e) => ProjectStatus {
            project_id: project.id.clone(),
            identity: RepositoryIdentity {
                path: project.path.clone(),
                vcs_kind: VcsKind::Jujutsu,
            },
            context: None,
            remote: Default::default(),
            working_tree: Default::default(),
            conflict: Default::default(),
            refreshed_at: Timestamp::now(),
            read_error: Some(format!("cannot open jj repository: {e}")),
        },
        Ok(repo) => {
            // RFC-073 Amendment A6 §2: `repository_info()` is `self.git.repository_info()`
            // unmodified for jj (`JjBackend`, endringer 0.33.4 `backend.rs`) — it reads
            // the same underlying git store `status_digest()` already failed against, so
            // the same unborn/unreadable distinction `git.rs` makes applies here too, via
            // the same shared helper.
            let digest = repo.status_digest().await.ok();
            let (context, head_read_error) = if let Some(d) = digest {
                (
                    Some(VcsContext {
                        label: d.current_branch.clone(),
                        branch: None,
                        jj_change_id: Some(d.last_commit_id.short()),
                        jj_bookmark: if d.current_branch.starts_with("(detached") {
                            None
                        } else {
                            Some(d.current_branch.clone())
                        },
                        is_detached: false,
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
                            branch: None,
                            jj_change_id: None,
                            jj_bookmark: Some(branch),
                            is_detached: false,
                            unborn: true,
                        }),
                        None,
                    ),
                    Err(reason) => (None, Some(reason.to_owned())),
                }
            };

            // Same fix as `git.rs::read_status` — a failed
            // working-tree read must never read as "nothing changed".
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

            let conflict = detect_jj_conflict(&project.path);

            ProjectStatus {
                project_id: project.id.clone(),
                identity: RepositoryIdentity {
                    path: project.path.clone(),
                    vcs_kind: VcsKind::Jujutsu,
                },
                context,
                remote: RemoteStatus::default(),
                working_tree,
                conflict,
                refreshed_at: Timestamp::now(),
                read_error: head_read_error.or(working_tree_read_error),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Context listing — via backend-async
// ---------------------------------------------------------------------------

pub async fn list_contexts(project: &Project) -> crate::model::status::ContextList {
    use crate::model::status::{ContextCandidate, ContextList, ContextTarget};

    let path = std::path::Path::new(&project.path);
    match AsyncRepository::open_jj(path).await {
        Err(e) => ContextList {
            project_id: project.id.clone(),
            vcs_kind: VcsKind::Jujutsu,
            candidates: vec![],
            warning: Some(e.to_string()),
        },
        Ok(repo) => {
            let current = repo
                .status_digest()
                .await
                .ok()
                .map(|d| d.last_commit_id.short())
                .unwrap_or_default();

            let mut candidates = Vec::new();

            // Bookmarks via local branches
            if let Ok(branches) = repo.local_branches().await {
                for b in branches {
                    candidates.push(ContextCandidate {
                        label: b.name.clone(),
                        target: ContextTarget::JjBookmark { name: b.name },
                        is_current: false,
                    });
                }
            }

            // Recent commits
            if let Ok(commits) = repo.list_commits().await {
                for c in commits.into_iter().take(20) {
                    let short = c.commit_id.short();
                    let label = if c.summary.is_empty() {
                        short.clone()
                    } else {
                        format!("{} {}", short, c.summary)
                    };
                    candidates.push(ContextCandidate {
                        label,
                        target: ContextTarget::JjChange { id: short.clone() },
                        is_current: short == current,
                    });
                }
            }

            candidates.sort_by(|a, b| b.is_current.cmp(&a.is_current).then(a.label.cmp(&b.label)));
            candidates.dedup_by(|a, b| a.target.display_target() == b.target.display_target());

            ContextList {
                project_id: project.id.clone(),
                vcs_kind: VcsKind::Jujutsu,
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
    _until_ref: Option<&str>,
) -> crate::model::changelog::ProjectCommits {
    use crate::model::changelog::{CommitEntry, ProjectCommits};

    let path = project.path.clone();
    let since = since_ref.to_owned();
    let pid = project.id.clone();
    let pname = project.name.clone();

    tokio::task::spawn_blocking(move || {
        // Use `jj log -r <bookmark>..@-` — ref-based, no timestamp ambiguity.
        // `..@-`, not `..@` (RFC-055 D1): see `recent_commits`'s doc comment
        // below for why `@`, jj's working-copy commit, must be excluded —
        // the same reasoning applies here unchanged, so it is not restated.
        let rev = format!("{since}..@-");
        let tmpl = concat!(
            "change_id.short(8)",
            r#" ++ "|" ++ description.first_line()"#,
            r#" ++ "|" ++ author.name()"#,
            r#" ++ "|" ++ committer.timestamp().format("%Y-%m-%dT%H:%M:%S+00:00")"#,
            r#" ++ "
""#,
        );
        let out = run_jj(&["log", "-r", &rev, "--no-graph", "-T", tmpl], &path);

        match out {
            Err(e) => ProjectCommits {
                project_id: pid,
                project_name: pname,
                since_ref: since,
                entries: vec![],
                error: Some(format!("jj not available: {e}")),
            },
            Ok(o) if !o.status.success() => {
                let stderr = String::from_utf8_lossy(&o.stderr).trim().to_owned();
                ProjectCommits {
                    project_id: pid,
                    project_name: pname,
                    since_ref: since,
                    entries: vec![],
                    error: Some(if stderr.is_empty() {
                        format!("jj log exited with code {:?}", o.status.code())
                    } else {
                        stderr
                    }),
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
                    project_id: pid,
                    project_name: pname,
                    since_ref: since,
                    entries,
                    error: None,
                }
            }
        }
    })
    .await
    .unwrap_or_else(|e| ProjectCommits {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        since_ref: since_ref.to_owned(),
        entries: vec![],
        error: Some(format!("task join: {e}")),
    })
}

/// RFC-039 D1/D7: the most recent `limit` commits, no since-ref.
///
/// **Verified against a real `jj 0.44.0` binary and real repositories**
/// (jj was not installed in this project's environment before this
/// handoff, so it was installed for this verification) — not inferred
/// from documentation alone, per D7's explicit requirement.
///
/// The revset is `..@-`, **not** `..@` — this is a deliberate, stated
/// difference from `log_since`'s `{since}..@` shape, not an oversight.
/// `@` is jj's working-copy commit, which always exists and is frequently
/// empty and description-less (jj auto-creates a new one after every
/// `jj commit`/`jj describe`). Confirmed directly: `jj log -r ..@ -n <N>`
/// on a real repo returns the empty working-copy commit as its *first*
/// entry, ahead of the real commits beneath it, and on a **brand-new
/// repository with zero real commits**, `..@` returns one spurious
/// empty/authorless entry while `..@-` (excluding the working copy,
/// starting from its parent) correctly returns nothing — the right input
/// for D5's "no commits yet" state. `git log -n <limit>` has no equivalent
/// of "the commit currently being written" to begin with, so `..@-` is the
/// revset that actually answers the same question `-n <limit>` answers for
/// git; `..@` would not.
pub async fn recent_commits(
    project: &Project,
    limit: usize,
) -> crate::model::changelog::RecentCommits {
    use crate::model::changelog::{CommitEntry, RecentCommits};

    let path = project.path.clone();
    let pid = project.id.clone();
    let limit = limit.to_string();

    tokio::task::spawn_blocking(move || {
        let tmpl = concat!(
            "change_id.short(8)",
            r#" ++ "|" ++ description.first_line()"#,
            r#" ++ "|" ++ author.name()"#,
            r#" ++ "|" ++ committer.timestamp().format("%Y-%m-%dT%H:%M:%S+00:00")"#,
            r#" ++ "
""#,
        );
        let out = run_jj(
            &["log", "-r", "..@-", "--no-graph", "-T", tmpl, "-n", &limit],
            &path,
        );

        match out {
            Err(e) => RecentCommits {
                project_id: pid,
                entries: vec![],
                error: Some(format!("jj not available: {e}")),
            },
            Ok(o) if !o.status.success() => {
                let stderr = String::from_utf8_lossy(&o.stderr).trim().to_owned();
                RecentCommits {
                    project_id: pid,
                    entries: vec![],
                    error: Some(if stderr.is_empty() {
                        format!("jj log exited with code {:?}", o.status.code())
                    } else {
                        stderr
                    }),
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
                    project_id: pid,
                    entries,
                    error: None,
                }
            }
        }
    })
    .await
    .unwrap_or_else(|e| RecentCommits {
        project_id: project.id.clone(),
        entries: vec![],
        error: Some(format!("task join: {e}")),
    })
}

// ---------------------------------------------------------------------------
// Write operations
// ---------------------------------------------------------------------------

pub async fn fetch(project: &Project) -> ProjectOperationResult {
    run_jj_command(project, &["git", "fetch"]).await
}

pub async fn smart_pull(
    project: &Project,
    _stash_dirty: bool,
) -> (ProjectOperationResult, Option<RecoveryHint>) {
    let fetch_res = fetch(project).await;
    if !fetch_res.success {
        let hint = RecoveryHint {
            project_id: project.id.clone(),
            situation: "jj git fetch failed".to_owned(),
            situation_kind: Some(RecoverySituation::FetchFailed),
            suggested_commands: vec![super::command_line::jj_command_line(
                &project.path,
                &["git", "fetch"],
            )],
            see_also: Some("https://jj-vcs.github.io/jj/latest/git-compatibility/".to_owned()),
        };
        return (fetch_res, Some(hint));
    }

    let conflict_st = detect_jj_conflict(&project.path);
    let has_conflict = conflict_st.has_conflict;

    let hint = if has_conflict {
        Some(RecoveryHint {
            project_id: project.id.clone(),
            situation: "jj detected conflict after fetch".to_owned(),
            situation_kind: Some(RecoverySituation::ChoiceNeededAfterUpdate),
            suggested_commands: vec![
                super::command_line::jj_command_line(&project.path, &["status"]),
                super::command_line::jj_command_line(&project.path, &["resolve"]),
            ],
            see_also: Some("https://jj-vcs.github.io/jj/latest/conflicts/".to_owned()),
        })
    } else {
        None
    };

    (fetch_res, hint)
}

pub async fn switch_context(
    project: &Project,
    target: &ContextTarget,
) -> (ProjectOperationResult, Option<RecoveryHint>) {
    let Some(target_text) = (match target {
        ContextTarget::JjBookmark { name } | ContextTarget::JjChange { id: name } => {
            Some(name.clone())
        }
        ContextTarget::Manual { vcs_kind, input } if *vcs_kind == VcsKind::Jujutsu => {
            Some(input.clone())
        }
        _ => None,
    }) else {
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
                error_message: Some("target is not a jj work area".to_owned()),
            },
            None,
        );
    };
    let result = run_jj_command(project, &["edit", &target_text]).await;
    let hint = if !result.success {
        Some(RecoveryHint {
            project_id: project.id.clone(),
            situation: format!("jj edit {} failed", target_text),
            situation_kind: Some(RecoverySituation::SwitchFailed),
            suggested_commands: vec![super::command_line::jj_command_line(
                &project.path,
                &["edit", &target_text],
            )],
            see_also: Some("https://jj-vcs.github.io/jj/latest/working-copy/".to_owned()),
        })
    } else {
        None
    };
    (result, hint)
}

pub async fn bookmark_create(project: &Project, name: &str) -> ProjectOperationResult {
    run_jj_command(project, &["bookmark", "create", name, "-r", "@"]).await
}

pub async fn bookmark_delete(project: &Project, name: &str) -> ProjectOperationResult {
    run_jj_command(project, &["bookmark", "delete", name]).await
}

/// RFC-090 §3/D5: `jj resolve --list` prints a conflicted file's path
/// **and then a description** on the same line (e.g. "2-sided conflict"),
/// so the previous `l.trim().to_owned()` over its whole output took that
/// description as part of the path — Resolve showed a wrong file name, and
/// the editor opened a file that did not exist. `jj`'s own exit code is
/// also not distinct between "no conflict" and "a real read problem"
/// there. `self.conflicted_files()`, jj 0.48's own commit-template-language
/// method (not a bare `conflicted_files(self)` call — a real `jj`, run on
/// this handoff's own branch, rejected that form outright: "Function
/// `conflicted_files` doesn't exist"), prints one path per line, relative
/// to the project's folder, with nothing else on the line — exactly what
/// this needs. A run that does not succeed becomes `read_error`, never a
/// silently-empty list.
fn jj_conflicted_files_template() -> &'static str {
    r#"self.conflicted_files().map(|f| f.path().display() ++ "\n").join("")"#
}

/// RFC-089 Amendment A4 §2: [`jj_conflicted_files_template`]'s own output,
/// one path per line, turned into [`crate::model::conflict::ConflictedFile`]s
/// — a name is never trimmed beyond the line terminator `str::lines`
/// already strips (Git's side does not trim either, since RFC-089
/// Amendment A3 §1; a name holding a leading or trailing space is rare but
/// real, and trimming it here would make `mark_resolved` act on a
/// different, non-existent name).
fn parse_conflicted_files_output(text: &str) -> Vec<crate::model::conflict::ConflictedFile> {
    use crate::model::conflict::{ConflictMarker, ConflictedFile};
    text.lines()
        .filter(|l| !l.is_empty())
        .map(|l| ConflictedFile {
            path: l.to_owned(),
            marker: ConflictMarker::BothModified,
        })
        .collect()
}

/// RFC-090 §4/D4: the command Resolve's own "Finish with:" shows for one
/// conflicted file, built the same way every other recovery/finishing
/// command is (`super::command_line`), never by hand. Re-exported at the
/// crate root for `knotra-app`'s `view/overlays/conflict.rs` — this is the
/// one place outside `knotra-vcs` that needs it. `Shell` is `pub(crate)`,
/// so this crate boundary is also where `Shell::current()` is actually
/// read — `knotra-app` cannot name `Shell` to pass it itself.
pub fn jj_resolve_file_command(folder: &str, relative_path: &str) -> String {
    super::command_line::jj_resolve_file_command(
        super::command_line::Shell::current(),
        folder,
        relative_path,
    )
}

pub async fn list_conflicted_files(
    project: &Project,
) -> crate::model::conflict::ProjectConflictDetail {
    use crate::model::conflict::ProjectConflictDetail;

    let path = project.path.clone();
    let project_id = project.id.clone();
    let project_name = project.name.clone();

    tokio::task::spawn_blocking(move || {
        match run_jj(
            &[
                "log",
                "-r",
                "@",
                "--no-graph",
                "-T",
                jj_conflicted_files_template(),
            ],
            &path,
        ) {
            Err(e) => ProjectConflictDetail {
                project_id,
                project_name,
                conflicted_files: vec![],
                read_error: Some(e.to_string()),
            },
            Ok(o) if !o.status.success() => ProjectConflictDetail {
                project_id,
                project_name,
                conflicted_files: vec![],
                read_error: Some(super::command_failure_text(
                    "jj log",
                    &o.stderr,
                    o.status.code(),
                )),
            },
            Ok(o) => {
                let text = String::from_utf8_lossy(&o.stdout);
                ProjectConflictDetail {
                    project_id,
                    project_name,
                    conflicted_files: parse_conflicted_files_output(&text),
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

/// Local jj bookmark names, one per line, via `jj bookmark list -T 'name ++
/// "\n"'` — exact names, never jj's human-readable listing (RFC-065
/// Amendment A1.2: `l.trim().starts_with(name)` made `v1` "already in use"
/// whenever `v10` or `v1.2` existed too). Deliberately **not** `-a`
/// (`--all-remotes`): the default listing already excludes an untracked
/// remote-tracking bookmark (one with no local counterpart), which must not
/// count as a local name; a *tracked* remote bookmark is, by jj's own
/// model, a real local name a new local bookmark of the same name would
/// collide with, and the default listing correctly includes those. Verified
/// against a real `jj 0.44.0` binary and real repositories — both the
/// untracked and the tracked case — not inferred from documentation alone.
fn local_bookmark_names(path: &str) -> std::io::Result<Vec<String>> {
    let output = run_jj(&["bookmark", "list", "-T", "name ++ \"\\n\""], path)?;
    if !output.status.success() {
        return Err(std::io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|l| l.trim().to_owned())
        .filter(|l| !l.is_empty())
        .collect())
}

pub async fn validate_for_freeze(
    project: &crate::model::project::Project,
    freeze_name: &str,
) -> crate::model::operation::FreezeValidationEntry {
    use crate::model::operation::{FreezeBlocker, FreezeValidationEntry};

    let path = std::path::Path::new(&project.path).to_path_buf();
    let name = freeze_name.to_owned();
    let project_id_err = project.id.clone();
    let project_name_err = project.name.clone();
    let project = project.clone();

    tokio::task::spawn_blocking(move || {
        use endringer_core::backend::VcsBackend;

        let backend = match endringer_jj::JjBackend::open(&path) {
            Ok(b) => b,
            Err(e) => {
                return FreezeValidationEntry::unreadable(
                    project.id.clone(),
                    project.name.clone(),
                    format!("cannot open repository: {e}"),
                );
            }
        };

        let is_dirty = match backend.is_dirty() {
            Ok(d) => d,
            Err(e) => {
                return FreezeValidationEntry::unreadable(
                    project.id.clone(),
                    project.name.clone(),
                    format!("could not read working-copy state: {e}"),
                );
            }
        };

        // RFC-065 Amendment A1.1: "detection unavailable" becomes
        // `Unreadable`, not folded into `UnresolvedConflict` as it was
        // before this RFC — a release could otherwise be readied on a
        // conflict check that never actually ran.
        let conflict_status = detect_jj_conflict(path.to_str().unwrap_or(""));
        if conflict_status.detection_unavailable {
            return FreezeValidationEntry::unreadable(
                project.id.clone(),
                project.name.clone(),
                "could not determine conflict state: jj log failed".to_owned(),
            );
        }

        let bookmark_names = match local_bookmark_names(path.to_str().unwrap_or("")) {
            Ok(names) => names,
            Err(e) => {
                return FreezeValidationEntry::unreadable(
                    project.id.clone(),
                    project.name.clone(),
                    format!("could not list bookmarks: {e}"),
                );
            }
        };
        let name_in_use = bookmark_names.iter().any(|n| n == &name);

        let mut blockers = vec![];
        if conflict_status.has_conflict {
            blockers.push(FreezeBlocker::UnresolvedConflict);
        }
        if is_dirty {
            blockers.push(FreezeBlocker::UncommittedChanges);
        }
        if name_in_use {
            blockers.push(FreezeBlocker::NameInUse);
        }

        FreezeValidationEntry {
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            // Jujutsu snapshots new files automatically — no untracked-file
            // note to give (RFC-065 non-goal).
            notes: vec![],
            blockers,
        }
    })
    .await
    .unwrap_or_else(|e| {
        FreezeValidationEntry::unreadable(
            project_id_err,
            project_name_err,
            format!("task join error: {e}"),
        )
    })
}

#[cfg(test)]
mod tests;

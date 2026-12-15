//! `VcsAdapter` — the single entry-point used by the GUI layer.

use std::path::Path;

use crate::model::{
    conflict::{GitOperation, OperationInProgress},
    operation::{ProjectOperationOutcome, ProjectOperationResult, RecoveryHint, RecoverySituation},
    project::Project,
    status::{ContextTarget, ProjectStatus, VcsKind, WorkspaceStatus},
    workspace::Workspace,
};

use super::{git, jj};

// ---------------------------------------------------------------------------
// VCS detection
// ---------------------------------------------------------------------------

pub async fn detect_vcs_kind(path: &Path) -> Option<VcsKind> {
    crate::scan::project_kind_at(path)
}

// ---------------------------------------------------------------------------
// VcsAdapter
// ---------------------------------------------------------------------------

pub struct VcsAdapter;

impl VcsAdapter {
    // --- Read ---

    pub async fn read_project_status(project: &Project) -> ProjectStatus {
        let kind = detect_vcs_kind(Path::new(&project.path)).await;
        match kind {
            Some(VcsKind::Git) => git::read_status(project).await,
            Some(VcsKind::Jujutsu) => jj::read_status(project).await,
            None => ProjectStatus {
                project_id: project.id.clone(),
                identity: crate::model::status::RepositoryIdentity {
                    path: project.path.clone(),
                    vcs_kind: VcsKind::Git,
                },
                context: None,
                remote: Default::default(),
                working_tree: Default::default(),
                conflict: Default::default(),
                refreshed_at: jiff::Timestamp::now(),
                read_error: Some(format!("no Git or jj repository at {}", project.path)),
            },
        }
    }

    pub async fn read_workspace_status(
        workspace: &Workspace,
        max_concurrent: usize,
    ) -> WorkspaceStatus {
        use std::sync::Arc;
        use tokio::sync::Semaphore;

        let sem = Arc::new(Semaphore::new(max_concurrent));
        let mut handles = Vec::with_capacity(workspace.projects.len());

        for project in &workspace.projects {
            let project = project.clone();
            let sem = Arc::clone(&sem);
            handles.push(tokio::spawn(async move {
                let _permit = sem.acquire().await.expect("semaphore open");
                VcsAdapter::read_project_status(&project).await
            }));
        }

        let mut statuses = Vec::with_capacity(handles.len());
        for h in handles {
            match h.await {
                Ok(s) => statuses.push(s),
                Err(e) => tracing::error!("project status task panicked: {e}"),
            }
        }

        WorkspaceStatus {
            projects: statuses,
            last_refresh: Some(jiff::Timestamp::now()),
        }
    }

    // --- Write: fetch ---

    pub async fn fetch(project: &Project) -> ProjectOperationResult {
        let kind = detect_vcs_kind(Path::new(&project.path)).await;
        match kind {
            Some(VcsKind::Git) => git::fetch(project).await,
            Some(VcsKind::Jujutsu) => jj::fetch(project).await,
            None => ProjectOperationResult {
                project_id: project.id.clone(),
                project_name: Some(project.name.clone()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec![],
                stdout: String::new(),
                stderr: String::new(),
                exit_code: None,
                error_message: Some(format!("no repository at {}", project.path)),
            },
        }
    }

    // --- Write: smart pull ---

    /// Execute a Smart Pull for one project.
    ///
    /// Returns the operation result and an optional recovery hint.
    pub async fn smart_pull(
        project: &Project,
        stash_dirty: bool,
    ) -> (ProjectOperationResult, Option<RecoveryHint>) {
        let kind = detect_vcs_kind(Path::new(&project.path)).await;
        match kind {
            Some(VcsKind::Git) => git::smart_pull(project, stash_dirty).await,
            Some(VcsKind::Jujutsu) => jj::smart_pull(project, stash_dirty).await,
            None => (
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
                    error_message: Some(format!("no repository at {}", project.path)),
                },
                None,
            ),
        }
    }
}

impl VcsAdapter {
    // --- Context listing ---

    /// List all switchable context candidates for a project (branches / change-sets).
    pub async fn list_contexts(project: &Project) -> crate::model::status::ContextList {
        let kind = detect_vcs_kind(Path::new(&project.path)).await;
        match kind {
            Some(VcsKind::Git) => git::list_contexts(project).await,
            Some(VcsKind::Jujutsu) => jj::list_contexts(project).await,
            None => crate::model::status::ContextList {
                project_id: project.id.clone(),
                vcs_kind: VcsKind::Git,
                candidates: Vec::new(),
                warning: Some(format!("no repository at {}", project.path)),
            },
        }
    }

    // --- Context switch ---

    /// Switch the working context of a repository.
    pub async fn switch_context(
        project: &Project,
        target: &ContextTarget,
    ) -> (
        crate::model::operation::ProjectOperationResult,
        Option<crate::model::operation::RecoveryHint>,
    ) {
        let kind = detect_vcs_kind(Path::new(&project.path)).await;
        if let Some(kind) = kind
            && target.vcs_kind() != kind
        {
            return (
                crate::model::operation::ProjectOperationResult {
                    project_id: project.id.clone(),
                    project_name: Some(project.name.clone()),
                    outcome: ProjectOperationOutcome::Failed,
                    success: false,
                    skip_reason: None,
                    commands_executed: vec![],
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: None,
                    error_message: Some("context target does not match repository type".to_owned()),
                },
                None,
            );
        }
        match kind {
            Some(VcsKind::Git) => git::switch_context(project, target).await,
            Some(VcsKind::Jujutsu) => jj::switch_context(project, target).await,
            None => (
                crate::model::operation::ProjectOperationResult {
                    project_id: project.id.clone(),
                    project_name: Some(project.name.clone()),
                    outcome: ProjectOperationOutcome::Failed,
                    success: false,
                    skip_reason: None,
                    commands_executed: vec![],
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: None,
                    error_message: Some(format!("no repository at {}", project.path)),
                },
                None,
            ),
        }
    }
}

impl VcsAdapter {
    // --- Freezer: validate ---

    /// Validate the selected projects before a freeze.
    ///
    /// Only projects in `selection` are opened or checked (RFC-065 D1): an
    /// unselected project is never part of this freeze, so there is nothing
    /// to validate it against and nothing to tell the user about it.
    /// Iterates `projects` in workspace order, so `entries` preserves that
    /// order too. Runs all validations concurrently with the standard
    /// semaphore cap.
    pub async fn validate_freeze(
        projects: &[crate::model::project::Project],
        selection: &std::collections::HashSet<crate::model::project::ProjectId>,
        freeze_name: &str,
        max_concurrent: usize,
    ) -> crate::model::operation::FreezeValidation {
        use std::sync::Arc;
        use tokio::sync::Semaphore;

        let sem = Arc::new(Semaphore::new(max_concurrent));
        let name = freeze_name.to_owned();

        let selected: Vec<_> = projects
            .iter()
            .filter(|p| selection.contains(&p.id))
            .cloned()
            .collect();

        let mut handles = Vec::with_capacity(selected.len());
        for project in &selected {
            let project = project.clone();
            let sem = Arc::clone(&sem);
            let name = name.clone();

            handles.push(tokio::spawn(async move {
                let _permit = sem.acquire().await.expect("open");
                let kind = detect_vcs_kind(std::path::Path::new(&project.path)).await;
                match kind {
                    Some(VcsKind::Git) => git::validate_for_freeze(&project, &name).await,
                    Some(VcsKind::Jujutsu) => jj::validate_for_freeze(&project, &name).await,
                    None => crate::model::operation::FreezeValidationEntry::unreadable(
                        project.id.clone(),
                        project.name.clone(),
                        format!("no repository at {}", project.path),
                    ),
                }
            }));
        }

        let entries = collect_freeze_entries(&selected, handles).await;

        crate::model::operation::FreezeValidation {
            freeze_name: freeze_name.to_owned(),
            entries,
        }
    }

    // --- Freezer: execute (with rollback) ---

    /// Execute the freeze: tag/bookmark creation with automatic rollback on failure.
    ///
    /// Projects are processed in order. If any fails, all previously tagged
    /// projects are rolled back. Rollback failures are recorded but do not
    /// prevent subsequent rollback attempts.
    pub async fn execute_freeze(
        projects: &[crate::model::project::Project],
        validation: &crate::model::operation::FreezeValidation,
    ) -> crate::model::operation::FreezeResult {
        VcsAdapter::execute_freeze_with_message(projects, validation, None).await
    }

    /// Execute the freeze with an optional Git tag annotation message.
    ///
    /// The message is used for Git annotated tags. jj bookmarks do not carry
    /// this note and are created with the bookmark name only.
    pub async fn execute_freeze_with_message(
        projects: &[crate::model::project::Project],
        validation: &crate::model::operation::FreezeValidation,
        message: Option<&str>,
    ) -> crate::model::operation::FreezeResult {
        use crate::model::operation::{
            FreezeOutcome, FreezeProjectResult, FreezeResult, RecoveryHint,
        };

        let freeze_name = &validation.freeze_name;
        let message = message.map(str::trim).filter(|message| !message.is_empty());

        // RFC-081 D4/S3: a name the field's own check refuses is refused
        // here too, before any project is touched — defense in depth,
        // independent of whatever validated the name on the way in, so
        // no caller can tag one project with a refused name and then
        // need a rollback at all.
        if crate::model::release_point_name::release_point_name_problem(freeze_name).is_some() {
            let project_results = validation
                .entries
                .iter()
                .map(|entry| FreezeProjectResult {
                    project_id: entry.project_id.clone(),
                    project_name: entry.project_name.clone(),
                    success: false,
                    commands_executed: vec![],
                    stdout: String::new(),
                    stderr: String::new(),
                    rollback_attempted: false,
                    rollback_succeeded: None,
                    recovery_hint: Some(RecoveryHint {
                        project_id: entry.project_id.clone(),
                        situation: "the release name was refused before any command ran".to_owned(),
                        situation_kind: Some(RecoverySituation::ReleasePointNotSaved),
                        suggested_commands: vec![],
                        see_also: None,
                    }),
                    error_message: Some(
                        "the release name was refused before any command ran".to_owned(),
                    ),
                })
                .collect();
            return FreezeResult {
                freeze_name: freeze_name.clone(),
                project_results,
                outcome: FreezeOutcome::RolledBack,
            };
        }

        // Only process projects that are included and not blocked.
        let ready_entries: Vec<_> = validation.entries.iter().filter(|e| e.ready()).collect();

        if ready_entries.is_empty() {
            return FreezeResult {
                freeze_name: freeze_name.clone(),
                project_results: Vec::new(),
                outcome: FreezeOutcome::NothingDone,
            };
        }

        let project_map: std::collections::HashMap<_, _> =
            projects.iter().map(|p| (p.id.clone(), p)).collect();

        let mut completed: Vec<FreezeProjectResult> = Vec::new();
        let mut failed = false;

        // --- Execute in order ---
        for entry in &ready_entries {
            let project = match project_map.get(&entry.project_id) {
                Some(p) => *p,
                None => {
                    failed = true;
                    completed.push(FreezeProjectResult {
                        project_id: entry.project_id.clone(),
                        project_name: entry.project_name.clone(),
                        success: false,
                        commands_executed: vec![],
                        stdout: String::new(),
                        stderr: String::new(),
                        rollback_attempted: false,
                        rollback_succeeded: None,
                        // RFC-081 D2: every failed Save release point carries
                        // a step — "project not found" has no more specific
                        // case of its own, so it takes the generic default.
                        recovery_hint: Some(RecoveryHint {
                            project_id: entry.project_id.clone(),
                            situation: "project not found".to_owned(),
                            situation_kind: Some(RecoverySituation::ReleasePointNotSaved),
                            suggested_commands: vec![],
                            see_also: None,
                        }),
                        error_message: Some("project not found".to_owned()),
                    });
                    break;
                }
            };

            let kind = detect_vcs_kind(std::path::Path::new(&project.path)).await;
            let result = match kind {
                Some(VcsKind::Git) => match message {
                    Some(message) => git::tag_create_annotated(project, freeze_name, message).await,
                    None => git::tag_create(project, freeze_name).await,
                },
                Some(VcsKind::Jujutsu) => jj::bookmark_create(project, freeze_name).await,
                None => crate::model::operation::ProjectOperationResult {
                    project_id: project.id.clone(),
                    project_name: Some(project.name.clone()),
                    outcome: ProjectOperationOutcome::Failed,
                    success: false,
                    skip_reason: None,
                    commands_executed: vec![],
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: None,
                    error_message: Some(format!("no repository at {}", project.path)),
                },
            };

            let success = result.success;
            // RFC-081 D2: every failed Save release point carries a step —
            // `tag_create`/`bookmark_create` (and the no-repository case
            // above) have no more specific case of their own, so a failure
            // here takes the generic default.
            let recovery_hint = (!success).then(|| RecoveryHint {
                project_id: project.id.clone(),
                situation: "could not save a release point for this project".to_owned(),
                situation_kind: Some(RecoverySituation::ReleasePointNotSaved),
                suggested_commands: vec![],
                see_also: None,
            });
            completed.push(FreezeProjectResult {
                project_id: project.id.clone(),
                project_name: entry.project_name.clone(),
                success,
                commands_executed: result.commands_executed,
                stdout: result.stdout,
                stderr: result.stderr,
                rollback_attempted: false,
                rollback_succeeded: None,
                recovery_hint,
                error_message: result.error_message,
            });

            if !success {
                failed = true;
                break;
            }
        }

        if !failed {
            return FreezeResult {
                freeze_name: freeze_name.clone(),
                project_results: completed,
                outcome: FreezeOutcome::Success,
            };
        }

        // --- Rollback: delete tags/bookmarks already created ---
        let succeeded_ids: Vec<_> = completed
            .iter()
            .filter(|r| r.success)
            .map(|r| r.project_id.clone())
            .collect();

        let mut any_rollback_failed = false;

        for res in completed.iter_mut() {
            if !succeeded_ids.contains(&res.project_id) {
                continue;
            }

            let project = match project_map.get(&res.project_id) {
                Some(p) => *p,
                None => {
                    res.rollback_attempted = true;
                    res.rollback_succeeded = Some(false);
                    any_rollback_failed = true;
                    continue;
                }
            };

            let kind = detect_vcs_kind(std::path::Path::new(&project.path)).await;
            let rb = match kind {
                Some(VcsKind::Git) => git::tag_delete(project, freeze_name).await,
                Some(VcsKind::Jujutsu) => jj::bookmark_delete(project, freeze_name).await,
                None => crate::model::operation::ProjectOperationResult {
                    project_id: project.id.clone(),
                    project_name: Some(project.name.clone()),
                    outcome: ProjectOperationOutcome::Failed,
                    success: false,
                    skip_reason: None,
                    commands_executed: vec![],
                    stdout: String::new(),
                    stderr: String::new(),
                    exit_code: None,
                    error_message: Some("no repository".to_owned()),
                },
            };

            res.rollback_attempted = true;
            res.rollback_succeeded = Some(rb.success);

            if !rb.success {
                any_rollback_failed = true;
                let cmd = match kind {
                    Some(VcsKind::Jujutsu) => super::command_line::jj_command_line(
                        &project.path,
                        &["bookmark", "delete", freeze_name],
                    ),
                    _ => super::command_line::git_command_line(
                        &project.path,
                        &["tag", "-d", freeze_name],
                    ),
                };
                res.recovery_hint = Some(RecoveryHint {
                    project_id: project.id.clone(),
                    situation: format!(
                        "rollback failed — tag/bookmark '{}' may still exist on this project",
                        freeze_name
                    ),
                    situation_kind: Some(RecoverySituation::ReleasePointNotRemoved),
                    suggested_commands: vec![cmd],
                    see_also: None,
                });
            }
        }

        FreezeResult {
            freeze_name: freeze_name.clone(),
            project_results: completed,
            outcome: if any_rollback_failed {
                FreezeOutcome::RollbackFailed
            } else {
                FreezeOutcome::RolledBack
            },
        }
    }
}

/// Awaits each handle in `handles` and turns it into one
/// [`crate::model::operation::FreezeValidationEntry`] each — **one entry
/// per project handed to it, in the order handed** (`projects` and
/// `handles` must be the same length, in the same order). A task that
/// fails to join (panics) becomes an `Unreadable` entry for that project,
/// carrying the join error, rather than silently dropping the project from
/// the check (RFC-065 D4) — `validate_freeze`'s predecessor used `if let
/// Ok(e) = h.await`, which is exactly what let a selected project vanish
/// from the ready check with no trace.
async fn collect_freeze_entries(
    projects: &[crate::model::project::Project],
    handles: Vec<tokio::task::JoinHandle<crate::model::operation::FreezeValidationEntry>>,
) -> Vec<crate::model::operation::FreezeValidationEntry> {
    let mut entries = Vec::with_capacity(handles.len());
    for (project, handle) in projects.iter().zip(handles) {
        let entry = match handle.await {
            Ok(entry) => entry,
            Err(e) => crate::model::operation::FreezeValidationEntry::unreadable(
                project.id.clone(),
                project.name.clone(),
                format!("task join error: {e}"),
            ),
        };
        entries.push(entry);
    }
    entries
}

impl VcsAdapter {
    // --- Conflict resolution ---

    pub async fn list_conflicted_files(
        project: &Project,
    ) -> crate::model::conflict::ProjectConflictDetail {
        let kind = detect_vcs_kind(Path::new(&project.path)).await;
        match kind {
            Some(VcsKind::Git) => git::list_conflicted_files(project).await,
            Some(VcsKind::Jujutsu) => jj::list_conflicted_files(project).await,
            None => crate::model::conflict::ProjectConflictDetail {
                project_id: project.id.clone(),
                project_name: project.name.clone(),
                conflicted_files: vec![],
                read_error: Some(format!("no repository at {}", project.path)),
            },
        }
    }

    pub async fn mark_resolved(
        project: &Project,
        file_path: &str,
    ) -> crate::model::operation::ProjectOperationResult {
        let kind = detect_vcs_kind(Path::new(&project.path)).await;
        match kind {
            Some(VcsKind::Git) => git::mark_resolved(project, file_path).await,
            _ => crate::model::operation::ProjectOperationResult {
                project_id: project.id.clone(),
                project_name: Some(project.name.clone()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec![],
                stdout: String::new(),
                stderr: String::new(),
                exit_code: None,
                error_message: Some("mark-resolved only supported for Git".to_owned()),
            },
        }
    }

    /// Replaced by [`Self::stop_in_progress`], which stops whichever
    /// operation is actually in progress (merge, cherry-pick, revert,
    /// rebase or `am`) instead of always running `git merge --abort` — the
    /// wrong command whenever the repository is not in the middle of a
    /// merge (RFC-026, Task 146). Stays for this release only, going in
    /// `knotra-vcs`'s next API-breaking release, together with
    /// `SmartPullPlan::is_noop`.
    #[deprecated(
        since = "0.38.0",
        note = "use `stop_in_progress`, which stops whichever operation is actually in progress instead of always running `git merge --abort`"
    )]
    pub async fn abort_merge(project: &Project) -> crate::model::operation::ProjectOperationResult {
        let kind = detect_vcs_kind(Path::new(&project.path)).await;
        match kind {
            Some(VcsKind::Git) => git::abort_merge(project).await,
            _ => crate::model::operation::ProjectOperationResult {
                project_id: project.id.clone(),
                project_name: Some(project.name.clone()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec![],
                stdout: String::new(),
                stderr: String::new(),
                exit_code: None,
                error_message: Some("abort-merge only supported for Git".to_owned()),
            },
        }
    }

    /// Every Git operation in progress for `project` (RFC-026, Task 146).
    /// `#[non_exhaustive]`-returning: see [`GitOperation`]'s own doc comment
    /// for the git-source citations behind each variant. Jujutsu has no
    /// equivalent "in progress, abortable by a fixed command" state (its
    /// conflicts live as first-class values in the working copy, not as
    /// per-operation marker files) — it always returns none, as does an
    /// unregistered or unreadable path.
    pub async fn operations_in_progress(project: &Project) -> Vec<GitOperation> {
        let kind = detect_vcs_kind(Path::new(&project.path)).await;
        match kind {
            Some(VcsKind::Git) => git::operations_in_progress(project),
            _ => Vec::new(),
        }
    }

    /// Like [`Self::operations_in_progress`], but each operation also
    /// carries its [`OperationStage`] (RFC-077 Amendment A1, Review 349
    /// F1): whether it is stopped at a step (a marker file present,
    /// `--abort` fully undoes it) or between two of its own steps (only the
    /// sequencer's own todo list still names it — a step is already
    /// committed, so `--abort` cannot fully undo it). Jujutsu and an
    /// unrecognised path return none, as [`Self::operations_in_progress`]
    /// does.
    pub async fn operations_in_progress_detailed(project: &Project) -> Vec<OperationInProgress> {
        let kind = detect_vcs_kind(Path::new(&project.path)).await;
        match kind {
            Some(VcsKind::Git) => git::operations_in_progress_detailed(project),
            _ => Vec::new(),
        }
    }

    /// Stop whichever single Git operation is in progress (RFC-026,
    /// Task 146). **Never guesses**: with more than one operation in
    /// progress (for example, a cherry-pick stopped inside a rebase), this
    /// runs nothing and fails, naming them; with none in progress, it also
    /// runs nothing and fails. Jujutsu and an unrecognised path fail the
    /// same way `abort_merge` always did for them.
    pub async fn stop_in_progress(
        project: &Project,
    ) -> crate::model::operation::ProjectOperationResult {
        let kind = detect_vcs_kind(Path::new(&project.path)).await;
        match kind {
            Some(VcsKind::Git) => git::stop_in_progress(project).await,
            _ => crate::model::operation::ProjectOperationResult {
                project_id: project.id.clone(),
                project_name: Some(project.name.clone()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec![],
                stdout: String::new(),
                stderr: String::new(),
                exit_code: None,
                error_message: Some("stop-in-progress only supported for Git".to_owned()),
            },
        }
    }

    // --- Changelog ---

    pub async fn collect_changelog(
        projects: &[Project],
        since_ref: &str,
        max_concurrent: usize,
    ) -> crate::model::changelog::ChangelogDraft {
        use std::sync::Arc;
        use tokio::sync::Semaphore;

        let sem = Arc::new(Semaphore::new(max_concurrent));
        let since = since_ref.to_owned();
        let mut handles = Vec::new();

        for project in projects {
            let project = project.clone();
            let sem = Arc::clone(&sem);
            let since = since.clone();
            handles.push(tokio::spawn(async move {
                let _permit = sem.acquire().await.expect("open");
                let kind = detect_vcs_kind(Path::new(&project.path)).await;
                match kind {
                    Some(VcsKind::Git) => git::log_since(&project, &since, None).await,
                    Some(VcsKind::Jujutsu) => jj::log_since(&project, &since, None).await,
                    None => crate::model::changelog::ProjectCommits {
                        project_id: project.id.clone(),
                        project_name: project.name.clone(),
                        since_ref: since,
                        entries: vec![],
                        error: Some(format!("no repository at {}", project.path)),
                    },
                }
            }));
        }

        let mut project_commits = Vec::with_capacity(handles.len());
        for h in handles {
            if let Ok(c) = h.await {
                project_commits.push(c);
            }
        }

        crate::model::changelog::ChangelogDraft {
            release_name: since_ref.to_owned(),
            generated_at: jiff::Timestamp::now(),
            projects: project_commits,
        }
    }

    // --- Topology ---

    /// Scan registered projects for Cargo.toml manifests and build a dependency graph.
    pub async fn scan_topology(projects: &[Project]) -> crate::model::topology::DependencyGraph {
        use crate::model::topology::{DependencyEdge, DependencyGraph, parse_cargo_toml};
        use std::collections::HashMap;

        // Build crate-name → ProjectId map first.
        let mut name_to_id: HashMap<String, crate::model::project::ProjectId> = HashMap::new();
        let mut edges = Vec::new();

        for project in projects {
            // Try Cargo.toml in the project root.
            let cargo_path = format!("{}/Cargo.toml", project.path);
            let Ok(manifest) = parse_cargo_toml(&cargo_path) else {
                continue;
            };

            if let Some(ref pkg_name) = manifest.package_name {
                name_to_id.insert(pkg_name.clone(), project.id.clone());
            }

            for dep in &manifest.dependencies {
                edges.push(DependencyEdge {
                    from_project_id: project.id.clone(),
                    from_project_name: project.name.clone(),
                    to_project_name: dep.name.clone(),
                    version_req: dep.version_req.clone(),
                    is_path_dep: dep.is_path,
                });
            }
        }

        // Only keep edges where `to_project_name` is a known registered project.
        let known_names: std::collections::HashSet<String> = projects
            .iter()
            .map(|p| p.name.clone())
            .chain(name_to_id.keys().cloned())
            .collect();

        edges.retain(|e| known_names.contains(&e.to_project_name));
        DependencyGraph { edges }
    }

    /// List all tags in a project (for the changelog "since" selector).
    pub async fn list_tags(project: &Project) -> Vec<String> {
        git::list_tags_blocking(&project.path).await
    }
}

impl VcsAdapter {
    /// Push a tag to the remote (`git push origin <tag>`).
    pub async fn push_tag(
        project: &Project,
        tag_name: &str,
    ) -> crate::model::operation::ProjectOperationResult {
        let kind = detect_vcs_kind(std::path::Path::new(&project.path)).await;
        match kind {
            Some(VcsKind::Git) => git::push_tags(project, tag_name).await,
            _ => crate::model::operation::ProjectOperationResult {
                project_id: project.id.clone(),
                project_name: Some(project.name.clone()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec![],
                stdout: String::new(),
                stderr: String::new(),
                exit_code: None,
                error_message: Some("push_tag only supported for Git".to_owned()),
            },
        }
    }

    /// Check whether the repository path still exists on disk.
    pub fn repo_exists(project: &Project) -> bool {
        crate::scan::project_kind_at(std::path::Path::new(&project.path)).is_some()
    }
}

impl VcsAdapter {
    // --- Tag management ---

    /// Create a tag or jj bookmark, with an optional annotation message.
    ///
    /// `message = None` → lightweight tag (same as [`VcsAdapter::create_tag`]).  
    /// `message = Some(s)` → annotated tag with message `s` (Git only;
    ///   ignored silently for jj bookmarks).
    pub async fn create_tag_with_message(
        project: &Project,
        tag_name: &str,
        message: Option<&str>,
    ) -> crate::model::operation::ProjectOperationResult {
        // RFC-081 D4/S3: refuse a name the field's own check refuses
        // before running any command — the same defense-in-depth
        // `execute_freeze_with_message` applies, for a caller that
        // reaches this function directly.
        if let Some(problem) =
            crate::model::release_point_name::release_point_name_problem(tag_name)
        {
            return crate::model::operation::ProjectOperationResult {
                project_id: project.id.clone(),
                project_name: Some(project.name.clone()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec![],
                stdout: String::new(),
                stderr: String::new(),
                exit_code: None,
                error_message: Some(format!(
                    "release name {tag_name:?} refused before any command ran: {:?}",
                    problem.message_key()
                )),
            };
        }

        let kind = detect_vcs_kind(std::path::Path::new(&project.path)).await;
        match (kind, message) {
            (Some(VcsKind::Git), Some(msg)) => {
                git::tag_create_annotated(project, tag_name, msg).await
            }
            (Some(VcsKind::Git), None) => git::tag_create(project, tag_name).await,
            (Some(VcsKind::Jujutsu), _) => jj::bookmark_create(project, tag_name).await,
            (None, _) => crate::model::operation::ProjectOperationResult {
                project_id: project.id.clone(),
                project_name: Some(project.name.clone()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec![],
                stdout: String::new(),
                stderr: String::new(),
                exit_code: None,
                error_message: Some(format!("no repository at {}", project.path)),
            },
        }
    }

    /// Create a tag at HEAD for the given project.
    ///
    /// For Git this creates a lightweight tag (`git tag <name>`).
    /// For jj this creates a bookmark (`jj bookmark create <name> -r @`).
    pub async fn create_tag(
        project: &Project,
        tag_name: &str,
    ) -> crate::model::operation::ProjectOperationResult {
        VcsAdapter::create_tag_with_message(project, tag_name, None).await
    }

    /// Delete a tag / bookmark for the given project.
    ///
    /// For Git: `git tag -d <name>`.
    /// For jj: `jj bookmark delete <name>`.
    pub async fn delete_tag(
        project: &Project,
        tag_name: &str,
    ) -> crate::model::operation::ProjectOperationResult {
        let kind = detect_vcs_kind(std::path::Path::new(&project.path)).await;
        match kind {
            Some(VcsKind::Git) => git::tag_delete(project, tag_name).await,
            Some(VcsKind::Jujutsu) => jj::bookmark_delete(project, tag_name).await,
            None => crate::model::operation::ProjectOperationResult {
                project_id: project.id.clone(),
                project_name: Some(project.name.clone()),
                outcome: ProjectOperationOutcome::Failed,
                success: false,
                skip_reason: None,
                commands_executed: vec![],
                stdout: String::new(),
                stderr: String::new(),
                exit_code: None,
                error_message: Some(format!("no repository at {}", project.path)),
            },
        }
    }

    /// Collect commits between `since_ref` and `until_ref` (default HEAD).
    ///
    /// This is the public entry-point for changelog generation.
    /// Use `VcsAdapter::collect_changelog` for bulk multi-project collection.
    pub async fn log_since(
        project: &Project,
        since_ref: &str,
        until_ref: Option<&str>,
    ) -> crate::model::changelog::ProjectCommits {
        let kind = detect_vcs_kind(std::path::Path::new(&project.path)).await;
        match kind {
            Some(VcsKind::Git) => git::log_since(project, since_ref, until_ref).await,
            Some(VcsKind::Jujutsu) => jj::log_since(project, since_ref, until_ref).await,
            None => crate::model::changelog::ProjectCommits {
                project_id: project.id.clone(),
                project_name: project.name.clone(),
                since_ref: since_ref.to_owned(),
                entries: vec![],
                error: Some(format!("no repository at {}", project.path)),
            },
        }
    }

    /// The most recent `limit` commits, no since-ref (RFC-039 D1) — the
    /// project detail panel's "Recent commits" section. `log_since` cannot
    /// answer this query; see `git::recent_commits`/`jj::recent_commits`
    /// for the two VCS invocations, including D7's stated jj revset choice.
    pub async fn recent_commits(
        project: &Project,
        limit: usize,
    ) -> crate::model::changelog::RecentCommits {
        let kind = detect_vcs_kind(std::path::Path::new(&project.path)).await;
        match kind {
            Some(VcsKind::Git) => git::recent_commits(project, limit).await,
            Some(VcsKind::Jujutsu) => jj::recent_commits(project, limit).await,
            None => crate::model::changelog::RecentCommits {
                project_id: project.id.clone(),
                entries: vec![],
                error: Some(format!("no repository at {}", project.path)),
            },
        }
    }
}

impl VcsAdapter {
    /// List stash entries for a Git project.
    ///
    /// Returns an empty list for jj (jj uses a different stash model)
    /// and for non-existent repositories.
    pub async fn stash_entries(project: &Project) -> Vec<crate::model::status::StashEntry> {
        let kind = detect_vcs_kind(std::path::Path::new(&project.path)).await;
        match kind {
            Some(VcsKind::Git) => git::stash_entries(project).await,
            _ => Vec::new(),
        }
    }

    /// Return detailed working-tree status (staged / unstaged / untracked).
    ///
    /// Powered by gix via `endringer-git`. Fully replaces the
    /// `git status --porcelain` CLI fallback for the counts in dashboard cards.
    pub async fn worktree_status(
        project: &Project,
    ) -> Option<endringer_core::types::WorktreeStatus> {
        use endringer_async::AsyncRepository;
        let path = std::path::Path::new(&project.path);
        match detect_vcs_kind(path).await {
            Some(VcsKind::Git) => AsyncRepository::open(path)
                .await
                .ok()?
                .worktree_status()
                .await
                .ok(),
            Some(VcsKind::Jujutsu) => AsyncRepository::open_jj(path)
                .await
                .ok()?
                .worktree_status()
                .await
                .ok(),
            None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        operation::{FreezeBlocker, FreezeValidationEntry},
        project::{Project, ProjectId},
    };

    fn ready_entry(project_id: ProjectId, project_name: &str) -> FreezeValidationEntry {
        FreezeValidationEntry {
            project_id,
            project_name: project_name.to_owned(),
            notes: Vec::new(),
            blockers: Vec::new(),
        }
    }

    /// RFC-065 D4/R6: a task that fails to join must still yield an entry
    /// for its project, carrying the join error — never silently dropped,
    /// which is what `validate_freeze`'s predecessor did with `if let
    /// Ok(e) = h.await { entries.push(e) }`. Seen to fail first against a
    /// faithful copy of that old logic (see the review request for the
    /// captured failure) before trusting `collect_freeze_entries` against
    /// it.
    #[tokio::test]
    async fn a_panicking_task_still_yields_one_entry_per_project() {
        let ok_project = Project::new("ok-project", "/does/not/matter");
        let panics_project = Project::new("panics-project", "/does/not/matter");
        let projects = vec![ok_project.clone(), panics_project.clone()];

        let ok_id = ok_project.id.clone();
        let handles: Vec<tokio::task::JoinHandle<FreezeValidationEntry>> = vec![
            tokio::spawn(async move { ready_entry(ok_id, "ok-project") }),
            tokio::spawn(async move { panic!("synthetic join failure for the D4/R6 test") }),
        ];

        let entries = collect_freeze_entries(&projects, handles).await;

        assert_eq!(
            entries.len(),
            2,
            "one entry per project handed in, even when a task panics"
        );
        assert_eq!(entries[0].project_name, "ok-project");
        assert!(!entries[0].is_blocked());

        assert_eq!(entries[1].project_name, "panics-project");
        assert_eq!(entries[1].blockers.len(), 1);
        match &entries[1].blockers[0] {
            FreezeBlocker::Unreadable { reason } => {
                assert!(
                    reason.contains("task join error"),
                    "reason should name the join error, got: {reason}"
                );
            }
            other => panic!("expected Unreadable, got {other:?}"),
        }
    }

    /// RFC-080 D1's own real-run proof: a release-point-undo command, built
    /// through the new `-C`-based code path for a folder containing both a
    /// space and a `'`, actually deletes the tag when run through the
    /// platform's own shell — even with that shell's cwd set to somewhere
    /// else entirely, proving `-C` (not the invoking shell's `cd` state)
    /// is what decides which repository the command acts on.
    #[test]
    fn release_point_undo_command_deletes_the_tag_from_any_cwd() {
        let base = tempfile::tempdir().expect("create base tempdir");
        let repo = base.path().join("it's a repo with spaces");
        std::fs::create_dir(&repo).expect("create repo folder");
        let elsewhere = base.path().join("elsewhere");
        std::fs::create_dir(&elsewhere).expect("create unrelated cwd folder");

        let nonexistent_global_gitconfig = base.path().join("no-such-gitconfig");
        let run_git = |args: &[&str]| {
            let status = crate::process::host_command("git", Some(&repo))
                .args(args)
                .env("GIT_CONFIG_GLOBAL", &nonexistent_global_gitconfig)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_AUTHOR_NAME", "Test")
                .env("GIT_AUTHOR_EMAIL", "test@test.local")
                .env("GIT_COMMITTER_NAME", "Test")
                .env("GIT_COMMITTER_EMAIL", "test@test.local")
                .status()
                .expect("git command failed to spawn");
            assert!(status.success(), "git {args:?} failed in {repo:?}");
        };
        run_git(&["init", "-b", "main"]);
        std::fs::write(repo.join("README.md"), "# test\n").unwrap();
        run_git(&["add", "README.md"]);
        run_git(&["commit", "-m", "initial"]);
        run_git(&["tag", "v1"]);

        let folder = repo.to_str().expect("repo path is valid UTF-8");
        let command = crate::vcs::command_line::git_command_line(folder, &["tag", "-d", "v1"]);
        assert!(command.starts_with("git -C"));
        assert!(!command.contains("cd "));
        assert!(!command.contains("&&"));

        let output = crate::process::host_command(
            if cfg!(windows) { "powershell" } else { "sh" },
            Some(&elsewhere),
        )
        .args(if cfg!(windows) {
            vec!["-NoProfile", "-NonInteractive", "-Command", &command]
        } else {
            vec!["-c", &command]
        })
        .env("GIT_CONFIG_GLOBAL", &nonexistent_global_gitconfig)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("shell failed to spawn");
        assert!(
            output.status.success(),
            "running {command:?} from {elsewhere:?} failed: stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );

        let list = crate::process::host_command("git", Some(&repo))
            .args(["tag", "--list"])
            .env("GIT_CONFIG_GLOBAL", &nonexistent_global_gitconfig)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .expect("git tag --list failed to spawn");
        let tags = String::from_utf8_lossy(&list.stdout);
        assert!(
            !tags.contains("v1"),
            "tag v1 should be gone after running the undo command, still present: {tags:?}"
        );
    }

    /// RFC-081 D2: Save release point's "project not found" failure path
    /// (the entry's own project id is not in `projects`) carries a step —
    /// it has no more specific situation of its own, so it takes the
    /// generic `release_point_not_saved` default.
    #[tokio::test]
    async fn a_missing_project_carries_a_release_point_not_saved_step() {
        use crate::model::operation::{FreezeOutcome, FreezeValidationEntry, RecoverySituation};

        let missing_id = ProjectId::new();
        let validation = crate::model::operation::FreezeValidation {
            freeze_name: "v1".to_owned(),
            entries: vec![FreezeValidationEntry {
                project_id: missing_id.clone(),
                project_name: "missing-project".to_owned(),
                notes: Vec::new(),
                blockers: Vec::new(),
            }],
        };

        let result = super::VcsAdapter::execute_freeze_with_message(&[], &validation, None).await;

        // Nothing succeeded, so there is nothing to roll back — this is
        // `execute_freeze_with_message`'s own existing outcome for that
        // shape, not a new RFC-081 behaviour.
        assert_eq!(result.outcome, FreezeOutcome::RolledBack);
        assert_eq!(result.project_results.len(), 1);
        let project_result = &result.project_results[0];
        assert!(!project_result.success);
        let hint = project_result
            .recovery_hint
            .as_ref()
            .expect("a failed Save release point must carry a step");
        assert_eq!(
            hint.situation_kind,
            Some(RecoverySituation::ReleasePointNotSaved)
        );
    }

    /// RFC-081 D2: a project with no repository at its path (so Save
    /// release point's own `tag_create`/`bookmark_create` is never even
    /// reached) still carries a step — same generic default.
    #[tokio::test]
    async fn a_project_with_no_repository_carries_a_release_point_not_saved_step() {
        use crate::model::operation::{FreezeOutcome, RecoverySituation};

        let dir = tempfile::tempdir().expect("create tempdir");
        let project = Project::new("not-a-repo", dir.path().to_str().unwrap());
        let validation = crate::model::operation::FreezeValidation {
            freeze_name: "v1".to_owned(),
            entries: vec![ready_entry(project.id.clone(), "not-a-repo")],
        };

        let result = super::VcsAdapter::execute_freeze_with_message(
            std::slice::from_ref(&project),
            &validation,
            None,
        )
        .await;

        assert_eq!(result.outcome, FreezeOutcome::RolledBack);
        assert_eq!(result.project_results.len(), 1);
        let project_result = &result.project_results[0];
        assert!(!project_result.success);
        let hint = project_result
            .recovery_hint
            .as_ref()
            .expect("a failed Save release point must carry a step");
        assert_eq!(
            hint.situation_kind,
            Some(RecoverySituation::ReleasePointNotSaved)
        );
    }
}

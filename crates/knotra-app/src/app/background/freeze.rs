//! Freeze/tag background completions (RFC-041 D1, Stage 3): tag-push
//! completion, available-tags loading, freeze validation, and freeze
//! execution — plus the two helpers only freeze execution's push offer
//! needs (RFC-041 D3).

use iced::Task;
use knotra_vcs::{
    FreezeResult, FreezeValidation, OperationId, VcsKind, model::operation::ProjectOperationOutcome,
};

use super::{persist_log, shared};
use crate::{
    message::Message,
    state::{AppState, OperationLeaseId, PendingTagPush, freezer::FreezerPhase},
};

fn git_push_offer_for_freeze(
    state: &AppState,
    result: &knotra_vcs::FreezeResult,
) -> Option<(String, Vec<knotra_vcs::ProjectId>)> {
    if result.outcome != knotra_vcs::FreezeOutcome::Success {
        return None;
    }

    let ids: Vec<_> = result
        .project_results
        .iter()
        .filter(|r| r.success && project_is_git_for_push(state, &r.project_id))
        .map(|r| r.project_id.clone())
        .collect();

    (!ids.is_empty()).then(|| (result.freeze_name.clone(), ids))
}

fn project_is_git_for_push(state: &AppState, project_id: &knotra_vcs::ProjectId) -> bool {
    if let Some(status) = state.workspace_status.as_ref().and_then(|ws| {
        ws.projects
            .iter()
            .find(|status| &status.project_id == project_id)
    }) {
        return status.identity.vcs_kind == VcsKind::Git;
    }

    let Some(project) = shared::find_project(state, project_id) else {
        return false;
    };
    let path = std::path::Path::new(&project.path);
    !path.join(".jj").is_dir() && path.join(".git").exists()
}

/// Task 144 §3: the tag-push status sentence, split out as a plain-string
/// function so a test can assert the whole sentence directly for both the
/// success and the partial-failure branch.
pub(crate) fn tag_push_status_text(
    state: &AppState,
    success_count: usize,
    fail_count: usize,
) -> String {
    if fail_count == 0 {
        let template = state.t(if success_count == 1 {
            "plain.release.shared_count_singular"
        } else {
            "plain.release.shared_count_plural"
        });
        let n = crate::placeholders::group_thousands(success_count as u64);
        crate::placeholders::fill(template, &[("n", n.as_str())])
    } else {
        let done = crate::placeholders::group_thousands(success_count as u64);
        let failed = crate::placeholders::group_thousands(fail_count as u64);
        crate::placeholders::fill(
            state.t("plain.release.share_failed_count"),
            &[("done", done.as_str()), ("failed", failed.as_str())],
        )
    }
}

pub(super) fn tag_push_completed(
    state: &mut AppState,
    lease_id: OperationLeaseId,
    success_count: usize,
    fail_count: usize,
) -> Task<Message> {
    if !state.operation_interlock.release_if_matches(lease_id) {
        return Task::none();
    }
    state.pending_tag_push = None;
    state.status_bar = Some(tag_push_status_text(state, success_count, fail_count));
    Task::none()
}

pub(super) fn freeze_validation_done(
    state: &mut AppState,
    lease_id: OperationLeaseId,
    validation: FreezeValidation,
) -> Task<Message> {
    if !matches!(
        state.freezer.phase,
        FreezerPhase::Validating {
            lease_id: active_lease
        } if active_lease == lease_id
    ) {
        return Task::none();
    }
    if !state.operation_interlock.release_if_matches(lease_id) {
        return Task::none();
    }
    // RFC-044 D1: computed here, once, from this validation's freeze
    // selection — not the whole workspace, and not re-derived at render
    // time from a separately-stored map that could disagree with it.
    let (impact_warnings, topology_checked) = state.topology.warnings_for(&validation);
    state.freezer.impact_warnings = impact_warnings;
    state.freezer.topology_checked = topology_checked;
    state.freezer.phase = FreezerPhase::ValidationReady(validation);
    Task::none()
}

pub(super) fn freeze_execution_done(
    state: &mut AppState,
    lease_id: OperationLeaseId,
    result: FreezeResult,
) -> Task<Message> {
    if !state.operation_interlock.release_if_matches(lease_id) {
        return Task::none();
    }
    use knotra_vcs::model::operation::{OperationKind, OperationLog, OperationResult};

    let started_at = state
        .freezer
        .execution_started_at
        .take()
        .unwrap_or_else(jiff::Timestamp::now);
    let finished_at = jiff::Timestamp::now();

    // Build per-project entries for the operation log. RFC-081 D1: the
    // one place the result and the step meet for Save release point —
    // same rule as the other two operations. This is also where a
    // rollback-undo failure (D5 `release_point_not_removed`) is caught:
    // `r.success` stays `true` (the tag *was* created), but a step means
    // Failed regardless, same as `shared::apply_recovery_result_rule`'s
    // own doc comment explains.
    // RFC-081 Amendment A2 §2: `per_project` and `hints` are built from
    // the very same fallback-applied pair for each row — a Failed row
    // that reached here with no hint at all (none of
    // `execute_freeze_with_message`'s own sites built one) gets the
    // generic `release_point_not_saved` default instead of staying
    // stepless, and that synthesised hint must reach `op_log.
    // recovery_hints` too, not just raise `outcome` and then be
    // discarded. A cleanly rolled-back row's own `success` stays `true`
    // (only `rollback_attempted`/`rollback_succeeded` change), so its
    // `effective_outcome` is never `Failed` here and the fallback never
    // touches it; a rollback-*failed* row already carries
    // `release_point_not_removed`, so `hint.is_some()` short-circuits
    // before the fallback is even considered — both of Amendment A2's
    // named exemptions hold without being checked for separately.
    let per_project_and_hints: Vec<_> = result
        .project_results
        .iter()
        .map(|r| {
            let result = knotra_vcs::model::operation::ProjectOperationResult {
                project_id: r.project_id.clone(),
                project_name: Some(r.project_name.clone()),
                outcome: ProjectOperationOutcome::from_success(r.success),
                success: r.success,
                skip_reason: None,
                commands_executed: r.commands_executed.clone(),
                stdout: r.stdout.clone(),
                stderr: r.stderr.clone(),
                exit_code: None,
                error_message: if r.success {
                    None
                } else {
                    Some("freeze failed".to_owned())
                },
            };
            shared::apply_recovery_result_rule(
                result,
                r.recovery_hint.clone(),
                knotra_vcs::RecoverySituation::ReleasePointNotSaved,
            )
        })
        .collect();

    let per_project: Vec<_> = per_project_and_hints
        .iter()
        .map(|(result, _)| result.clone())
        .collect();

    let hints: Vec<_> = per_project_and_hints
        .into_iter()
        .filter_map(|(_, hint)| hint)
        .collect();

    let op_log = OperationLog {
        result: OperationResult {
            operation_id: OperationId::new(),
            kind: OperationKind::Freeze,
            started_at,
            finished_at,
            per_project,
            rollback_attempted: result.project_results.iter().any(|r| r.rollback_attempted),
            rollback_succeeded: {
                let any_rb = result.project_results.iter().any(|r| r.rollback_attempted);
                if any_rb {
                    Some(
                        result
                            .project_results
                            .iter()
                            .filter(|r| r.rollback_attempted)
                            .all(|r| r.rollback_succeeded == Some(true)),
                    )
                } else {
                    None
                }
            },
        },
        recovery_hints: hints,
    };
    persist_log(&op_log, state);

    let push_offer = git_push_offer_for_freeze(state, &result);
    state.freezer.phase = FreezerPhase::Done(result);

    state.pending_tag_push = push_offer.map(|(freeze_name, project_ids)| PendingTagPush {
        freeze_name,
        project_ids,
        is_pushing: false,
    });
    Task::none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;

    /// Task 144 §3: the tag-push status sentence, whole, in both
    /// languages and both the success and partial-failure branch —
    /// replaces a join whose English never resolved "project(s)." to
    /// either form, and whose Japanese had a doubled space before the
    /// failure count.
    #[test]
    fn tag_push_status_text_is_one_whole_sentence_in_both_languages() {
        let en = AppState::new(AppConfig::default());
        assert_eq!(
            tag_push_status_text(&en, 1, 0),
            "Release point shared — 1 project."
        );
        assert_eq!(
            tag_push_status_text(&en, 3, 0),
            "Release point shared — 3 projects."
        );
        assert_eq!(
            tag_push_status_text(&en, 2, 1),
            "Release point sharing: 2 done, 1 failed."
        );

        let mut ja = AppState::new(AppConfig::default());
        ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
        assert_eq!(
            tag_push_status_text(&ja, 3, 0),
            "リリースポイントを共有しました — 3 件。"
        );
        assert_eq!(
            tag_push_status_text(&ja, 2, 1),
            "リリースポイントの共有：2 件完了、1 件失敗。"
        );
    }
}

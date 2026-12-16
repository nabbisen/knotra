use crate::view::time;

/// Task 113, re-pointed by Task 120 §1: this file's own two inline
/// directive strings — a recent operation's `started_at` and a recent
/// commit's `entry.date` — read here exactly as the real call sites
/// spell them (`%m/%d %H:%M` and `%Y-%m-%d %H:%M`), now through
/// `time::format` itself (not a bare `strftime`, which the real call
/// sites no longer use) with a fixed zone, Asia/Tokyo, so this stays
/// deterministic regardless of whichever zone runs the test. Fixed
/// instant: 1_709_528_767 = 2024-03-04T05:06:07Z — 2024-03-04 14:06 in
/// Tokyo (UTC+9, no DST), the same conversion `view/time.rs`'s own
/// tests already prove generally; this only pins which pattern each
/// real call site passes.
#[test]
fn recent_operation_timestamp_format_is_stable() {
    let ts = jiff::Timestamp::from_second(1_709_528_767).unwrap();
    let tz = jiff::tz::TimeZone::get("Asia/Tokyo").expect("Asia/Tokyo must be in the tzdb");
    assert_eq!(time::format(ts, Some(&tz), "%m/%d %H:%M"), "03/04 14:06");
}

#[test]
fn recent_commit_date_format_is_stable() {
    let ts = jiff::Timestamp::from_second(1_709_528_767).unwrap();
    let tz = jiff::tz::TimeZone::get("Asia/Tokyo").expect("Asia/Tokyo must be in the tzdb");
    assert_eq!(
        time::format(ts, Some(&tz), "%Y-%m-%d %H:%M"),
        "2024-03-04 14:06"
    );
}

/// RFC-073 A8 handoff Amendment A4 §2 (Review 373 S2), strengthened by
/// Amendment A5 §2 (Review 374 T2): a project whose own operation
/// succeeded, in a run that then rolled it back, must never get this
/// panel's success badge — its own `success: true` field is not the
/// last word, the run's own rollback fields are. Rolled back is
/// `Tone::Info` specifically (Amendment A5 §1, Review 374 T1: info, not
/// danger, so a red row is always one that needs acting on); a project
/// whose own rollback failed is `Tone::Danger`, since that one really
/// does need acting on.
#[test]
fn recent_operation_badge_for_a_rolled_back_project_is_not_success() {
    use knotra_ui::widget::Tone;
    use knotra_vcs::ProjectId;
    use knotra_vcs::model::operation::{
        OperationId, OperationKind, OperationLog, OperationResult, ProjectOperationOutcome,
        ProjectOperationResult, RecoveryHint, RecoverySituation,
    };

    fn project_result(id: ProjectId) -> ProjectOperationResult {
        ProjectOperationResult {
            project_id: id,
            project_name: Some("svc".to_owned()),
            outcome: ProjectOperationOutcome::Succeeded,
            success: true,
            skip_reason: None,
            commands_executed: vec!["git tag v1.0.0".to_owned()],
            stdout: String::new(),
            stderr: String::new(),
            exit_code: Some(0),
            error_message: None,
        }
    }

    let id = ProjectId::new();
    let now = jiff::Timestamp::now();
    let log = OperationLog {
        result: OperationResult {
            operation_id: OperationId::new(),
            kind: OperationKind::Freeze,
            started_at: now,
            finished_at: now,
            per_project: vec![project_result(id.clone())],
            rollback_attempted: true,
            rollback_succeeded: Some(true),
        },
        recovery_hints: Vec::new(),
    };

    let (tone, _glyph) = super::recent_operation_badge(&log, &id);
    assert_ne!(
        tone,
        Tone::Success,
        "a rolled-back project's own operation succeeded, but the run undid it"
    );
    assert_eq!(
        tone,
        Tone::Info,
        "a rolled-back project's badge must be the info tone, not danger"
    );

    let failed_id = ProjectId::new();
    let rollback_failed_log = OperationLog {
        result: OperationResult {
            operation_id: OperationId::new(),
            kind: OperationKind::Freeze,
            started_at: now,
            finished_at: now,
            per_project: vec![project_result(failed_id.clone())],
            rollback_attempted: true,
            rollback_succeeded: Some(false),
        },
        recovery_hints: vec![RecoveryHint {
            project_id: failed_id.clone(),
            situation: "rollback failed".to_owned(),
            situation_kind: Some(RecoverySituation::ReleasePointNotRemoved),
            suggested_commands: vec!["git tag -d v1.0.0".to_owned()],
            see_also: None,
        }],
    };
    let (tone, _glyph) = super::recent_operation_badge(&rollback_failed_log, &failed_id);
    assert_eq!(
        tone,
        Tone::Danger,
        "a project whose own rollback failed must get the danger badge"
    );
}

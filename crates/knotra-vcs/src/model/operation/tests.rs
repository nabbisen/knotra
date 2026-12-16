use super::*;

#[test]
fn retry_exclusion_code_survives_operation_log_json_round_trip() {
    let reason = RetryExclusionReason::ProjectPathMissing;
    let now = Timestamp::now();
    let log = OperationLog {
        result: OperationResult {
            operation_id: OperationId::new(),
            kind: OperationKind::Fetch,
            started_at: now,
            finished_at: now,
            per_project: vec![ProjectOperationResult {
                project_id: ProjectId::new(),
                project_name: Some("test-project".to_owned()),
                outcome: ProjectOperationOutcome::Skipped,
                success: true,
                skip_reason: Some(reason.code().to_owned()),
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

    let json = serde_json::to_string(&log).expect("serialize operation log");
    let decoded: OperationLog = serde_json::from_str(&json).expect("deserialize operation log");
    assert_eq!(
        decoded.result.per_project[0]
            .skip_reason
            .as_deref()
            .and_then(RetryExclusionReason::from_code),
        Some(reason)
    );
}

/// Task 144 §3: `SmartPullSkipReason`'s own `code()`/`from_code()`
/// pair, the same stable-code round trip the test above already
/// covers for `RetryExclusionReason` — every variant's code resolves
/// back to itself, and no variant's code collides with another's.
#[test]
fn every_smart_pull_skip_reason_code_round_trips() {
    let all = [
        SmartPullSkipReason::Deselected,
        SmartPullSkipReason::NoUpstream,
        SmartPullSkipReason::Conflict,
        SmartPullSkipReason::MissingStatus,
        SmartPullSkipReason::ProjectNotFound,
    ];
    let mut codes = std::collections::HashSet::new();
    for reason in &all {
        assert!(
            codes.insert(reason.code()),
            "duplicate code: {}",
            reason.code()
        );
        assert_eq!(
            SmartPullSkipReason::from_code(reason.code()),
            Some(reason.clone())
        );
    }
    assert_eq!(
        SmartPullSkipReason::from_code("retry:project_path_missing"),
        None
    );
}

fn sample_project_operation_result(project_name: Option<String>) -> ProjectOperationResult {
    ProjectOperationResult {
        project_id: ProjectId::new(),
        project_name,
        outcome: ProjectOperationOutcome::Succeeded,
        success: true,
        skip_reason: None,
        commands_executed: vec!["git fetch".to_owned()],
        stdout: String::new(),
        stderr: String::new(),
        exit_code: Some(0),
        error_message: None,
    }
}

/// Task 103: a new result's `project_name` survives a JSON round trip —
/// the common case, any log written from this version of knotra on.
#[test]
fn project_name_round_trips_when_present() {
    let result = sample_project_operation_result(Some("dirty-1".to_owned()));

    let json = serde_json::to_string(&result).expect("serialize");
    let decoded: ProjectOperationResult = serde_json::from_str(&json).expect("deserialize");

    assert_eq!(decoded.project_name.as_deref(), Some("dirty-1"));
}

/// Task 103: a log JSON written before this field existed has no
/// `project_name` key at all — `#[serde(default)]` must still load it
/// as `None`, not fail to parse and not invent an empty string.
#[test]
fn a_log_without_the_project_name_key_loads_as_none() {
    let result = sample_project_operation_result(None);
    let mut json = serde_json::to_value(&result).expect("serialize to value");
    // `project_name: None` is already omitted by `skip_serializing_if`
    // (confirmed by this assertion, not assumed), so removing it again
    // here is a no-op in practice — kept anyway so this test still
    // proves the loading behaviour even if that attribute is ever
    // dropped by accident.
    assert!(
        json.get("project_name").is_none(),
        "a None project_name must already be omitted, not written as null"
    );
    json.as_object_mut().expect("object").remove("project_name");

    let decoded: ProjectOperationResult =
        serde_json::from_value(json).expect("deserialize a pre-Task-103 record");

    assert_eq!(decoded.project_name, None);
}

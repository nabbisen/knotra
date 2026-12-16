use knotra_vcs::{ConflictMarker, ConflictedFile, ProjectConflictDetail, ProjectId};

#[test]
fn conflict_detail_resolved_when_no_files() {
    let detail = ProjectConflictDetail {
        project_id: ProjectId::new(),
        project_name: "svc".to_owned(),
        conflicted_files: vec![],
        read_error: None,
    };
    assert!(detail.is_resolved());
}

#[test]
fn conflict_detail_not_resolved_with_files() {
    let detail = ProjectConflictDetail {
        project_id: ProjectId::new(),
        project_name: "svc".to_owned(),
        conflicted_files: vec![ConflictedFile {
            path: "src/lib.rs".to_owned(),
            marker: ConflictMarker::BothModified,
        }],
        read_error: None,
    };
    assert!(!detail.is_resolved());
    assert_eq!(detail.file_count(), 1);
}

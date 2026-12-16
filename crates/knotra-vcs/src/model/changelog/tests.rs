use super::*;
use crate::model::project::ProjectId;

fn make_entry(hash: &str, subject: &str) -> CommitEntry {
    CommitEntry {
        hash: hash.to_owned(),
        subject: subject.to_owned(),
        author: "Author".to_owned(),
        date: Timestamp::now(),
    }
}

#[test]
fn markdown_includes_project_name_and_commits() {
    let draft = ChangelogDraft {
        release_name: "v1.0.0".to_owned(),
        generated_at: Timestamp::now(),
        projects: vec![ProjectCommits {
            project_id: ProjectId::new(),
            project_name: "api-server".to_owned(),
            since_ref: "v0.9.0".to_owned(),
            entries: vec![make_entry("abcdef12", "Add rate limiting")],
            error: None,
        }],
    };
    let md = draft.to_markdown();
    assert!(md.contains("## api-server"));
    assert!(md.contains("Add rate limiting"));
    assert!(md.contains("v1.0.0"));
}

#[test]
fn markdown_skips_empty_projects() {
    let draft = ChangelogDraft {
        release_name: "v2.0.0".to_owned(),
        generated_at: Timestamp::now(),
        projects: vec![ProjectCommits {
            project_id: ProjectId::new(),
            project_name: "unchanged-lib".to_owned(),
            since_ref: "v1.9.0".to_owned(),
            entries: vec![],
            error: None,
        }],
    };
    let md = draft.to_markdown();
    assert!(!md.contains("## unchanged-lib"));
}

#[test]
fn total_commits_sums_all_projects() {
    let draft = ChangelogDraft {
        release_name: "v1.0.0".to_owned(),
        generated_at: Timestamp::now(),
        projects: vec![
            ProjectCommits {
                project_id: ProjectId::new(),
                project_name: "a".to_owned(),
                since_ref: "v0.9.0".to_owned(),
                entries: vec![make_entry("aaa", "x"), make_entry("bbb", "y")],
                error: None,
            },
            ProjectCommits {
                project_id: ProjectId::new(),
                project_name: "b".to_owned(),
                since_ref: "v0.9.0".to_owned(),
                entries: vec![make_entry("ccc", "z")],
                error: None,
            },
        ],
    };
    assert_eq!(draft.total_commits(), 3);
}

/// Task 113: the chrono -> jiff move must not change the generated
/// line's own byte output. Fixed instant: 1_709_528_767 =
/// 2024-03-04T05:06:07Z (`date -u -d @1709528767`).
#[test]
fn to_markdown_generated_at_format_is_stable() {
    let draft = ChangelogDraft {
        release_name: "v1.0.0".to_owned(),
        generated_at: Timestamp::from_second(1_709_528_767).unwrap(),
        projects: Vec::new(),
    };
    assert!(
        draft
            .to_markdown()
            .contains("_Generated 2024-03-04 05:06 UTC_"),
        "{}",
        draft.to_markdown()
    );
}

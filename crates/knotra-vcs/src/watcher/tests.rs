use super::*;
use crate::model::project::ProjectId;
use std::io::Write;

fn make_temp_git_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let git = dir.path().join(".git");
    std::fs::create_dir(&git).unwrap();
    // Create HEAD sentinel.
    let mut head = std::fs::File::create(git.join("HEAD")).unwrap();
    writeln!(head, "ref: refs/heads/main").unwrap();
    // Create index sentinel.
    std::fs::File::create(git.join("index")).unwrap();
    // Create refs sentinel dir.
    std::fs::create_dir(git.join("refs")).unwrap();
    dir
}

#[test]
fn first_poll_establishes_baseline_no_events() {
    let dir = make_temp_git_repo();
    let id = ProjectId::new();
    let mut poller = FsPoller::default();
    let projects = vec![(id, dir.path().to_string_lossy().to_string())];
    let events = poller.poll(&projects);
    assert!(events.is_empty(), "first poll must not emit events");
}

#[test]
fn second_poll_no_change_no_events() {
    let dir = make_temp_git_repo();
    let id = ProjectId::new();
    let path = dir.path().to_string_lossy().to_string();
    let mut poller = FsPoller::default();
    let projects = vec![(id.clone(), path.clone())];
    poller.poll(&projects); // baseline
    let events = poller.poll(&projects);
    assert!(events.is_empty(), "no change → no events");
}

#[test]
fn modified_sentinel_triggers_event() {
    let dir = make_temp_git_repo();
    let id = ProjectId::new();
    let path = dir.path().to_string_lossy().to_string();
    let mut poller = FsPoller::default();
    let projects = vec![(id.clone(), path.clone())];
    poller.poll(&projects); // baseline

    // Touch HEAD (simulate a commit or branch switch).
    // Sleep briefly to ensure mtime changes on filesystems with 1-second resolution.
    std::thread::sleep(std::time::Duration::from_millis(50));
    let head_path = dir.path().join(".git").join("HEAD");
    {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&head_path)
            .unwrap();
        writeln!(f, "ref: refs/heads/feature/x").unwrap();
    }
    // Force mtime update via touch.
    filetime::set_file_mtime(&head_path, filetime::FileTime::now()).unwrap();

    let events = poller.poll(&projects);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].project_id, id);
}

#[test]
fn prune_removes_stale_snapshots() {
    let dir = make_temp_git_repo();
    let id = ProjectId::new();
    let path = dir.path().to_string_lossy().to_string();
    let mut poller = FsPoller::default();
    let projects = vec![(id.clone(), path)];
    poller.poll(&projects); // establishes snapshot
    assert!(poller.snapshots.contains_key(&id));

    poller.prune(&[]);
    assert!(poller.snapshots.is_empty());
}

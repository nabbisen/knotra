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

// ---------------------------------------------------------------------------
// RFC-089 Amendment A4 §1: Jujutsu, with hand-made folders (no real `jj`).
// ---------------------------------------------------------------------------

/// A `.jj` repository with one operation head already present, `heads` at
/// `.jj/repo/op_heads/heads` directly (no further work area).
fn make_temp_jj_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let jj = dir.path().join(".jj");
    std::fs::create_dir(&jj).unwrap();
    std::fs::create_dir(jj.join("working_copy")).unwrap();
    std::fs::create_dir_all(heads_dir(&jj)).unwrap();
    std::fs::File::create(heads_dir(&jj).join("abcdef1234567890")).unwrap();
    dir
}

fn heads_dir(jj_dir: &std::path::Path) -> PathBuf {
    jj_dir.join("repo").join("op_heads").join("heads")
}

/// The cause this amendment fixes: every jj command that looks at the
/// working copy creates and removes `working_copy.lock` inside
/// `.jj/working_copy`, which also moves that folder's own mtime — the old
/// watcher (mtime of `.jj/working_copy`) saw this as a change on every
/// read, not only on a real one. This test must fail before the change.
#[test]
fn jj_working_copy_lock_and_mtime_are_not_watched() {
    let dir = make_temp_jj_repo();
    let id = ProjectId::new();
    let path = dir.path().to_string_lossy().to_string();
    let mut poller = FsPoller::default();
    let projects = vec![(id.clone(), path.clone())];
    poller.poll(&projects); // baseline

    let working_copy = dir.path().join(".jj").join("working_copy");
    let lock = working_copy.join("working_copy.lock");
    std::fs::File::create(&lock).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));
    filetime::set_file_mtime(&working_copy, filetime::FileTime::now()).unwrap();
    std::fs::remove_file(&lock).unwrap();

    let events = poller.poll(&projects);
    assert!(
        events.is_empty(),
        "a working_copy.lock appearing and going, and .jj/working_copy's own \
         mtime moving, must never be watched"
    );
}

/// jj itself writes a file named `lock` in `op_heads/heads` — it must never
/// be counted as an operation head.
#[test]
fn jj_lock_file_in_op_heads_is_not_counted_as_a_head() {
    let dir = make_temp_jj_repo();
    let id = ProjectId::new();
    let path = dir.path().to_string_lossy().to_string();
    let mut poller = FsPoller::default();
    let projects = vec![(id.clone(), path.clone())];
    poller.poll(&projects); // baseline

    let heads = heads_dir(&dir.path().join(".jj"));
    std::fs::File::create(heads.join("lock")).unwrap();
    let events = poller.poll(&projects);
    assert!(
        events.is_empty(),
        "a lock file appearing must not be a head"
    );

    std::fs::remove_file(heads.join("lock")).unwrap();
    let events = poller.poll(&projects);
    assert!(
        events.is_empty(),
        "a lock file going must not be a head either"
    );
}

/// One head replaced by another — real jj behaviour on an actual change
/// (the old head is abandoned, a new one recorded): exactly one event,
/// then rest.
#[test]
fn jj_op_head_replaced_is_one_event_then_rest() {
    let dir = make_temp_jj_repo();
    let id = ProjectId::new();
    let path = dir.path().to_string_lossy().to_string();
    let mut poller = FsPoller::default();
    let projects = vec![(id.clone(), path.clone())];
    poller.poll(&projects); // baseline: {abcdef1234567890}

    let heads = heads_dir(&dir.path().join(".jj"));
    std::fs::remove_file(heads.join("abcdef1234567890")).unwrap();
    std::fs::File::create(heads.join("1111111111111111")).unwrap();

    let events = poller.poll(&projects);
    assert_eq!(events.len(), 1, "a replaced head is one event");

    let events = poller.poll(&projects);
    assert!(events.is_empty(), "then rest — nothing changed since");
}

/// `.jj/repo` as a **file** holding a path *relative* to `.jj` itself — the
/// shape a further jj work area (`jj workspace add`) uses.
#[test]
fn jj_repo_as_a_file_with_a_relative_path_sees_new_heads() {
    let dir = tempfile::tempdir().unwrap();
    let jj = dir.path().join(".jj");
    std::fs::create_dir(&jj).unwrap();
    std::fs::create_dir(jj.join("working_copy")).unwrap();
    std::fs::create_dir_all(jj.join("real-repo").join("op_heads").join("heads")).unwrap();
    std::fs::write(jj.join("repo"), "real-repo\n").unwrap();

    let id = ProjectId::new();
    let path = dir.path().to_string_lossy().to_string();
    let mut poller = FsPoller::default();
    let projects = vec![(id.clone(), path.clone())];
    poller.poll(&projects); // baseline: empty heads set

    std::fs::File::create(
        jj.join("real-repo")
            .join("op_heads")
            .join("heads")
            .join("abcdef1234567890"),
    )
    .unwrap();

    let events = poller.poll(&projects);
    assert_eq!(
        events.len(),
        1,
        "a new head reached via a relative .jj/repo file must be seen"
    );
}

/// `.jj/repo` as a file holding an *absolute* path — the same work-area
/// shape, pointed somewhere else entirely.
#[test]
fn jj_repo_as_a_file_with_an_absolute_path_sees_new_heads() {
    let dir = tempfile::tempdir().unwrap();
    let real_repo = tempfile::tempdir().unwrap();
    let jj = dir.path().join(".jj");
    std::fs::create_dir(&jj).unwrap();
    std::fs::create_dir(jj.join("working_copy")).unwrap();
    std::fs::create_dir_all(real_repo.path().join("op_heads").join("heads")).unwrap();
    std::fs::write(
        jj.join("repo"),
        real_repo.path().to_string_lossy().as_bytes(),
    )
    .unwrap();

    let id = ProjectId::new();
    let path = dir.path().to_string_lossy().to_string();
    let mut poller = FsPoller::default();
    let projects = vec![(id.clone(), path.clone())];
    poller.poll(&projects); // baseline: empty heads set

    std::fs::File::create(
        real_repo
            .path()
            .join("op_heads")
            .join("heads")
            .join("abcdef1234567890"),
    )
    .unwrap();

    let events = poller.poll(&projects);
    assert_eq!(
        events.len(),
        1,
        "a new head reached via an absolute .jj/repo file must be seen"
    );
}

/// No `heads` folder at all (a `.jj` directory with nothing else written
/// yet) — a read error is a value like any other, not a panic, and not an
/// event on its own.
#[test]
fn jj_missing_heads_folder_is_no_event() {
    let dir = tempfile::tempdir().unwrap();
    let jj = dir.path().join(".jj");
    std::fs::create_dir(&jj).unwrap();

    let id = ProjectId::new();
    let path = dir.path().to_string_lossy().to_string();
    let mut poller = FsPoller::default();
    let projects = vec![(id.clone(), path.clone())];
    poller.poll(&projects); // baseline: None
    let events = poller.poll(&projects);
    assert!(
        events.is_empty(),
        "no heads folder, twice, must be no event"
    );
}

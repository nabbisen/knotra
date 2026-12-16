use super::initial_browse_dir;
use std::path::Path;

#[test]
fn none_remembered_starts_nowhere() {
    assert_eq!(initial_browse_dir(None, false), None);
}

#[test]
fn remembered_but_gone_starts_nowhere() {
    let p = Path::new("/tmp/knotra-demo-102/repos");
    assert_eq!(initial_browse_dir(Some(p), false), None);
}

#[test]
fn remembered_and_present_starts_there() {
    let p = Path::new("/tmp/knotra-demo-102/repos");
    assert_eq!(initial_browse_dir(Some(p), true), Some(p));
}

use super::*;

#[test]
fn command_line_outside_a_flatpak_is_todays_behaviour() {
    let (program, args, cwd) = command_line(false, "git", Some(Path::new("/tmp/repo")));
    assert_eq!(program, "git");
    assert!(args.is_empty());
    assert_eq!(cwd, Some(PathBuf::from("/tmp/repo")));
}

#[test]
fn command_line_outside_a_flatpak_with_no_cwd() {
    let (program, args, cwd) = command_line(false, "jj", None);
    assert_eq!(program, "jj");
    assert!(args.is_empty());
    assert_eq!(cwd, None);
}

#[test]
fn command_line_inside_a_flatpak_with_a_cwd() {
    let (program, args, cwd) = command_line(true, "git", Some(Path::new("/tmp/repo")));
    assert_eq!(program, "flatpak-spawn");
    assert_eq!(
        args,
        vec!["--host", "--watch-bus", "--directory=/tmp/repo", "git"]
    );
    assert_eq!(cwd, None);
}

#[test]
fn command_line_inside_a_flatpak_with_no_cwd() {
    let (program, args, cwd) = command_line(true, "jj", None);
    assert_eq!(program, "flatpak-spawn");
    assert_eq!(args, vec!["--host", "--watch-bus", "jj"]);
    assert_eq!(cwd, None);
}

#[test]
fn host_xdg_dir_uses_an_absolute_host_value() {
    let got = host_xdg_dir(
        "XDG_CONFIG_HOME",
        Some(OsStr::new("/home/user/.config")),
        Path::new("/home/user"),
    );
    assert_eq!(got, PathBuf::from("/home/user/.config"));
}

#[test]
fn host_xdg_dir_falls_back_when_unset() {
    let home = Path::new("/home/user");
    assert_eq!(
        host_xdg_dir("XDG_CONFIG_HOME", None, home),
        home.join(".config")
    );
    assert_eq!(
        host_xdg_dir("XDG_DATA_HOME", None, home),
        home.join(".local/share")
    );
    assert_eq!(
        host_xdg_dir("XDG_CACHE_HOME", None, home),
        home.join(".cache")
    );
    assert_eq!(
        host_xdg_dir("XDG_STATE_HOME", None, home),
        home.join(".local/state")
    );
}

#[test]
fn host_xdg_dir_treats_a_relative_host_value_as_unset() {
    let home = Path::new("/home/user");
    let got = host_xdg_dir("XDG_DATA_HOME", Some(OsStr::new("relative/path")), home);
    assert_eq!(got, home.join(".local/share"));
}

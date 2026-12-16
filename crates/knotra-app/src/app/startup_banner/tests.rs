use super::*;
use crate::config::AppPaths;

/// RFC-079 Amendment A1 (F1): Read again must rebuild `settings_edit`
/// too, not just `config`/`theme`/`catalog` -- on the baseline
/// (`6024fe7`) `read_config_again` assigned those three directly and
/// never touched `settings_edit` at all, so this failed with
/// `external_editor == "/tmp/a"` (Settings still showing the old
/// value) until `config_applied` folded it in.
#[test]
fn read_again_updates_settings_edit_to_the_new_external_editor() {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
    std::fs::write(&paths.config_file, "external_editor = \"/tmp/a\"\n")
        .expect("write initial config.toml");

    let (config, _) = load_config(&paths);
    let mut state = AppState::new_with_paths(config, paths.clone());
    assert_eq!(state.settings_edit.external_editor, "/tmp/a");

    std::fs::write(&paths.config_file, "external_editor = \"/tmp/b\"\n")
        .expect("write changed config.toml");
    read_config_again(&mut state);

    assert_eq!(
        state.settings_edit.external_editor, "/tmp/b",
        "Read again must rebuild settings_edit from the newly loaded config"
    );
}

/// RFC-079 Amendment A2 (G3): once "Use default settings" succeeds,
/// the banner must still say where the original, broken file went --
/// regardless of `config_read`'s new value (`AllRead`, since the
/// write just succeeded). On the baseline (`e6ba4e2`)
/// `view::startup_banner::view` only ever showed `startup.settings_
/// kept` inside the `PartlyFellBack` arm, so this banner went blank
/// the moment `config_read` became `AllRead` -- the kept file's path,
/// though real on disk, was never said again.
#[test]
fn use_default_settings_leaves_the_banner_naming_the_kept_copy() {
    let tmp = tempfile::TempDir::new().expect("tempdir");
    let paths = AppPaths::under(tmp.path().to_path_buf());
    std::fs::create_dir_all(paths.config_file.parent().unwrap()).expect("config dir");
    let original = b"theme = [this is not valid toml\n".to_vec();
    std::fs::write(&paths.config_file, &original).expect("write original");

    let (config, read) = load_config(&paths);
    let mut state = AppState::new_with_paths(config, paths.clone());
    state.config_read = read;
    assert!(
        matches!(state.config_read, ConfigRead::Unreadable(_)),
        "the broken file above must read as Unreadable: {:?}",
        state.config_read
    );

    use_default_settings(&mut state);

    assert_eq!(state.config_read, ConfigRead::AllRead);
    let kept_path = state
        .config_kept_copy_path
        .clone()
        .expect("Use default settings must keep a copy");
    assert_eq!(
        std::fs::read(&kept_path).expect("read kept copy"),
        original,
        "the kept copy must match the original broken bytes exactly"
    );

    let banner = crate::view::startup_banner::view(&state)
        .expect("the banner must still exist: the kept-copy sentence has something to say");
    let mut ui =
        crate::tests::headless::simulator(banner, iced_test::core::Size::new(1000.0, 600.0));
    let expected = crate::placeholders::fill(
        state.t("startup.settings_kept"),
        &[("path", &kept_path.display().to_string())],
    );
    assert!(
        ui.find(expected.as_str()).is_ok(),
        "expected to find {expected:?}"
    );
}

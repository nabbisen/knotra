//! RFC-079 D2/D3: the startup banner's own actions. The banner's own
//! rendering lives in `view::startup_banner` — this module only changes
//! state.

use iced::Task;

use super::shared;
use crate::{
    config::{ConfigRead, keep_unreadable_copy, load_config},
    message::{Message, StartupBannerMessage},
    state::{AppState, config_applied},
};

pub(super) fn handle_startup_banner(
    state: &mut AppState,
    message: StartupBannerMessage,
) -> Task<Message> {
    match message {
        StartupBannerMessage::ReadAgainRequested => read_config_again(state),
        StartupBannerMessage::UseDefaultSettingsRequested => use_default_settings(state),
        StartupBannerMessage::ShowDetailsToggled => {
            state.startup_banner_details_open = !state.startup_banner_details_open;
        }
        StartupBannerMessage::Dismissed => {
            state.config_banner_closed = true;
        }
    }
    Task::none()
}

/// RFC-079 D2 b, "Read again": re-reads `config.toml` from disk, exactly as
/// a fresh start would, and applies whatever it finds — if it now reads
/// fully, `config_read` becomes `AllRead` and the banner for this cause
/// goes; if some keys still fall back or the syntax is still broken, the
/// banner shows that outcome instead. Either way this is a new episode:
/// any copy `persist_config`'s gate made for the *previous* `config_read`
/// no longer applies to this one.
fn read_config_again(state: &mut AppState) {
    let (config, read) = load_config(&state.paths);
    let applied = config_applied(config);
    state.config = applied.config;
    state.theme = applied.theme;
    state.catalog = applied.catalog;
    state.settings_edit = applied.settings_edit;
    state.config_read = read;
    state.config_kept_copy_path = None;
    state.config_session_only = false;
}

/// RFC-079 D2 b, "Use default settings": keeps the broken file's own
/// bytes (the same `keep_unreadable_copy` the `PartlyFellBack` gate uses,
/// just invoked directly rather than waiting for a first ordinary save,
/// since nothing was read at all), then writes the in-memory settings —
/// whatever is currently in `state.config`, in-session changes included
/// (not `AppConfig::default()`'s own values -- Review 357's "noted, not
/// a finding": `load_config` fell back to the defaults, but anything
/// changed in this session since then is what gets written). `config_
/// read` becomes `AllRead`: from here on this session saves normally,
/// like any other config.toml that read cleanly.
fn use_default_settings(state: &mut AppState) {
    match keep_unreadable_copy(&state.paths.config_file) {
        Ok(path) => state.config_kept_copy_path = Some(path),
        Err(error) => {
            tracing::warn!("failed to keep a copy of config.toml: {error}");
            state.config_session_only = true;
            return;
        }
    }
    state.config_read = ConfigRead::AllRead;
    shared::write_config_now(state);
}

#[cfg(test)]
mod tests {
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
}

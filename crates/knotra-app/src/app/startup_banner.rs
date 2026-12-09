//! RFC-079 D2/D3: the startup banner's own actions. The banner's own
//! rendering lives in `view::startup_banner` — this module only changes
//! state.

use iced::Task;

use super::shared;
use crate::{
    config::{ConfigRead, keep_unreadable_copy, load_config},
    message::{Message, StartupBannerMessage},
    state::AppState,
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
    state.config = config;
    state.theme = knotra_ui::KnotraTheme::from_choice(state.config.theme);
    state.catalog = knotra_ui::i18n::Catalog::for_locale(state.config.locale);
    state.config_read = read;
    state.config_kept_copy_path = None;
    state.config_session_only = false;
}

/// RFC-079 D2 b, "Use default settings": keeps the broken file's own
/// bytes (the same `keep_unreadable_copy` the `PartlyFellBack` gate uses,
/// just invoked directly rather than waiting for a first ordinary save,
/// since nothing was read at all), then writes the in-memory settings —
/// `AppConfig::default()`'s own values, since `load_config` fell all the
/// way back to them. `config_read` becomes `AllRead`: from here on this
/// session saves normally, like any other config.toml that read cleanly.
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

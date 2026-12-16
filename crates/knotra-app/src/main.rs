//! knotra — multi-project VCS dashboard

mod app;
mod atomic_write;
mod config;
mod fs_watcher;
mod message;
mod persistence;
mod placeholders;
mod state;
mod view;

#[cfg(test)]
mod tests;

/// RFC-068 D4/D5: the Wayland app ID / X11 window class this window reports
/// on Linux, matching `packaging/linux/<APP_ID>.desktop`'s own basename —
/// one constant for both, so they cannot silently drift apart. Checked by
/// `tests::app_id_matches_the_desktop_file_name`.
const APP_ID: &str = "io.github.nabbisen.knotra";

fn main() -> iced::Result {
    // RFC-068 D2: must run before anything else touches the environment or
    // the filesystem, and before any other thread exists (see its own
    // doc comment for why that makes its one `unsafe` block sound).
    knotra_vcs::process::restore_host_xdg_dirs();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("knotra=info")),
        )
        .init();

    tracing::info!("knotra v{} starting", env!("CARGO_PKG_VERSION"));

    iced::application(app::init, app::update, app::view)
        .title(|_: &state::AppState| String::from("knotra"))
        .subscription(app::subscription)
        .theme(|state: &state::AppState| state.theme.base.clone())
        // RFC-071 D11: zoom. `AppConfig.zoom_percent` is always one of
        // `config::ZOOM_STEPS` once loaded (`load_config`'s own
        // `nearest_zoom_step` snap), so no further validation is needed
        // here — this reads live every render, so a change takes effect
        // without a restart.
        .scale_factor(|state: &state::AppState| f32::from(state.config.zoom_percent) / 100.0)
        .font(knotra_ui::widget::icon::FONT_BYTES)
        .window(iced::window::Settings {
            size: state::INITIAL_WINDOW_SIZE,
            min_size: Some(iced::Size::new(800.0, 600.0)),
            #[cfg(target_os = "linux")]
            platform_specific: iced::window::settings::PlatformSpecific {
                application_id: APP_ID.to_owned(),
                ..Default::default()
            },
            ..iced::window::Settings::default()
        })
        .run()
}

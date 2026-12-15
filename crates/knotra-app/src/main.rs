//! knotra — multi-project VCS dashboard

mod app;
mod atomic_write;
#[cfg(test)]
mod button_height_guard;
#[cfg(test)]
mod button_label_guard;
#[cfg(test)]
mod button_style_guard;
#[cfg(test)]
mod catalog_sentence_guard;
mod config;
#[cfg(test)]
mod danger_control_ids_guard;
#[cfg(test)]
mod dependencies_licences_guard;
#[cfg(test)]
mod dialog_footer_guard;
#[cfg(test)]
mod dialog_footer_order_guard;
#[cfg(test)]
mod docs_ui_names_guard;
#[cfg(test)]
mod escape_verification;
mod fs_watcher;
#[cfg(test)]
mod glossary_guard;
#[cfg(test)]
mod headless;
#[cfg(test)]
mod headless_backend_guard;
#[cfg(test)]
mod headless_probe;
#[cfg(test)]
mod icon_variant_guard;
#[cfg(test)]
mod keyboard_acceptance;
#[cfg(test)]
mod label_overflow_guard;
mod message;
mod persistence;
#[cfg(test)]
mod pick_list_height_guard;
mod placeholders;
#[cfg(test)]
mod process_command_guard;
#[cfg(test)]
mod reason_or_hidden_guard;
#[cfg(test)]
mod recovery_hint_guard;
#[cfg(test)]
mod selection_raw_read_guard;
#[cfg(test)]
mod squeeze_guard;
mod state;
#[cfg(test)]
mod suppressions_guard;
#[cfg(test)]
mod tab_verification;
#[cfg(test)]
mod text_input_height_guard;
#[cfg(test)]
mod text_outside_catalog_guard;
#[cfg(test)]
mod text_size_guard;
#[cfg(test)]
mod text_weight_guard;
#[cfg(test)]
mod time_format_guard;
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

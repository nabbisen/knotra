//! RFC-079 D3: the startup banner — what happened to `config.toml` (and,
//! from Commit 4, workspace files), what knotra did, and what to do next.
//! Drawn at the top of the dashboard, above the chips (`dashboard/mod.rs::
//! view`), as a row like any other: it pushes the list down and never
//! draws over it (P2's own defect, at 150% in particular).
//!
//! `Notice` (RFC-032) already models a toned banner with a shape-based
//! warning mark (RFC-143) and a built-in `×` dismiss — `knotra_ui::widget::
//! notice`'s own doc comment already anticipated more than one action
//! needing composition *around* it (RFC-032 R7's Retry + Show/Hide
//! details), which this banner's own up-to-three actions (Show details,
//! and in case b, Read again and Use default settings) are one more case
//! of, following `view::overlays::conflict`'s own precedent exactly.

use iced::{
    Alignment, Element, Length,
    widget::{Space, column, container, row},
};

use knotra_ui::widget::{NoticeTone, ghost_control, notice, secondary_control, styled_text_input};

use crate::{
    config::ConfigRead,
    message::{Message, StartupBannerMessage},
    state::AppState,
};

/// `AppConfig` field name -> its own Settings label key, or `None` for a
/// field Settings never shows directly (D3: "a key with no Settings label
/// is named 'an internal value'"). Commit 1's own
/// `every_appconfig_field_falls_back_on_its_own_when_malformed` enumerates
/// every field by instrument; this table has no such instrument on the
/// display side, so a new `AppConfig` field silently falls into the
/// `None` arm here until someone notices and gives it a real label —
/// flagged in the review request rather than solved, since no reasonable
/// instrument can invent a label this table does not have.
fn settings_label_key(field: &str) -> Option<&'static str> {
    match field {
        "locale" => Some("settings.locale_label"),
        "theme" => Some("settings.theme_label"),
        "zoom_percent" => Some("settings.zoom_label"),
        "refresh_interval_secs" => Some("settings.refresh_auto_label"),
        "max_concurrent_reads" => Some("settings.max_concurrent_label"),
        "external_editor" => Some("settings.editor_label"),
        "external_merge_tool" => Some("settings.merge_tool_label"),
        "max_log_entries" => Some("settings.max_logs_label"),
        "fs_watch_enabled" => Some("settings.fs_watch_enable_label"),
        "fs_debounce_secs" => Some("settings.fs_watch_interval_label"),
        _ => None,
    }
}

pub fn view(state: &AppState) -> Option<Element<'_, Message>> {
    if state.config_banner_closed {
        return None;
    }

    let mut sentences: Vec<String> = Vec::new();
    let mut can_read_again = false;
    let mut can_use_defaults = false;
    // Borrowed from `state` throughout, never cloned into an owned `Vec`
    // here — the returned `Element<'_, Message>`'s lifetime is tied to
    // `state`, and `styled_text_input`'s value below borrows these lines
    // directly, so they must live exactly that long, not just this
    // function's own body.
    let mut details: Vec<&str> = Vec::new();

    match &state.config_read {
        ConfigRead::AllRead => {}
        ConfigRead::PartlyFellBack(names) => {
            let labels: Vec<&str> = names
                .iter()
                .map(|name| match settings_label_key(name) {
                    Some(key) => state.t(key),
                    None => state.t("startup.internal_value"),
                })
                .collect();
            sentences.push(crate::placeholders::fill(
                state.t("startup.settings_partly_unread"),
                &[(
                    "names",
                    &crate::placeholders::join_list(&labels, state.t("plain.list_separator")),
                )],
            ));
            if let Some(path) = &state.config_kept_copy_path {
                sentences.push(crate::placeholders::fill(
                    state.t("startup.settings_kept"),
                    &[("path", &path.display().to_string())],
                ));
            }
        }
        ConfigRead::Unreadable(message) => {
            sentences.push(state.t("startup.settings_unreadable").to_owned());
            can_read_again = true;
            can_use_defaults = true;
            details.push(message.as_str());
        }
    }
    if state.config_session_only {
        sentences.push(state.t("startup.settings_session_only").to_owned());
    }
    if let Some(path) = &state.paths_unresolved_warning {
        sentences.push(crate::placeholders::fill(
            state.t("startup.folders_unresolved"),
            &[("path", path)],
        ));
    }
    if !state.workspace_unreadable.is_empty() {
        sentences.push(crate::placeholders::fill(
            state.t("startup.workspace_unreadable"),
            &[("n", &state.workspace_unreadable.len().to_string())],
        ));
        details.extend(state.workspace_unreadable.iter().map(String::as_str));
    }

    if sentences.is_empty() {
        return None;
    }

    let tokens = &state.theme.tokens;
    // D3: "one or two plain sentences" -- joined by a space into the one
    // `body` `Notice` renders, rather than each on its own `text` line:
    // almost always exactly one applies, and the rare second (session-
    // only, or a kept-copy path, alongside the main cause) reads as one
    // more clause of the same notice, not a second banner stacked under
    // the first.
    let body = sentences.join(" ");

    let banner = notice(
        tokens,
        NoticeTone::Warning,
        None,
        body,
        None,
        Some(Message::StartupBanner(StartupBannerMessage::Dismissed)),
    );

    let has_details = !details.is_empty();
    let mut actions = row![].spacing(8).align_y(Alignment::Center);
    if has_details {
        actions = actions.push(ghost_control(
            tokens,
            state.t(if state.startup_banner_details_open {
                "plain.hide_details"
            } else {
                "plain.show_details"
            }),
            Message::StartupBanner(StartupBannerMessage::ShowDetailsToggled),
            crate::view::ids::startup_banner::show_details(),
        ));
    }
    // RFC-033 Amendment A1: every control available or says why -- Read
    // again and Use default settings exist only in case b (D2 b), so they
    // are simply not drawn otherwise, the same as `has_details` above,
    // rather than drawn disabled with no reason to show for it.
    if can_read_again {
        actions = actions.push(secondary_control(
            tokens,
            state.t("startup.read_again"),
            Message::StartupBanner(StartupBannerMessage::ReadAgainRequested),
            crate::view::ids::startup_banner::read_again(),
        ));
    }
    if can_use_defaults {
        actions = actions.push(secondary_control(
            tokens,
            state.t("startup.use_defaults"),
            Message::StartupBanner(StartupBannerMessage::UseDefaultSettingsRequested),
            crate::view::ids::startup_banner::use_defaults(),
        ));
    }

    let mut banner_col = column![banner].spacing(6);
    if has_details || can_read_again || can_use_defaults {
        banner_col = banner_col.push(row![Space::new().width(Length::Fixed(12.0)), actions]);
    }

    if has_details && state.startup_banner_details_open {
        // D3: "the parser's own text... appears only under Show details,
        // in a selectable block, unchanged" -- a `text_input` with no
        // `.on_input` is iced's own read-only-but-selectable shape (it
        // disables editing and pasting, not selection or copying), one
        // row per line so a multi-line parser diagnostic (its own `|`/`^`
        // column diagram) is not forced onto one scrolling line.
        let mut detail_block = column![].spacing(2).padding([0, 12]);
        for block in &details {
            for line in block.lines() {
                detail_block =
                    detail_block.push(styled_text_input(tokens, "", line).width(Length::Fill));
            }
        }
        banner_col = banner_col.push(detail_block);
    }

    Some(
        container(banner_col)
            .width(Length::Fill)
            .padding([4, 12])
            .into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use iced_test::core::Size;
    use knotra_ui::i18n::Locale;

    fn state_with(locale: Locale, read: ConfigRead) -> AppState {
        let mut state = AppState::new(AppConfig::default());
        state.catalog = knotra_ui::i18n::Catalog::for_locale(locale);
        state.config_read = read;
        state
    }

    #[test]
    fn en_shows_the_partly_unread_sentence_with_settings_labels() {
        let state = state_with(
            Locale::En,
            ConfigRead::PartlyFellBack(vec!["theme", "zoom_percent", "last_project_parent"]),
        );
        let expected = crate::placeholders::fill(
            state.t("startup.settings_partly_unread"),
            &[(
                "names",
                &crate::placeholders::join_list(
                    &[
                        state.t("settings.theme_label"),
                        state.t("settings.zoom_label"),
                        state.t("startup.internal_value"),
                    ],
                    state.t("plain.list_separator"),
                ),
            )],
        );

        let mut ui =
            crate::headless::simulator(super::view(&state).unwrap(), Size::new(1000.0, 600.0));
        assert!(
            ui.find(expected.as_str()).is_ok(),
            "expected to find {expected:?}"
        );
    }

    #[test]
    fn ja_shows_the_same_sentence_translated() {
        let state = state_with(Locale::Ja, ConfigRead::PartlyFellBack(vec!["theme"]));
        let expected = crate::placeholders::fill(
            state.t("startup.settings_partly_unread"),
            &[("names", state.t("settings.theme_label"))],
        );

        let mut ui =
            crate::headless::simulator(super::view(&state).unwrap(), Size::new(1000.0, 600.0));
        assert!(
            ui.find(expected.as_str()).is_ok(),
            "expected to find {expected:?}"
        );
    }

    #[test]
    fn no_parser_text_appears_before_show_details() {
        let distinctive = "TOML parse error at line 1, column 10: this exact text";
        let mut state = state_with(Locale::En, ConfigRead::Unreadable(distinctive.to_owned()));

        let mut ui =
            crate::headless::simulator(super::view(&state).unwrap(), Size::new(1000.0, 600.0));
        assert!(
            ui.find(distinctive).is_err(),
            "the parser's own text must not appear before Show details is opened"
        );
        drop(ui);

        state.startup_banner_details_open = true;
        let mut ui =
            crate::headless::simulator(super::view(&state).unwrap(), Size::new(1000.0, 600.0));
        assert!(
            ui.find(distinctive).is_ok(),
            "the parser's own text must appear, unchanged, once Show details is open"
        );
    }

    #[test]
    fn dismissed_hides_the_banner_entirely() {
        let mut state = state_with(Locale::En, ConfigRead::Unreadable("boom".to_owned()));
        assert!(super::view(&state).is_some());

        state.config_banner_closed = true;
        assert!(
            super::view(&state).is_none(),
            "x must hide the banner for the rest of this run"
        );
    }

    /// RFC-079 D4: the workspace-unreadable sentence names the count, and
    /// each file's own path/error line (`persistence::load_workspaces`'s
    /// own combined string) appears only under Show details.
    #[test]
    fn workspace_unreadable_shows_the_count_and_each_file_under_details() {
        let mut state = state_with(Locale::En, ConfigRead::AllRead);
        let first = "/tmp/workspaces/a.toml: parse error: unexpected token".to_owned();
        let second = "/tmp/workspaces/b.toml: read error: permission denied".to_owned();
        state.workspace_unreadable = vec![first.clone(), second.clone()];

        let expected =
            crate::placeholders::fill(state.t("startup.workspace_unreadable"), &[("n", "2")]);
        let mut ui =
            crate::headless::simulator(super::view(&state).unwrap(), Size::new(1000.0, 600.0));
        assert!(
            ui.find(expected.as_str()).is_ok(),
            "expected to find {expected:?}"
        );
        assert!(ui.find(first.as_str()).is_err());
        assert!(ui.find(second.as_str()).is_err());
        drop(ui);

        state.startup_banner_details_open = true;
        let mut ui =
            crate::headless::simulator(super::view(&state).unwrap(), Size::new(1000.0, 600.0));
        assert!(
            ui.find(first.as_str()).is_ok(),
            "{first} must appear under Show details"
        );
        assert!(
            ui.find(second.as_str()).is_ok(),
            "{second} must appear under Show details"
        );
    }

    /// D3's own test: at 150% in an 800x600 window, in Japanese, the
    /// list's first heading lies wholly below the banner, and the
    /// banner's own controls lie wholly inside the window -- measured via
    /// `iced_test::Simulator::find(...).bounds()` (a drawn box, not an
    /// eyeballed one), the same instrument `label_overflow_guard.rs`
    /// already uses for this exact class of claim.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
                  Linux CI runner -- the widths/heights this test measures would be some \
                  other font's elsewhere"
    )]
    fn at_150_percent_in_800x600_japanese_the_heading_clears_the_banner() {
        let mut state = state_with(Locale::Ja, ConfigRead::Unreadable("boom".to_owned()));
        state.workspace = Some(knotra_vcs::model::workspace::Workspace {
            projects: vec![knotra_vcs::Project::new("alpha", "/tmp")],
            ..knotra_vcs::model::workspace::Workspace::new("Test")
        });

        let logical = crate::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 150.0);
        state.width_mode = crate::view::dashboard::WidthMode::from_width(logical.width);

        let mut ui = crate::headless::simulator(
            crate::view::dashboard::view(&state, state.width_mode),
            logical,
        );

        let heading = format!("{} (1)", state.t("tier.needs_attention"));
        let heading_top = ui
            .find(heading.as_str())
            .expect("the needs-attention heading")
            .bounds()
            .y;

        let read_again = state.t("startup.read_again");
        let read_again_bounds = ui.find(read_again).expect("Read again").bounds();
        let use_defaults = state.t("startup.use_defaults");
        let use_defaults_bounds = ui
            .find(use_defaults)
            .expect("Use default settings")
            .bounds();

        let banner_bottom = read_again_bounds.y.max(use_defaults_bounds.y)
            + read_again_bounds.height.max(use_defaults_bounds.height);

        assert!(
            heading_top >= banner_bottom,
            "the heading (y={heading_top}) must lie wholly below the banner \
             (bottom={banner_bottom})"
        );
        for (name, b) in [
            ("Read again", read_again_bounds),
            ("Use default settings", use_defaults_bounds),
        ] {
            assert!(
                b.x >= 0.0 && b.x + b.width <= logical.width,
                "{name} must lie wholly inside the window's width ({logical:?}): {b:?}"
            );
            assert!(
                b.y >= 0.0 && b.y + b.height <= logical.height,
                "{name} must lie wholly inside the window's height ({logical:?}): {b:?}"
            );
        }
    }
}

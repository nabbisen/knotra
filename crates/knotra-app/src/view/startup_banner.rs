//! RFC-079 D3: the startup banner — what happened to `config.toml` (and,
//! from Commit 4, workspace files), what knotra did, and what to do next.
//! Drawn at the top of the dashboard, above the chips (`dashboard/mod.rs::
//! view`), as a row like any other: it pushes the list down and never
//! draws over it (P2's own defect, at 150% in particular).
//!
//! RFC-079 Amendment A1 (F6): this banner's up-to-three actions (Show
//! details, and in case b, Read again and Use default settings) are drawn
//! *inside* `notice`'s own box now, under its sentences, rather than
//! composed in a row underneath it — they are the banner's own way
//! forward, not a row of page controls. `knotra_ui::widget::notice` grew
//! an `actions`/`details` parameter for exactly this.

use iced::{
    Element, Length,
    widget::{column, container},
};

use knotra_ui::widget::{NoticeAction, NoticeTone, notice, styled_text_input};

use crate::{
    config::ConfigRead,
    message::{Message, StartupBannerMessage},
    state::AppState,
};

/// `AppConfig` fields Settings never shows directly: dashboard view state
/// `AppConfig` field name -> its own Settings label key. Every field
/// Settings shows directly, named explicitly (Review 357 F4) -- not a
/// `match` with a wildcard arm, so `settings_label_key_covers_every_
/// appconfig_field` below can check membership in this list and
/// [`FIELDS_WITH_NO_SETTINGS_LABEL`] directly, rather than through
/// `settings_label_key`'s own return value: a wildcard arm folded back in
/// there would still make that test fail for an unlisted key, since the
/// test does not call the function at all.
const FIELDS_WITH_SETTINGS_LABEL: &[(&str, &str)] = &[
    ("locale", "settings.locale_label"),
    ("theme", "settings.theme_label"),
    ("zoom_percent", "settings.zoom_label"),
    ("refresh_interval_secs", "settings.refresh_auto_label"),
    ("max_concurrent_reads", "settings.max_concurrent_label"),
    ("external_editor", "settings.editor_label"),
    ("external_merge_tool", "settings.merge_tool_label"),
    ("max_log_entries", "settings.max_logs_label"),
    ("fs_watch_enabled", "settings.fs_watch_enable_label"),
    ("fs_debounce_secs", "settings.fs_watch_interval_label"),
];

/// `AppConfig` fields Settings never shows directly: dashboard view state
/// and the last-opened-folder memory, not a setting a user edits. Named
/// explicitly, with that reason, rather than caught by a silent `_ =>
/// None` the way `settings_label_key` once did (Review 357 F4) --
/// `settings_label_key_covers_every_appconfig_field` below enumerates
/// every real field with the same TOML-serialization instrument D1's own
/// `every_appconfig_field_falls_back_on_its_own_when_malformed` uses, and
/// fails if a new field is in neither this list nor
/// [`FIELDS_WITH_SETTINGS_LABEL`]. `#[cfg(test)]`: nothing in production
/// code reads it, since `settings_label_key` only needs
/// `FIELDS_WITH_SETTINGS_LABEL` -- this list exists purely so the test can
/// check the gap directly.
#[cfg(test)]
const FIELDS_WITH_NO_SETTINGS_LABEL: &[&str] = &[
    "dashboard_grouping",
    "dashboard_sort",
    "dashboard_in_progress_collapsed",
    "dashboard_all_set_collapsed",
    "last_project_parent",
];

/// `AppConfig` field name -> its own Settings label key, or `None` for a
/// field Settings never shows directly (D3: "a key with no Settings label
/// is named 'an internal value'"). The final `_ => None` only degrades a
/// genuinely unanticipated field gracefully at runtime -- it is not what
/// catches a new field; `settings_label_key_covers_every_appconfig_field`
/// is, and it checks the two lists above directly, so a wildcard arm here
/// cannot hide a gap from it.
fn settings_label_key(field: &str) -> Option<&'static str> {
    FIELDS_WITH_SETTINGS_LABEL
        .iter()
        .find(|(f, _)| *f == field)
        .map(|(_, key)| *key)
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
        }
        ConfigRead::Unreadable(message) => {
            sentences.push(state.t("startup.settings_unreadable").to_owned());
            can_read_again = true;
            can_use_defaults = true;
            details.push(message.as_str());
        }
    }
    // RFC-079 Amendment A2 (G3): whenever a copy was kept, say so --
    // regardless of what `config_read` currently holds, not only while
    // it is still `PartlyFellBack`. Review 358's own finding: once "Use
    // default settings" succeeds, `config_read` resets to `AllRead` (D2's
    // own write clears the fallback it was reporting), but the kept
    // copy's path does not stop being real just because it is no longer
    // the reason the banner is showing anything else.
    if let Some(path) = &state.config_kept_copy_path {
        sentences.push(crate::placeholders::fill(
            state.t("startup.settings_kept"),
            &[("path", &path.display().to_string())],
        ));
    }
    // RFC-079 Amendment A1 (F2): case b (`Unreadable`) never writes until
    // Read again or Use default settings succeeds -- whatever is in
    // effect meanwhile is session-only every time, not only once the
    // kept-copy write has already failed once (`config_session_only`).
    if state.config_session_only || matches!(state.config_read, ConfigRead::Unreadable(_)) {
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

    let has_details = !details.is_empty();
    let mut actions: Vec<NoticeAction<Message>> = Vec::new();
    if has_details {
        actions.push(NoticeAction {
            label: state
                .t(if state.startup_banner_details_open {
                    "plain.hide_details"
                } else {
                    "plain.show_details"
                })
                .to_owned(),
            on_press: Message::StartupBanner(StartupBannerMessage::ShowDetailsToggled),
            id: crate::view::ids::startup_banner::show_details(),
        });
    }
    // RFC-033 Amendment A1: every control available or says why -- Read
    // again and Use default settings exist only in case b (D2 b), so they
    // are simply not drawn otherwise, the same as `has_details` above,
    // rather than drawn disabled with no reason to show for it.
    if can_read_again {
        actions.push(NoticeAction {
            label: state.t("startup.read_again").to_owned(),
            on_press: Message::StartupBanner(StartupBannerMessage::ReadAgainRequested),
            id: crate::view::ids::startup_banner::read_again(),
        });
    }
    if can_use_defaults {
        actions.push(NoticeAction {
            label: state.t("startup.use_defaults").to_owned(),
            on_press: Message::StartupBanner(StartupBannerMessage::UseDefaultSettingsRequested),
            id: crate::view::ids::startup_banner::use_defaults(),
        });
    }

    let details_element = if has_details && state.startup_banner_details_open {
        // D3: "the parser's own text... appears only under Show details,
        // in a selectable block, unchanged" -- a `text_input` with no
        // `.on_input` is iced's own read-only-but-selectable shape (it
        // disables editing and pasting, not selection or copying), one
        // row per line so a multi-line parser diagnostic (its own `|`/`^`
        // column diagram) is not forced onto one scrolling line.
        let mut detail_block = column![].spacing(2);
        for block in &details {
            for line in block.lines() {
                detail_block =
                    detail_block.push(styled_text_input(tokens, "", line).width(Length::Fill));
            }
        }
        Some(detail_block.into())
    } else {
        None
    };

    let banner_col = column![notice(
        tokens,
        NoticeTone::Warning,
        None,
        sentences,
        actions,
        Some(NoticeAction {
            label: "×".to_owned(),
            on_press: Message::StartupBanner(StartupBannerMessage::Dismissed),
            id: crate::view::ids::startup_banner::dismiss(),
        }),
        details_element,
    )];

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

    /// RFC-079 Amendment A1 (F4): every real `AppConfig` field is in
    /// `FIELDS_WITH_SETTINGS_LABEL` or `FIELDS_WITH_NO_SETTINGS_LABEL` --
    /// checked against those two lists directly (not through
    /// `settings_label_key`'s return value), the same TOML-serialization
    /// instrument D1's own `every_appconfig_field_falls_back_on_its_own_
    /// when_malformed` uses to list every key. Because this checks the
    /// lists and not the function, a `_ => None` wildcard left in
    /// `settings_label_key` cannot hide a gap from it.
    #[test]
    fn settings_label_key_covers_every_appconfig_field() {
        // `non_default_config`, not `AppConfig::default()`: an `Option`
        // field left at its own `None` default is omitted from the
        // serialized table entirely, undercounting the real field list
        // (`AppConfig::default()` alone serializes to only 12 keys, not
        // the real 15 -- found by running this exact test).
        let table = toml::Value::try_from(crate::config::tests::non_default_config())
            .expect("non_default_config always serializes")
            .as_table()
            .expect("AppConfig serializes to a table")
            .clone();
        let keys: Vec<String> = table.keys().cloned().collect();
        assert!(
            keys.len() >= 14,
            "found only {} AppConfig keys -- serialization is broken",
            keys.len()
        );

        for key in &keys {
            let has_label = FIELDS_WITH_SETTINGS_LABEL.iter().any(|(f, _)| f == key);
            let is_internal = FIELDS_WITH_NO_SETTINGS_LABEL.contains(&key.as_str());
            assert!(
                has_label || is_internal,
                "AppConfig field {key:?} is in neither FIELDS_WITH_SETTINGS_LABEL nor \
                 FIELDS_WITH_NO_SETTINGS_LABEL -- give it a real Settings label or name it \
                 internal explicitly (Review 357 F4)"
            );
        }
    }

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

    /// RFC-079 Amendment A1 (F2): case b (`ConfigRead::Unreadable`) never
    /// writes until Read again or Use default settings succeeds, so the
    /// session-only sentence belongs there every time -- not only once
    /// `config_session_only` has separately become true. On the baseline
    /// (`6024fe7`) this failed: `config_session_only` defaults to `false`,
    /// and nothing in case b ever set it.
    #[test]
    fn case_b_always_shows_the_session_only_sentence_in_both_languages() {
        for locale in [Locale::En, Locale::Ja] {
            let state = state_with(locale, ConfigRead::Unreadable("boom".to_owned()));
            assert!(
                !state.config_session_only,
                "this test must not rely on config_session_only being set"
            );
            let expected = state.t("startup.settings_session_only");

            let mut ui =
                crate::headless::simulator(super::view(&state).unwrap(), Size::new(1000.0, 600.0));
            assert!(
                ui.find(expected).is_ok(),
                "{locale:?}: expected to find the session-only sentence {expected:?}"
            );
        }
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
        let alpha = knotra_vcs::Project::new("alpha", "/tmp");
        // RFC-073 A8 handoff D21: a project with no status read yet is
        // its own calm `Loading` tier now, not `NeedsHelp` — mark its
        // folder missing instead, so the "Needs attention (1)" heading
        // this test uses as its landmark still appears.
        state.missing_projects.insert(alpha.id.clone());
        state.workspace = Some(knotra_vcs::model::workspace::Workspace {
            projects: vec![alpha],
            ..knotra_vcs::model::workspace::Workspace::new("Test")
        });

        let logical = crate::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 150.0);
        crate::headless::resize(&mut state, logical);

        let mut ui = crate::headless::simulator(crate::view::app_view(&state), logical);

        let heading = format!("{} (1)", state.t("tier.needs_attention"));
        let heading_top = ui
            .find(heading.as_str())
            .expect("the needs-attention heading")
            .bounds()
            .y;

        // RFC-079 Amendment A2 (G4): by id, not by the control's own
        // label text -- Review 358 found the previous round's own
        // `ui.find(text)` measures the *label*'s bounds, not the
        // *button*'s (`make_control`'s id sits on the outer control,
        // sized by `BUTTON_HEIGHT`/padding, well past the label alone),
        // so the drawn box this test's own doc comment claims to use was
        // never actually drawn around the real control.
        let read_again_bounds = ui
            .find(iced_test::selector::id(
                crate::view::ids::startup_banner::read_again(),
            ))
            .expect("Read again")
            .bounds();
        let use_defaults_bounds = ui
            .find(iced_test::selector::id(
                crate::view::ids::startup_banner::use_defaults(),
            ))
            .expect("Use default settings")
            .bounds();
        // RFC-079 Amendment A1 (F6): the actions are drawn inside the
        // banner's own box now, not in a row underneath it -- measured
        // against the box's own bounds (`BOXED_NOTICE_ID`), not inferred.
        let banner_bounds = ui
            .find(iced_test::selector::id(knotra_ui::widget::BOXED_NOTICE_ID))
            .expect("the banner's own boxed container")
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
            assert!(
                b.x >= banner_bounds.x
                    && b.x + b.width <= banner_bounds.x + banner_bounds.width
                    && b.y >= banner_bounds.y
                    && b.y + b.height <= banner_bounds.y + banner_bounds.height,
                "{name} ({b:?}) must lie wholly inside the banner's own box ({banner_bounds:?})"
            );
        }
    }

    /// RFC-079 Amendment A2 (G1): at 533x400 logical (800x600 at 150%),
    /// in Japanese, case b with details closed, no control is ever
    /// squeezed to zero width -- the actions row wraps instead of
    /// shrinking a control, and dismiss sits in its own slot outside
    /// that row entirely (G2), so it can never be squeezed by the
    /// actions at all. Every control found **by id** (G4's own lesson: a
    /// label's own bounds are not the button's). "Not squeezed" is
    /// measured, not assumed: each control's width here must be at
    /// least its own natural width, measured the same way at a window
    /// wide enough that nothing wraps. On the baseline (`e6ba4e2`) `×`
    /// measured zero width at this size (Review 358 G1's own finding).
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "the pinned faces (Noto Sans, Noto Sans CJK JP) are installed only on the \
                  Linux CI runner -- the widths/heights this test measures would be some \
                  other font's elsewhere"
    )]
    fn at_533x400_japanese_case_b_no_control_is_squeezed() {
        let state = state_with(Locale::Ja, ConfigRead::Unreadable("boom".to_owned()));
        assert!(!state.startup_banner_details_open);

        let controls = [
            (
                "Show details",
                crate::view::ids::startup_banner::show_details(),
            ),
            ("Read again", crate::view::ids::startup_banner::read_again()),
            (
                "Use default settings",
                crate::view::ids::startup_banner::use_defaults(),
            ),
            ("x (dismiss)", crate::view::ids::startup_banner::dismiss()),
        ];

        // A window wide enough that nothing wraps -- each control's own
        // natural width, the floor the narrow window below must never
        // go under.
        let mut wide =
            crate::headless::simulator(super::view(&state).unwrap(), Size::new(2000.0, 400.0));
        let natural_widths: Vec<f32> = controls
            .iter()
            .map(|(name, id)| {
                wide.find(iced_test::selector::id(id.clone()))
                    .unwrap_or_else(|_| panic!("{name} not found at the wide window"))
                    .bounds()
                    .width
            })
            .collect();

        let logical = crate::headless::logical_size_at_zoom(Size::new(800.0, 600.0), 150.0);
        let mut ui = crate::headless::simulator(super::view(&state).unwrap(), logical);
        let banner_bounds = ui
            .find(iced_test::selector::id(knotra_ui::widget::BOXED_NOTICE_ID))
            .expect("the banner's own boxed container")
            .bounds();

        for ((name, id), natural_width) in controls.iter().zip(natural_widths) {
            let b = ui
                .find(iced_test::selector::id(id.clone()))
                .unwrap_or_else(|_| panic!("{name} not found at 533x400"))
                .bounds();
            assert!(
                b.width >= natural_width,
                "{name} must not be squeezed below its own natural width \
                 ({natural_width}): {b:?}"
            );
            assert!(
                b.x >= 0.0 && b.x + b.width <= logical.width,
                "{name} must lie wholly inside the window's width ({logical:?}): {b:?}"
            );
            assert!(
                b.y >= 0.0 && b.y + b.height <= logical.height,
                "{name} must lie wholly inside the window's height ({logical:?}): {b:?}"
            );
            assert!(
                b.x >= banner_bounds.x
                    && b.x + b.width <= banner_bounds.x + banner_bounds.width
                    && b.y >= banner_bounds.y
                    && b.y + b.height <= banner_bounds.y + banner_bounds.height,
                "{name} ({b:?}) must lie wholly inside the banner's own box ({banner_bounds:?})"
            );
        }
    }
}

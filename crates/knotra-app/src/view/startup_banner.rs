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
mod tests;

// RFC-052 A1: `unused_imports`/`unused_variables` masked nothing in any
// target and are gone. `dead_code` is narrowed to the test build only —
// `view()` (and `Binding::keys`, only read inside it) is called from
// `view.rs` in the real binary, but no `#[test]` in this crate calls into
// the render tree, so the test compilation's call graph never reaches it
// and flags both as dead. The binary build carries no suppression at all.
#![cfg_attr(test, allow(dead_code))]
//! RFC-0016 — Keyboard shortcuts cheat-sheet overlay.
//!
//! RFC-066 D7: the table became the RFC's own nine rows — exactly what
//! `app::shortcut_for` recognizes, not a hand-maintained list that could
//! drift from it. `app.rs`'s own test module asserts each row's example
//! key press maps through `shortcut_for` to the row's message, and that
//! every `ShortcutMessage` `shortcut_for` can produce is exercised by some
//! row.
//!
//! RFC-049: `Binding`'s `where`/`action` fields are catalog keys, resolved
//! at render time — the same `label_key` shape `StatusSummary` and
//! `RetryExclusionReason::i18n_key()` already use, so RFC-048's
//! text-outside-the-catalog guard can see them. `keys` stays a literal
//! (D1): `Esc`, `Ctrl` are hardware legends, identical on a Japanese
//! keyboard, and translating them would break the correspondence between
//! the overlay and the key being hunted for.
//!
//! Task 144 §3: one row's own `keys` names two alternatives with the
//! English word "or" rather than this table's usual bare `/` separator
//! (`"↑ / ↓"`) — bare `/` would be ambiguous here, since one of the two
//! alternatives is itself the literal `/` key. `keys` may therefore carry
//! one `{or}` placeholder, filled through `placeholders::fill` at render
//! time with the catalog's own translated word — the one departure from
//! D1's "stays a literal" rule, since "or" names no hardware key.
//!
//! Task 098 Amendment A2: content goes through `surface()`, so this
//! renders into `AppLayout::dialog` (`view.rs`) instead of its own centred
//! `iced::widget::stack` layer — the opaque surface, the full-window dim,
//! and the scrim's click-to-close all come from the engine now. The old
//! header's own "✕  Close" button becomes `surface()`'s close; its
//! "Close" text (`action.close`) does not carry over, since `surface()`'s
//! close is always a bare icon.

use iced::{
    Element, Length,
    widget::{Space, column, row, text},
};

use knotra_ui::widget::{
    list,
    overlay::{OverlayWidth, SurfaceSize, surface},
};

use crate::{
    message::{KeyboardMessage, Message},
    state::AppState,
};

/// RFC-075 stage 3 §3: the sheet's own entry — "Close", its one and only
/// control.
pub fn entry_id() -> iced::widget::Id {
    crate::view::ids::shortcuts::close()
}

pub(crate) struct Binding {
    pub(crate) keys: &'static str,
    where_key: &'static str,
    action_key: &'static str,
}

/// RFC D7's own nine rows, in the RFC's own order, plus RFC-071 stage 4
/// D11's three zoom rows appended at the end.
pub(crate) const BINDINGS: &[Binding] = &[
    Binding {
        keys: "Tab / Shift+Tab",
        where_key: "shortcut.where_everywhere",
        action_key: "shortcut.action_focus_move",
    },
    Binding {
        keys: "Enter / Space",
        where_key: "shortcut.where_everywhere",
        action_key: "shortcut.action_press",
    },
    Binding {
        keys: "Esc",
        where_key: "shortcut.where_everywhere",
        action_key: "shortcut.action_close_or_clear",
    },
    // RFC-075 stage 3 §6: owner-approved text (Review 301 §4) — ↓/↑ no
    // longer move real focus between a window's own controls (every
    // control is a real Tab stop now); they move a list's own highlight
    // or selection instead.
    Binding {
        keys: "↑ / ↓",
        where_key: "shortcut.where_list",
        action_key: "shortcut.action_move_in_list",
    },
    Binding {
        keys: "↑ / ↓ / j / k",
        where_key: "shortcut.ctx_dashboard",
        action_key: "shortcut.action_move_between_projects",
    },
    Binding {
        keys: "/ {or} Ctrl+/",
        where_key: "shortcut.ctx_dashboard",
        action_key: "shortcut.action_go_to_search",
    },
    Binding {
        keys: "Ctrl+R",
        where_key: "shortcut.where_main_screens",
        action_key: "shortcut.action_check_now",
    },
    Binding {
        keys: "Ctrl+K",
        where_key: "shortcut.where_main_screens",
        action_key: "shortcut.action_change_work_area",
    },
    Binding {
        keys: "Ctrl+T",
        where_key: "shortcut.where_main_screens",
        action_key: "shortcut.action_save_release_point",
    },
    // RFC-071 stage 4 D11.
    Binding {
        keys: "Ctrl+Plus / Ctrl+=",
        where_key: "shortcut.where_main_screens",
        action_key: "shortcut.action_zoom_in",
    },
    Binding {
        keys: "Ctrl+Minus",
        where_key: "shortcut.where_main_screens",
        action_key: "shortcut.action_zoom_out",
    },
    Binding {
        keys: "Ctrl+0",
        where_key: "shortcut.where_main_screens",
        action_key: "shortcut.action_zoom_reset",
    },
];

/// Column widths (Task 098 step 3): fixed, so the header and every row
/// line up. Chosen to comfortably hold the longest entry of each column
/// in both languages without wrapping — `KEYS_COL`/`WHERE_COL` fit their
/// longest literal/translated entry ("Tab / Shift+Tab" / "Main screens",
/// "メイン画面") on one line; `ACTION_COL` is wide enough for most rows'
/// sentences on one line, with the two longest ("Close the open window,
/// or clear the selection", "Move to the next or previous control")
/// wrapping onto a second line rather than forcing a much wider sheet for
/// their sake alone — checked by building and capturing both languages
/// (`.git-exclude/evidence/task-098/`), not by character count alone,
/// since a fixed-width CJK glyph measures roughly double a Latin one at
/// the same point size.
const KEYS_COL: f32 = 180.0;
const WHERE_COL: f32 = 150.0;
const ACTION_COL: f32 = 320.0;

pub fn view(state: &AppState) -> Element<'_, Message> {
    let tokens = &state.theme.tokens;

    // RFC-071 Amendment A6 §2: this whole sheet is a page a user opens to
    // read, not a key shown beside a control — D14's "keyboard hints"
    // example means the latter (e.g. "Esc" on a close button), not this
    // sheet. Every column of every row moves to `body`. The fixed
    // `KEYS_COL`/`WHERE_COL`/`ACTION_COL` widths below are re-measured for
    // `body` text in both languages (Task 098's own method).
    let col_header = row![
        text(state.t("shortcut.column_keys"))
            .size(snora::design::style::text::body_size(tokens))
            .line_height(snora::design::style::text::body_line_height(tokens))
            .width(Length::Fixed(KEYS_COL)),
        text(state.t("shortcut.column_where"))
            .size(snora::design::style::text::body_size(tokens))
            .line_height(snora::design::style::text::body_line_height(tokens))
            .width(Length::Fixed(WHERE_COL)),
        text(state.t("shortcut.column_action"))
            .size(snora::design::style::text::body_size(tokens))
            .line_height(snora::design::style::text::body_line_height(tokens))
            .width(Length::Fixed(ACTION_COL)),
    ]
    .spacing(16);

    let rows: Vec<Element<'_, Message>> = BINDINGS
        .iter()
        .map(|b| {
            row![
                text(crate::placeholders::fill(
                    b.keys,
                    &[("or", state.t("shortcut.or"))]
                ))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens))
                .width(Length::Fixed(KEYS_COL)),
                text(state.t(b.where_key))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens))
                    .width(Length::Fixed(WHERE_COL)),
                text(state.t(b.action_key))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens))
                    .width(Length::Fixed(ACTION_COL)),
            ]
            .spacing(16)
            .into()
        })
        .collect();

    // RFC-071 D8a: the shortcuts are a list of items too — one border
    // line between adjacent rows, the header kept outside as it already
    // was.
    let body = column![col_header, list(tokens, rows)].spacing(8);

    knotra_ui::widget::focus_by_id_window(
        surface(
            tokens,
            SurfaceSize {
                width: OverlayWidth::Large.resolve(state.window_width),
                window_height: state.window_height,
            },
            state.t("shortcut.overlay_title"),
            Some(Message::KeyEvent(KeyboardMessage::CheatSheetToggled)),
            crate::view::ids::shortcuts::close(),
            body,
            Space::new(),
        ),
        &[],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use knotra_ui::i18n::{Catalog, Locale};

    /// RFC-049 D4/R6: `every_literal_t_call_names_an_existing_key` only sees
    /// literal `t(...)` calls written with the key inline — resolving
    /// `b.where_key`/`b.action_key` through a variable is invisible to it,
    /// the same gap RFC-038 needed a dedicated guard for (`label_en`,
    /// `061`/`062`). Driven from `BINDINGS` itself, not a hand-copied list
    /// of keys, so a new row added without adding its keys fails here
    /// rather than shipping a key rendered as its own name.
    #[test]
    fn every_binding_key_resolves_in_both_catalogs() {
        let en = Catalog::for_locale(Locale::En);
        let ja = Catalog::for_locale(Locale::Ja);

        let mut missing = Vec::new();
        for b in BINDINGS {
            for key in [b.where_key, b.action_key] {
                if !en.contains_key(key) {
                    missing.push(format!("{key} (missing from English)"));
                }
                if !ja.contains_key(key) {
                    missing.push(format!("{key} (missing from Japanese)"));
                }
            }
        }

        assert!(
            missing.is_empty(),
            "these shortcut.* keys, referenced by BINDINGS, do not resolve: {missing:?}"
        );
    }

    /// RFC-081 D8: "Keyboard Shortcuts" → "Keyboard shortcuts" — the one
    /// Title Case title in the app. Japanese is unchanged (no case to
    /// fix), so this is English-only.
    #[test]
    fn overlay_title_is_sentence_case_not_title_case() {
        use iced_test::core::Size;

        let mut state = AppState::new(crate::config::AppConfig::default());
        state.catalog = Catalog::for_locale(Locale::En);
        let size = Size::new(1100.0, 900.0);
        let mut ui = crate::headless::simulator(view(&state), size);

        assert!(
            ui.find("Keyboard shortcuts").is_ok(),
            "the overlay's own title must read as sentence case"
        );
        assert!(
            ui.find("Keyboard Shortcuts").is_err(),
            "the old Title Case wording must not remain"
        );
    }

    /// Task 144 §3: the one row whose `keys` carries a `{or}` placeholder
    /// — the English word "or" was hard-coded even in the Japanese
    /// overlay. Every other row's `keys` has no placeholder and must
    /// pass through unchanged.
    #[test]
    fn keys_or_placeholder_is_localised_and_other_rows_are_unaffected() {
        let en = Catalog::for_locale(Locale::En);
        let ja = Catalog::for_locale(Locale::Ja);

        let go_to_search = BINDINGS
            .iter()
            .find(|b| b.keys.contains("{or}"))
            .expect("one row names two alternatives with {or}");
        assert_eq!(
            crate::placeholders::fill(go_to_search.keys, &[("or", en.t("shortcut.or"))]),
            "/ or Ctrl+/"
        );
        assert_eq!(
            crate::placeholders::fill(go_to_search.keys, &[("or", ja.t("shortcut.or"))]),
            "/ または Ctrl+/"
        );

        for b in BINDINGS.iter().filter(|b| !b.keys.contains("{or}")) {
            assert_eq!(
                crate::placeholders::fill(b.keys, &[("or", en.t("shortcut.or"))]),
                b.keys,
                "a row with no {{or}} placeholder must be unaffected by the fill"
            );
        }
    }
}

//! RFC-0009 — Selection bar view.
//!
//! Rendered as a sticky row at the bottom of the main content area whenever
//! ≥ 1 project is selected. Displays the count and primary action buttons.
//!
//! RFC-035 R13/R14: the four actions used to each carry
//! their own `guided_button` reason cascade, so "Busy" or "Choose at least
//! one project" appeared up to four times in one viewport, confirmed by a
//! 2x2 capture at Stage 4. R13's shared
//! reasons (busy, and choose-at-least-one) render once, in a single
//! group-level slot below the count, unchanged by RFC-033 Amendment A2.
//!
//! RFC-033 Amendment A2 D3 replaces R14's single contextual slot (which
//! stacked fetch's/pull's/switch's own reasons under the whole row, each
//! prefixed with its action's name, costing 271.6 px of a 428 px page with
//! three of them at once): each reason now sits directly under its own
//! action, via `reasoned_control_maybe`, so the position says which action
//! it explains and no prefix is needed. R14's own aim still holds — each
//! reason stays available, and none is repeated under every control — and
//! the row's own height is the tallest reason's, not their sum.

use iced::{
    Alignment, Element, Length,
    advanced::text::Wrapping,
    widget::{Space, column, container, row, text},
};

use knotra_ui::widget::{
    Tone, body_badge_diameter, ghost_control, reasoned_control_maybe, secondary_control_maybe,
    status_badge, status_symbol, style,
};

use crate::{
    message::{ContextMessage, FreezerMessage, Message, SelectionMessage, SyncMessage},
    state::AppState,
    view::{dashboard::WidthMode, ids},
};

/// RFC-074 Amendment A1 (D6) §3: the bar's "Selected but not
/// shown: n (not included)" / 「選択中で非表示: n 件（対象外）」 line, for a
/// given hidden count — the one function both the view and
/// `label_overflow_guard.rs` call, so the guard measures the exact text the
/// screen shows rather than its own second copy of the format.
pub fn hidden_count_line(state: &AppState, n: usize) -> String {
    format!(
        "{}: {n} {}",
        state.t("plain.selection.hidden_label"),
        state.t("plain.selection.hidden_suffix")
    )
}

/// RFC-073 A8 handoff §1 W9, via Amendment A3 §1: a
/// Japanese count reads "the number, one space, then 件" — this used to
/// join with two spaces on each side (`"✓  {}  {}"`), giving
/// 「✓  2  件選択中」. One space each side, same as `hidden_count_line`
/// above already does.
///
/// RFC-089 D6: the words only — no typed "✓" baked in. `view` below draws
/// the sign beside this text, as a `status_badge`, not a character inside
/// the string `label_overflow_guard.rs` measures.
pub fn selected_count_line(state: &AppState, n: usize) -> String {
    format!("{n} {}", state.t("plain.selection.selected_suffix"))
}

pub fn view(state: &AppState, mode: WidthMode) -> Option<Element<'_, Message>> {
    // Selection bar only shown while in selection mode.
    if !state.selection_mode {
        return None;
    }

    let summary = state.selection_summary();
    let count = summary.selected_count;

    // RFC-074 Amendment A1 (D6): the one place allowed to read the raw
    // selection directly (`selection_raw_read_guard.rs`'s own allowlist) —
    // only to report the gap between it and what's shown, never to act on
    // it. A tick for a project that no longer exists cannot appear here:
    // `prune_selection_to_existing_projects` already removes those.
    let hidden_count = state
        .selection
        .selected_ids
        .len()
        .saturating_sub(summary.selected_count);

    // RFC-033 Amendment A2 D1: the bar's first line says one thing.
    // Shown-and-selected and hidden-but-selected are each other's reasons
    // for existing ("✓ n selected" counts what the actions below act on;
    // the hidden line explains why that count can be lower than the raw
    // selection), so when both are true, both stay — read together they
    // do not contradict each other the way "No projects selected" does
    // sitting above "Selected but not shown". With none shown, the hidden
    // line alone already says there is a selection, so "No projects
    // selected" is false and is not drawn; with nothing hidden either,
    // the hidden line itself is the only one dropped, below.
    let label_is_hidden_line = count == 0 && hidden_count > 0;
    let label = if count > 0 {
        selected_count_line(state, count)
    } else if hidden_count > 0 {
        hidden_count_line(state, hidden_count)
    } else {
        state.t("plain.selection.none").to_owned()
    };
    // The hidden line already shown as the first line above must not be
    // repeated below.
    let show_hidden_line_below = hidden_count > 0 && !label_is_hidden_line;

    let busy = state.operation_interlock.is_busy();

    // R13: one shared reason for the whole group — busy takes precedence
    // over count-zero, matching the cascade order every action already
    // used individually before this change.
    let group_reason = if busy {
        Some(state.t("plain.activity.busy"))
    } else if count == 0 {
        Some(state.t("plain.disabled.choose_one"))
    } else {
        None
    };

    let can_act = count > 0 && !busy;
    let fetch_msg = (can_act && !summary.fetchable_ids.is_empty())
        .then_some(Message::Sync(SyncMessage::BulkFetchRequested));
    let pull_msg =
        (can_act && summary.has_upstream).then_some(Message::Sync(SyncMessage::BulkPullRequested));
    let tag_msg = can_act.then_some(Message::Freezer(FreezerMessage::BulkOpenRequested));
    let switch_msg =
        (count == 1 && !busy).then_some(Message::Context(ContextMessage::BulkOpenRequested));

    // RFC-033 Amendment A2 D3: each action-specific reason, shown only
    // when the shared (group) reason above does not already explain the
    // disablement, and attached below in that action's own column — this
    // replaces RFC-035 R14's single contextual slot, which stacked all
    // three under the whole row with its action's name as a prefix. R14's
    // own aim holds: each reason stays available, and none is repeated
    // under every control; the position now says which action it
    // explains, so the prefix is no longer needed.
    let fetch_reason = (can_act && summary.fetchable_ids.is_empty())
        .then(|| state.t("plain.selection.none_fetchable"));
    let pull_reason =
        (can_act && !summary.has_upstream).then(|| state.t("plain.disabled.no_upstream"));
    let switch_reason =
        (can_act && count > 1).then(|| state.t("plain.selection.choose_one_work_area"));

    let tokens = &state.theme.tokens;
    let fetch_btn = reasoned_control_maybe(
        tokens,
        state.t("plain.check_for_updates"),
        fetch_msg,
        fetch_reason,
        style::secondary,
        ids::selection_bar::fetch(),
    );
    let pull_btn = reasoned_control_maybe(
        tokens,
        state.t("plain.get_latest"),
        pull_msg,
        pull_reason,
        style::secondary,
        ids::selection_bar::pull(),
    );
    let tag_btn = secondary_control_maybe(
        tokens,
        state.t("plain.save_release_point"),
        tag_msg,
        ids::selection_bar::tag(),
    );
    let switch_btn = reasoned_control_maybe(
        tokens,
        state.t("plain.change_work_area"),
        switch_msg,
        switch_reason,
        style::secondary,
        ids::selection_bar::switch(),
    );

    // Exit selection: `ghost`-styled, matching `row.rs`'s "Show details" —
    // a non-mutating, lower-weight action, not a fourth `secondary` button.
    let clear_btn = ghost_control(
        tokens,
        state.t("plain.exit_selection"),
        Message::Selection(SelectionMessage::ModeExited),
        ids::selection_bar::exit(),
    );

    // RFC-071 Amendment A3 D14: the selection count is this bar's own
    // status — read to confirm what the four actions below will act on,
    // not a count incidental to something else — `body`.
    // RFC-033 Amendment A2 D1: when the first line is the hidden-count
    // line, it keeps the same `Wrapping::None` the below-the-actions
    // rendering already used for it — Japanese has no spaces for cosmic
    // text's CJK line-breaking to respect.
    let label_text = text(label)
        .size(snora::design::style::text::body_size(tokens))
        .line_height(snora::design::style::text::body_line_height(tokens));
    let label_text = if label_is_hidden_line {
        label_text.wrapping(Wrapping::None)
    } else {
        label_text
    };
    // RFC-089 D6: the "n selected" sign is a `status_badge`, drawn beside
    // `selected_count_line`'s words rather than a typed "✓" inside them —
    // only while that line is the one shown (count > 0; the hidden-count
    // and none lines carry no sign of their own).
    let label_el: Element<'_, Message> = if count > 0 {
        row![
            status_badge(
                tokens,
                Tone::Success,
                &status_symbol::all_set(),
                body_badge_diameter(tokens),
            ),
            label_text,
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else {
        label_text.into()
    };
    let command_row =
        row![label_el, Space::new().width(Length::Fill), clear_btn,].align_y(Alignment::Center);

    // RFC-035 R8: a 2x2 grid at compact width, chosen over an
    // action menu — these four actions are already always-visible in
    // standard mode, so hiding them behind a menu would cost an extra click
    // for something users already expect at a glance; two rows of two keeps
    // every action visible and reachable, just narrower. Standard/wide keep
    // the single four-wide row unchanged.
    let actions: Element<'_, Message> = match mode {
        WidthMode::Compact => column![
            row![
                container(fetch_btn).width(Length::FillPortion(1)),
                container(pull_btn).width(Length::FillPortion(1)),
            ]
            .spacing(8)
            .align_y(Alignment::Start),
            row![
                container(tag_btn).width(Length::FillPortion(1)),
                container(switch_btn).width(Length::FillPortion(1)),
            ]
            .spacing(8)
            .align_y(Alignment::Start),
        ]
        .spacing(8)
        .into(),
        WidthMode::Standard | WidthMode::Wide => row![
            container(fetch_btn).width(Length::FillPortion(1)),
            container(pull_btn).width(Length::FillPortion(1)),
            container(tag_btn).width(Length::FillPortion(1)),
            container(switch_btn).width(Length::FillPortion(1)),
        ]
        .spacing(8)
        .align_y(Alignment::Start)
        .into(),
    };

    // RFC-071 Amendment A3 D14: reasons — `body`.
    let mut content = column![command_row].spacing(6);
    if show_hidden_line_below {
        // RFC-074 Amendment A1 (D6) §3: "Selected but not shown: n (not
        // included)" / 「選択中で非表示: n 件（対象外）」 — the owner's own
        // approved text, exact in both languages for any count. Drawn
        // here only when it is not already the first line above
        // (RFC-033 Amendment A2 D1: the two must never both say it).
        // `Wrapping::None`, as `plan_summary_line` already settled on for
        // the same "never wraps inside a word" requirement: Japanese has
        // no spaces for cosmic text's CJK line-breaking to respect.
        content = content.push(
            text(hidden_count_line(state, hidden_count))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens))
                .wrapping(Wrapping::None),
        );
    }
    if let Some(reason) = group_reason {
        content = content.push(
            text(reason)
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens)),
        );
    }
    content = content.push(actions);

    let bar = container(content.padding([6, 12])).width(Length::Fill);

    Some(bar.into())
}

#[cfg(test)]
mod tests;

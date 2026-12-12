//! RFC-080 D3: one row per shown recovery/finishing command — the command
//! text on the left, filling the row and wrapping as needed, and a Copy
//! beside it (the same `ghost_control` look/behaviour `conflict.rs`'s
//! "Ready to finish" already uses). Shared by the release window's result
//! rows, Change work area's result, and History's detail, so the three
//! surfaces cannot drift on what Copy looks like or does.
//!
//! The text shown and the text copied are always the exact same string —
//! `command` is never wrapped in a `$ ` prefix or indentation characters
//! here; a caller that wants a visual indent applies it as layout
//! (`Space`/padding), never by prepending characters to `command` itself.

use iced::{
    Alignment, Element, Length,
    widget::{row, text},
};
use knotra_ui::widget::{Tokens, ghost_control};

use crate::{message::Message, state::AppState};

pub fn command_copy_row<'a>(
    state: &'a AppState,
    tokens: &Tokens,
    command: &'a str,
    copy_id: iced::widget::Id,
) -> Element<'a, Message> {
    row![
        text(command)
            .size(snora::design::style::text::body_size(tokens))
            .line_height(snora::design::style::text::body_line_height(tokens))
            .width(Length::Fill),
        ghost_control(
            tokens,
            state.t("plain.resolve.copy_command"),
            Message::CopyCommand(command.to_owned()),
            copy_id,
        ),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

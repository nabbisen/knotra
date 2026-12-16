//! The name-link primitive (RFC-071 D4), rebuilt on `snora::design::control`
//! (RFC-075 stage 2 §3) — stage 1 had no primitive for it, since it was
//! written directly inline in `knotra-app`'s `row.rs` before this stage.
//!
//! **The ring difference, reported rather than worked around (handoff's own
//! instruction):** at rest, on hover, and on press, this looks exactly like
//! the link it replaces — same text, same trailing chevron cue, same
//! accent colour on hover/press. On **keyboard focus**, the old link also
//! turned its text accent and underlined it; `Control`'s own style closure
//! takes only `(Theme, button::Status)`, the same shape a plain button's
//! does, with no `Focused` variant to key off of — real focus is drawn
//! entirely by `Control`'s own ring, outside the control, which the old
//! link never had at all. So on focus here: the ring appears (new), the
//! text stays `text_primary` and un-underlined (lost). RFC-071 D4's "never
//! only on hover" is still met — the ring alone already satisfies it — but
//! the underline specifically does not carry over, and is not reproduced by
//! any other means.

use snora::design::Tokens;

use super::STRONG_FONT;
use super::buttons::centered_button_row;
use super::icon;
use super::layout::{BUTTON_HEIGHT, Element};

/// A project name, or any other link-weight row heading, as a Tab stop
/// that presses once on Enter/Space (D1) — `row.rs`'s own `name_button`
/// twin. `label` is a plain string: the old span's conditional colour/
/// underline-on-focus is gone (see this module's own doc comment), so
/// there is no longer a reason to build a `rich_text`/`Span` here instead
/// of a plain `text`.
#[must_use]
pub fn name_link<'a, Message: Clone + 'a>(
    tokens: &Tokens,
    label: impl Into<String>,
    on_press: Message,
    id: iced::widget::Id,
) -> Element<'a, Message> {
    let t = tokens.clone();

    let text_label = iced::widget::text(label.into())
        .font(STRONG_FONT)
        .size(snora::design::style::text::body_size(tokens))
        .line_height(snora::design::style::text::body_line_height(tokens));

    // RFC-071 A1 D13 item 2: the trailing "›" cue, always visible, in
    // `text_secondary` — unchanged from the old link.
    let cue = icon::colored_icon_element(
        &icon::chevron_right(),
        snora::design::style::text::body_small_size(tokens).0,
        snora::design::style::color::to_iced_color(tokens.palette.text_secondary),
    );

    // RFC-071 D8: `left: 0.0` — the old link's own override of iced's
    // `button::DEFAULT_PADDING`, kept byte-for-byte: the VCS-kind text
    // beneath it (`identity_details`, no padding of its own) must still
    // line up with this control's own glyphs at the identity column's
    // left edge, and `button::DEFAULT_PADDING`'s right/top/bottom are
    // part of "the same look at rest" this primitive must keep.
    snora::design::control(
        tokens,
        centered_button_row(iced::widget::row![text_label, cue].spacing(2)),
    )
    .height(BUTTON_HEIGHT)
    .id(id)
    .padding(iced::Padding {
        left: 0.0,
        ..iced::widget::button::DEFAULT_PADDING
    })
    .on_press(on_press)
    .style(move |_theme, status| name_link_style(&t, status))
    .into()
}

/// `text_primary` at rest, `accent` on hover or press — the colour half of
/// the old link's look, unchanged. See the module doc for what keyboard
/// focus no longer changes.
pub(crate) fn name_link_style(
    tokens: &Tokens,
    status: iced::widget::button::Status,
) -> iced::widget::button::Style {
    use iced::widget::button::Status;

    let text_primary = snora::design::style::color::to_iced_color(tokens.palette.text_primary);
    let accent = snora::design::style::color::to_iced_color(tokens.palette.accent);
    let text_color = match status {
        Status::Hovered | Status::Pressed => accent,
        _ => text_primary,
    };
    iced::widget::button::Style {
        background: None,
        text_color,
        ..iced::widget::button::Style::default()
    }
}

#[cfg(test)]
mod tests;

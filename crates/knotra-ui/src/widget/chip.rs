//! Filter chip primitive, built from `KnotraTheme` (RFC-035 Handoff 019
//! §7.1, rebuilt per Handoff 020 §7.1). Built on `snora::design::control`
//! (RFC-075 stage 3) for its own layout (badge, label, count, sizing) —
//! only the *colours* come from snora's own chip style functions.
//!
//! **Task 112:** the two colour functions this module called were, until
//! now, a hand-kept mirror of `snora::design::chip`'s own private style
//! functions (`chip_style_selected`/`chip_style_unselected`) — so 0.62's
//! pressed-state contrast fix for `light_aaa`/`dark_aaa` (RFC-129), made to
//! snora's own copy, never reached this one. 0.62 made the real functions
//! public for exactly this case (`snora::design::style::chip::{selected,
//! unselected}`), so this module now calls them directly and keeps no
//! copy of its own.
//!
//! RFC-033 Amendment A1 Commit 4: `style()` used to compose a hand-rolled
//! focus ring (`buttons.rs`'s `with_focus_ring`) onto its own
//! `button::Style`, from before RFC-075 stage 3 moved this chip onto
//! `snora::design::control` (094 Finding 1, when `snora::design::chip::
//! filter` had no seam for one at all). `filter_control` below never
//! actually passed `is_focused: true` — `control()` draws its own real
//! focus ring now, independently of this `button::Style` — and
//! `with_focus_ring` only ever touches `border`, never `text_color`,
//! so `theme.rs`'s own chip contrast sweep exercising it was asserting a
//! tautology (`ratio == focused_ratio` can never fail: the ring it
//! toggled could not have changed a text/background ratio either way).
//! Removed, along with that assertion.

use iced::widget::{Space, button, row, text};
use iced::{Color, Length};
use snora::design::Tokens;

use super::buttons::centered_button_row;
use super::layout::{BUTTON_HEIGHT, Element};
use super::status::{Tone, status_badge};

fn to_iced(color: snora::design::Color) -> Color {
    snora::design::style::color::to_iced_color(color)
}

/// A toggle chip for filtering or categorizing, on `snora::design::control`
/// (RFC-075 stage 3). Solid `accent` background + `accent_text` foreground
/// when `selected`; neutral `surface`/`border`/`text_secondary` at rest —
/// the same appearance as `snora::design::chip::filter`, plus a focus ring
/// `snora`'s own pass-through could not carry (094 Finding 1 — see the
/// module doc).
///
/// RFC-071 D5: every chip shows its status's badge (the same `status_badge`
/// a dashboard row's own status line uses, never a second vocabulary for
/// the same meaning — D3) and its count. A chip at `count == 0` is never
/// hidden — the row of chips must not jump as projects change state — but
/// is drawn in `text_secondary` regardless of `selected`, so an empty
/// filter reads as present-but-inactive rather than as a live,
/// equally-weighted choice. Reuses [`style`] unchanged: `Control::style`
/// takes the identical closure shape `button::style` did, so Task 112's
/// contrast suite already covers this chip's colours too, by construction
/// — see that test's own extended doc comment.
#[must_use]
pub fn filter_control<'a, Message: Clone + 'a>(
    tokens: &Tokens,
    label: impl Into<String>,
    badge: (Tone, &snora::Icon),
    count: usize,
    selected: bool,
    on_toggle: impl Into<Option<Message>>,
    id: iced::widget::Id,
) -> Element<'a, Message> {
    let (tone, glyph) = badge;
    let t = tokens.clone();
    let label_size = snora::design::style::text::body_size(tokens);
    let label_line_height = snora::design::style::text::body_line_height(tokens);
    let diameter = tokens.typography.body.size * tokens.typography.body.line_height;
    let on_toggle = on_toggle.into();

    snora::design::control(
        tokens,
        centered_button_row(
            row![
                status_badge(tokens, tone, glyph, diameter),
                text(label.into())
                    .size(label_size)
                    .line_height(label_line_height)
                    .wrapping(iced::advanced::text::Wrapping::None),
                Space::new().width(Length::Fixed(tokens.spacing.xs)),
                text(count.to_string())
                    .size(label_size)
                    .line_height(label_line_height),
            ]
            .spacing(tokens.spacing.xs),
        ),
    )
    .height(BUTTON_HEIGHT)
    .id(id)
    .padding([0.0, tokens.spacing.sm])
    .on_press_maybe(on_toggle)
    .style(move |_theme, status| style(&t, selected, count, status))
    .into()
}

/// `pub(crate)` so `theme.rs`'s contrast test can exercise the real
/// function rather than re-deriving its colours (RFC-035 Handoff 020 §7.3).
pub(crate) fn style(
    tokens: &Tokens,
    selected: bool,
    count: usize,
    status: button::Status,
) -> button::Style {
    let base = if selected {
        snora::design::style::chip::selected(tokens, status)
    } else {
        snora::design::style::chip::unselected(tokens, status)
    };
    // RFC-071 D5: a chip at count 0 reads as present-but-inactive, in
    // `text_secondary`, regardless of `selected` — never hidden, never
    // styled as if it were a live equal choice.
    if count == 0 {
        button::Style {
            text_color: dim_if_disabled(status, to_iced(tokens.palette.text_secondary)),
            ..base
        }
    } else {
        base
    }
}

/// Dims `color`'s alpha when `status` is `Disabled`, leaves every other
/// status untouched — RFC-062 D4: the fill already signalled `Disabled`
/// this way (`Color { a: 0.5, ..base }`); text and border did not, so a
/// disabled chip read as a fully legible, pressable one. snora's own 0.52
/// fix dims text and border the same way, by the same factor; snora's
/// palette has no dedicated disabled colour to read instead.
///
/// Disabled controls are exempt from WCAG's contrast minimums (SC 1.4.3,
/// SC 1.4.11 both exclude inactive components), so dropping below 4.5:1
/// here is correct, not an oversight — no contrast-floor assertion is
/// added for this state.
fn dim_if_disabled(status: button::Status, color: Color) -> Color {
    match status {
        button::Status::Disabled => Color { a: 0.5, ..color },
        _ => color,
    }
}

#[cfg(test)]
mod tests;

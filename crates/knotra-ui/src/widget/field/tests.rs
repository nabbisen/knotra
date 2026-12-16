use super::{shows_error, text_input_style};
use iced::widget::text_input::Status;
use snora::design::Tokens;

/// The one decision `validated_field` makes about its error line:
/// show it exactly when the caller supplied one. RFC-038 R4 — proven
/// here rather than only documented, and by analogy with RFC-042 R3,
/// this was watched to fail before the fix (see the review request)
/// the same way `buttons.rs`'s `reason_row_needed` test was.
#[test]
fn error_shows_whenever_one_is_given_and_never_otherwise() {
    assert!(shows_error(Some("refresh interval must be a number")));
    assert!(!shows_error(None));
}

fn all_four_themes() -> [(&'static str, Tokens); 4] {
    [
        ("light", crate::theme::KnotraTheme::light().tokens),
        ("dark", crate::theme::KnotraTheme::dark().tokens),
        ("high_contrast_light", Tokens::high_contrast_light()),
        ("high_contrast_dark", Tokens::high_contrast_dark()),
    ]
}

/// RFC-070 Amendment A2 item 1: a focused field draws the same ring
/// every other control does — width `tokens.focus.ring_width` (2px
/// normal, 3px HC), always wider than the unfocused/active 1px border.
#[test]
fn focused_border_width_is_the_rings_width_in_every_theme() {
    for (theme_name, tokens) in all_four_themes() {
        let active = text_input_style(&tokens, Status::Active);
        let focused = text_input_style(&tokens, Status::Focused { is_hovered: false });

        assert_eq!(
            focused.border.width, tokens.focus.ring_width,
            "{theme_name}: focused border width must equal the ring width"
        );
        assert!(
            focused.border.width > active.border.width,
            "{theme_name}: focused width {} must exceed the unfocused width {}",
            focused.border.width,
            active.border.width
        );
    }
}

/// RFC-070 Amendment A2 item 1: focus is never colour alone — the width
/// change above already guarantees this (2px/3px vs. 1px), asserted
/// here directly as its own requirement rather than left to follow
/// from the width test by implication.
#[test]
fn focused_style_differs_from_unfocused_by_colour_or_width_in_every_theme() {
    for (theme_name, tokens) in all_four_themes() {
        let active = text_input_style(&tokens, Status::Active);
        let focused = text_input_style(&tokens, Status::Focused { is_hovered: false });

        assert!(
            focused.border.color != active.border.color
                || focused.border.width != active.border.width,
            "{theme_name}: focused border must differ from unfocused by colour or width"
        );
    }
}

/// RFC-070 Amendment A2 item 2 (RFC-071 Amendment A1 D13, applied to
/// fields): an unavailable field's value is `text_muted`, at full
/// opacity — never the pre-A2 faded `text_primary` at alpha 0.5. The
/// background is likewise untouched (same as `Active`), so neither the
/// fill nor the text dims.
#[test]
fn disabled_value_is_text_muted_at_full_opacity_in_every_theme() {
    for (theme_name, tokens) in all_four_themes() {
        let active = text_input_style(&tokens, Status::Active);
        let disabled = text_input_style(&tokens, Status::Disabled);
        let expected_value = snora::design::style::color::to_iced_color(tokens.palette.text_muted);

        assert_eq!(
            disabled.value, expected_value,
            "{theme_name}: disabled value must be text_muted"
        );
        assert_eq!(
            disabled.value.a, 1.0,
            "{theme_name}: disabled value must be at full opacity"
        );
        assert_eq!(
            disabled.background, active.background,
            "{theme_name}: disabled background must not fade"
        );
    }
}

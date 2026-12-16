use super::*;

/// RFC-075 handoff stage 1 §3, row 3 — see `buttons.rs`'s own test of
/// the same name for the full reasoning; this is `filter_control`'s
/// copy of it.
#[test]
fn filter_control_is_a_tab_stop_enter_and_space_press_it_disabled_is_skipped() {
    use crate::test_support::Harness;
    use iced::widget::{Id, column};

    #[derive(Debug, Clone, PartialEq)]
    enum Msg {
        Toggled,
    }

    let tokens = Tokens::light();
    let icon: snora::Icon = snora::lucide::Check.into();
    let view = |enabled: bool| -> iced::Element<'static, Msg> {
        column![
            filter_control(
                &tokens,
                "All set",
                (Tone::Success, &icon),
                2,
                false,
                enabled.then_some(Msg::Toggled),
                Id::new("chip"),
            ),
            filter_control(
                &tokens,
                "Next",
                (Tone::Success, &icon),
                1,
                false,
                Some(Msg::Toggled),
                Id::new("next"),
            ),
        ]
        .spacing(8)
        .into()
    };
    let size = iced_test::core::Size {
        width: 400.0,
        height: 400.0,
    };

    let mut h = Harness::new(view(true), size, None);
    h.tab(false);
    assert_eq!(h.focused_id(), Some(Id::new("chip")));
    h.enter();
    assert_eq!(h.messages(), [Msg::Toggled]);

    let mut h = Harness::new(view(true), size, None);
    h.tab(false);
    h.space();
    assert_eq!(h.messages(), [Msg::Toggled]);

    let mut h = Harness::new(view(false), size, None);
    h.tab(false);
    assert_eq!(
        h.focused_id(),
        Some(Id::new("next")),
        "a disabled chip must not be a Tab stop"
    );
}

/// RFC-062 D4: a disabled chip must not read as a fully legible,
/// pressable one. Before this fix, only the fill signalled `Disabled`
/// — text and border were byte-identical to the active chip's. Checked
/// in both themes and for both `selected` states, since the two style
/// functions each read their own tokens.
#[test]
fn disabled_chip_text_and_border_differ_from_enabled() {
    for tokens in [
        crate::theme::KnotraTheme::dark().tokens,
        crate::theme::KnotraTheme::light().tokens,
    ] {
        for selected in [false, true] {
            let enabled = style(&tokens, selected, 1, button::Status::Active);
            let disabled = style(&tokens, selected, 1, button::Status::Disabled);
            assert_ne!(
                enabled.text_color, disabled.text_color,
                "selected={selected}: disabled text must not match enabled text"
            );
            assert_ne!(
                enabled.border.color, disabled.border.color,
                "selected={selected}: disabled border must not match enabled border"
            );
        }
    }
}

/// RFC-071 D5: a chip at count 0 is drawn in `text_secondary`,
/// regardless of `selected` — including when `selected` would otherwise
/// draw `accent_text` on a filled background.
#[test]
fn zero_count_chip_text_is_secondary_regardless_of_selected() {
    for tokens in [
        crate::theme::KnotraTheme::dark().tokens,
        crate::theme::KnotraTheme::light().tokens,
    ] {
        let expected = to_iced(tokens.palette.text_secondary);
        for selected in [false, true] {
            let zero = style(&tokens, selected, 0, button::Status::Active);
            assert_eq!(
                zero.text_color, expected,
                "selected={selected}: count 0 must use text_secondary"
            );
        }
        // A selected chip's own non-zero text colour (`accent_text`) is
        // the one case `text_secondary` must visibly differ from —
        // unselected already uses `text_secondary` at any count, so
        // only `selected=true` is a meaningful contrast to check here.
        let zero_selected = style(&tokens, true, 0, button::Status::Active);
        let non_zero_selected = style(&tokens, true, 1, button::Status::Active);
        assert_ne!(
            zero_selected.text_color, non_zero_selected.text_color,
            "a selected chip at count 0 must look different from one with a real count"
        );
    }
}

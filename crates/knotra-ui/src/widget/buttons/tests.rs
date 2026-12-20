use super::reason_row_needed;
use super::style::with_focus_ring;
use iced::widget::button::Status;
use snora::design::Tokens;

/// RFC-075 handoff stage 1 §3, row 3: each `_control` variant is a Tab
/// stop, Enter and Space press it (publishing the same message a click
/// would), and a disabled one (`on_press: None`) is skipped — not just
/// unpressable, genuinely no Tab stop at all (D4 b), through
/// `knotra_ui::test_support::Harness`, the same `UserInterface`-level
/// driving stage 0 found `iced_test::Simulator` cannot do for a
/// `traverse`-routed Tab.
#[test]
fn primary_control_is_a_tab_stop_enter_and_space_press_it_disabled_is_skipped() {
    use crate::test_support::Harness;
    use iced::widget::{Id, column};

    #[derive(Debug, Clone, PartialEq)]
    enum Msg {
        Pressed,
    }

    let tokens = Tokens::light();
    let view = |pressable: bool| -> iced::Element<'static, Msg> {
        column![
            super::primary_control_maybe(
                &tokens,
                "Save",
                pressable.then_some(Msg::Pressed),
                Id::new("save"),
            ),
            super::ghost_control(&tokens, "Cancel", Msg::Pressed, Id::new("cancel")),
        ]
        .spacing(8)
        .into()
    };

    let size = iced_test::core::Size {
        width: 400.0,
        height: 400.0,
    };

    // Enabled: Tab reaches it, Enter presses it.
    let mut h = Harness::new(view(true), size, None);
    h.tab(false);
    assert_eq!(h.focused_id(), Some(Id::new("save")));
    h.enter();
    assert_eq!(h.messages(), [Msg::Pressed]);

    // Enabled: Space presses it too.
    let mut h = Harness::new(view(true), size, None);
    h.tab(false);
    h.space();
    assert_eq!(h.messages(), [Msg::Pressed]);

    // Disabled: Tab skips it entirely and lands on "Cancel" instead.
    let mut h = Harness::new(view(false), size, None);
    h.tab(false);
    assert_eq!(
        h.focused_id(),
        Some(Id::new("cancel")),
        "a disabled control must not be a Tab stop (RFC-075 D4 b)"
    );
}

/// `reasoned_control_maybe`'s reason text renders in exactly the same case
/// `guided_button` used: no press handler, and a reason was supplied.
/// Either condition failing hides it.
#[test]
fn reason_shows_only_when_disabled_and_a_reason_was_given() {
    assert!(reason_row_needed(true, true), "disabled + reason: shows");
    assert!(
        !reason_row_needed(true, false),
        "disabled, no reason: nothing to show"
    );
    assert!(
        !reason_row_needed(false, true),
        "pressable: reason stays hidden even if supplied"
    );
    assert!(
        !reason_row_needed(false, false),
        "pressable, no reason: hidden"
    );
}

/// RFC-036 Stage 6: a filled-accent (`primary`) style must not receive
/// the same ring color as a transparent (`ghost`/`secondary`) one, in
/// either theme — that sameness (or near-sameness) was Finding 1's root
/// cause.
#[test]
fn filled_accent_style_gets_a_different_ring_color_than_a_transparent_one() {
    for tokens in [
        crate::theme::KnotraTheme::dark().tokens,
        crate::theme::KnotraTheme::light().tokens,
    ] {
        let filled = super::style::primary(&tokens, Status::Active);
        let transparent = super::style::ghost(&tokens, Status::Active);

        let filled_ring = with_focus_ring(&tokens, true, filled).border.color;
        let transparent_ring = with_focus_ring(&tokens, true, transparent).border.color;

        assert_ne!(
            filled_ring, transparent_ring,
            "primary and ghost rings must differ once the primary background \
             is close enough in luminance to the plain ring color to need a winner"
        );
    }
}

/// `is_focused: false` must never touch the ring color decision at all —
/// same guarantee RFC-036 Stage 2 established, re-asserted here now that the
/// decision has a branch.
#[test]
fn unfocused_style_is_untouched() {
    let tokens = crate::theme::KnotraTheme::dark().tokens;
    let base = super::style::primary(&tokens, Status::Active);
    let result = with_focus_ring(&tokens, false, base);
    assert_eq!(result.border, base.border);
}

/// `ghost` and `secondary` never have an opaque background at any
/// status (`Active`/`Hovered`/`Pressed` top out at alpha 0.14,
/// `Disabled` is fully transparent), so RFC-036 Stage 6's contrast branch must
/// never fire for them — their ring stays exactly
/// `tokens.focus.ring_color`, byte-identical to the pre-Stage-6
/// unconditional formula, in both themes. Backs the acceptance
/// criterion that ghost/secondary rendering is unchanged.
#[test]
fn ghost_and_secondary_ring_color_is_unchanged_by_the_contrast_branch() {
    for tokens in [
        crate::theme::KnotraTheme::dark().tokens,
        crate::theme::KnotraTheme::light().tokens,
    ] {
        let expected = snora::design::style::color::to_iced_color(tokens.focus.ring_color);

        for status in [
            Status::Active,
            Status::Hovered,
            Status::Pressed,
            Status::Disabled,
        ] {
            let ghost_ring = with_focus_ring(&tokens, true, super::style::ghost(&tokens, status))
                .border
                .color;
            let secondary_ring =
                with_focus_ring(&tokens, true, super::style::secondary(&tokens, status))
                    .border
                    .color;

            assert_eq!(ghost_ring, expected, "ghost ring changed for {status:?}");
            assert_eq!(
                secondary_ring, expected,
                "secondary ring changed for {status:?}"
            );
        }
    }
}

/// RFC-071 Amendment A1 D13 item 1: every semantic variant's `Disabled`
/// result has no fill, a 1px border, and a `text_muted` label — not
/// snora's own faded, still-tinted result. Checked for all four
/// variants, in both themes, so none can keep the old fade silently.
#[test]
fn disabled_is_outline_only_with_text_muted_label_for_every_variant() {
    for tokens in [
        crate::theme::KnotraTheme::dark().tokens,
        crate::theme::KnotraTheme::light().tokens,
    ] {
        let expected_text = snora::design::style::color::to_iced_color(tokens.palette.text_muted);
        let expected_border = snora::design::style::color::to_iced_color(tokens.palette.border);

        type StyleFn = fn(&Tokens, Status) -> iced::widget::button::Style;
        // RFC-071 Stage 2 Amendment A5: `outlined` is per variant. `primary`/`secondary`/
        // `danger` are box-shaped when available (filled or outlined),
        // so they stay box-shaped, with a 1px border, when disabled.
        // `ghost` has no border at all when available (bare text), so
        // it must not gain one when disabled either.
        let variants: [(&str, StyleFn, bool); 4] = [
            ("primary", super::style::primary, true),
            ("secondary", super::style::secondary, true),
            ("ghost", super::style::ghost, false),
            ("danger", super::style::danger, true),
        ];
        for (name, style_fn, outlined) in variants {
            let disabled = style_fn(&tokens, Status::Disabled);
            let active = style_fn(&tokens, Status::Active);

            assert_eq!(
                disabled.background, None,
                "{name}: Disabled must have no fill"
            );
            assert_eq!(
                disabled.text_color, expected_text,
                "{name}: Disabled label must be `text_muted`, at full opacity"
            );
            assert_eq!(
                expected_text.a, 1.0,
                "{name}: text_muted itself must not already carry a reduced alpha"
            );
            assert_ne!(
                disabled.text_color, active.text_color,
                "{name}: Disabled must look different from Active"
            );

            if outlined {
                assert_eq!(
                    disabled.border.width, 1.0,
                    "{name}: Disabled must have a 1px border"
                );
                assert_eq!(
                    disabled.border.color, expected_border,
                    "{name}: Disabled border must be the `border` token"
                );
            } else {
                assert_eq!(
                    disabled.border.width, 0.0,
                    "{name}: Disabled must not gain a border its available form lacks"
                );
                assert_eq!(
                    disabled.border.width, active.border.width,
                    "{name}: Disabled border width must match Active's own \
                     (never a shape the available form lacks)"
                );
            }
        }
    }
}

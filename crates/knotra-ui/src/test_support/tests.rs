use super::Harness;
use iced::Element;
use iced::widget::{column, text};
use iced_test::core::Size;
use snora::design::Tokens;

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Pressed(&'static str),
}

fn tokens() -> &'static Tokens {
    use std::sync::OnceLock;
    static T: OnceLock<Tokens> = OnceLock::new();
    T.get_or_init(Tokens::light)
}

/// Three `snora::design::control`s, the third disabled (`on_press_maybe
/// (None)`) — a plain page with nothing else to confuse Tab's order,
/// each given its own id so [`Harness::focused_id`] can name which one
/// it landed on.
fn three_controls(disable_third: bool) -> Element<'static, Msg> {
    let make = |label: &'static str, id: &'static str, enabled: bool| {
        let control = snora::design::control(tokens(), text(label))
            .id(iced::widget::Id::new(id))
            .on_press_maybe(enabled.then_some(Msg::Pressed(label)));
        iced::Element::from(control)
    };
    column![
        make("One", "one", true),
        make("Two", "two", true),
        make("Three", "three", !disable_third),
    ]
    .spacing(8)
    .into()
}

const SIZE: Size = Size {
    width: 400.0,
    height: 400.0,
};

#[test]
fn tab_moves_through_three_controls_in_order() {
    let mut h = Harness::new(three_controls(false), SIZE, None);
    assert_eq!(h.focused_id(), None, "nothing focused before any Tab");

    h.tab(false);
    assert_eq!(h.focused_id(), Some(iced::widget::Id::new("one")));
    h.tab(false);
    assert_eq!(h.focused_id(), Some(iced::widget::Id::new("two")));
    h.tab(false);
    assert_eq!(h.focused_id(), Some(iced::widget::Id::new("three")));
}

#[test]
fn shift_tab_goes_back() {
    let mut h = Harness::new(three_controls(false), SIZE, None);
    h.tab(false);
    h.tab(false);
    h.tab(false);
    assert_eq!(h.focused_id(), Some(iced::widget::Id::new("three")));

    h.shift_tab();
    assert_eq!(h.focused_id(), Some(iced::widget::Id::new("two")));
    h.shift_tab();
    assert_eq!(h.focused_id(), Some(iced::widget::Id::new("one")));
}

#[test]
fn a_disabled_control_is_skipped() {
    let mut h = Harness::new(three_controls(true), SIZE, None);
    h.tab(false);
    assert_eq!(h.focused_id(), Some(iced::widget::Id::new("one")));
    h.tab(false);
    assert_eq!(
        h.focused_id(),
        Some(iced::widget::Id::new("two")),
        "disabled \"Three\" must never receive focus"
    );
    // Past the last enabled control, Tab leaves the group (RFC-075 D4
    // a, stage 0's own finding) — nothing focused, not "Three".
    h.tab(false);
    assert_eq!(h.focused_id(), None);
}

use super::*;
use crate::test_support::Harness;
use iced::widget::{column, text};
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

fn three_controls() -> iced::Element<'static, Msg> {
    let make = |label: &'static str, id: &'static str| {
        iced::Element::from(
            snora::design::control(tokens(), text(label))
                .height(crate::widget::layout::BUTTON_HEIGHT)
                .id(iced::widget::Id::new(id))
                .on_press(Msg::Pressed(label)),
        )
    };
    column![
        make("One", "one"),
        make("Two", "two"),
        make("Three", "three")
    ]
    .spacing(8)
    .into()
}

const SIZE: iced_test::core::Size = iced_test::core::Size {
    width: 400.0,
    height: 400.0,
};

/// `traverse_wrapping` is not itself drivable through [`Harness::tab`]
/// (that method runs `snora::keyboard::traverse` directly, by design —
/// see its own doc comment); this test runs its returned `Task`
/// through the same `UserInterface` the harness wraps, exactly the way
/// production `update()` hands it to the real runtime, and the only
/// honest way to test a `Task` that chains a second operation on what
/// the first one observed.
fn run_wrapping(h: &mut Harness<Msg>, shift: bool) {
    use iced::futures::StreamExt;
    let modifiers = if shift {
        Modifiers::SHIFT
    } else {
        Modifiers::empty()
    };
    let task = traverse_wrapping::<Msg>(
        Key::Named(iced::keyboard::key::Named::Tab),
        modifiers,
        super::super::keyed::Scope::Page,
    )
    .expect("Tab is claimed");
    let mut stream = iced_test::runtime::task::into_stream(task).expect("a task with work");
    loop {
        match iced::futures::executor::block_on(stream.next()) {
            Some(iced_test::runtime::Action::Widget(op)) => h.run_operation(op),
            Some(_) => continue,
            None => break,
        }
    }
}

#[test]
fn wraps_past_the_last_control_onto_the_first() {
    let mut h = Harness::new(three_controls(), SIZE, None);
    run_wrapping(&mut h, false);
    run_wrapping(&mut h, false);
    run_wrapping(&mut h, false);
    assert_eq!(h.focused_id(), Some(iced::widget::Id::new("three")));

    // A fourth Tab would, without wrapping, leave nothing focused for
    // one press (snora's own documented behaviour) — `traverse_wrapping`
    // must not stop there.
    run_wrapping(&mut h, false);
    assert_eq!(
        h.focused_id(),
        Some(iced::widget::Id::new("one")),
        "Tab past the last control must wrap to the first, not leave \
         nothing focused"
    );
}

#[test]
fn wraps_before_the_first_control_onto_the_last() {
    let mut h = Harness::new(three_controls(), SIZE, None);
    run_wrapping(&mut h, true);
    assert_eq!(
        h.focused_id(),
        Some(iced::widget::Id::new("three")),
        "Shift+Tab before the first control must wrap to the last"
    );
}

/// Runs any `Task<Msg>` built on `operate`/`task::effect` (never one
/// that completes with a real `Msg`) through this harness, the same
/// Action::Widget-at-a-time drive [`run_wrapping`] uses — generalized
/// so [`focus_among`]'s own `Task` can be exercised the same way.
fn run(h: &mut Harness<Msg>, task: Task<Msg>) {
    use iced::futures::StreamExt;
    let Some(mut stream) = iced_test::runtime::task::into_stream(task) else {
        return;
    };
    loop {
        match iced::futures::executor::block_on(stream.next()) {
            Some(iced_test::runtime::Action::Widget(op)) => h.run_operation(op),
            Some(_) => continue,
            None => break,
        }
    }
}

fn id(name: &'static str) -> iced::widget::Id {
    iced::widget::Id::new(name)
}

fn three_ids() -> Vec<iced::widget::Id> {
    vec![id("one"), id("two"), id("three")]
}

#[test]
fn focus_among_with_nothing_focused_lands_on_the_first() {
    let mut h = Harness::new(three_controls(), SIZE, None);
    run(&mut h, focus_among(three_ids(), true));
    assert_eq!(h.focused_id(), Some(id("one")));

    // Direction does not matter when nothing was focused (RFC-075 D6,
    // unchanged from knotra's own retired `advance_card_focus` doc).
    let mut h = Harness::new(three_controls(), SIZE, None);
    run(&mut h, focus_among(three_ids(), false));
    assert_eq!(h.focused_id(), Some(id("one")));
}

#[test]
fn focus_among_moves_forward_and_wraps() {
    let mut h = Harness::new(three_controls(), SIZE, None);
    run(&mut h, focus_among(three_ids(), true));
    run(&mut h, focus_among(three_ids(), true));
    assert_eq!(h.focused_id(), Some(id("two")));
    run(&mut h, focus_among(three_ids(), true));
    assert_eq!(h.focused_id(), Some(id("three")));
    run(&mut h, focus_among(three_ids(), true));
    assert_eq!(
        h.focused_id(),
        Some(id("one")),
        "forward past the last id must wrap to the first"
    );
}

#[test]
fn focus_among_moves_backward_and_wraps() {
    let mut h = Harness::new(three_controls(), SIZE, None);
    run(&mut h, focus_among(three_ids(), true)); // -> "one"
    run(&mut h, focus_among(three_ids(), false));
    assert_eq!(
        h.focused_id(),
        Some(id("three")),
        "backward from the first id must wrap to the last"
    );
}

#[test]
fn focus_among_ignores_focus_on_a_control_not_in_the_list() {
    // Tab focuses "one" directly (not through `focus_among`); "one" is
    // not in the two-id list below, so this must behave as "nothing
    // focused" and land on the list's own first id, not step relative
    // to a target it does not know.
    let mut h = Harness::new(three_controls(), SIZE, None);
    h.tab(false);
    assert_eq!(h.focused_id(), Some(id("one")));
    run(&mut h, focus_among(vec![id("two"), id("three")], true));
    assert_eq!(h.focused_id(), Some(id("two")));
}

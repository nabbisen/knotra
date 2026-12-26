use super::{belongs_on, merge_reserved};
use iced::widget::Id;

fn id(name: &'static str) -> Id {
    Id::new(name)
}

fn ids(names: &[&'static str]) -> Vec<Id> {
    names.iter().map(|n| id(n)).collect()
}

#[test]
fn focus_stays_on_its_item_when_another_goes() {
    assert_eq!(
        belongs_on(&ids(&["c", "b", "a"]), &ids(&["b", "a"]), &id("b")),
        Some(id("b"))
    );
    assert_eq!(
        belongs_on(&ids(&["c", "b", "a"]), &ids(&["c", "a"]), &id("a")),
        Some(id("a"))
    );
}

#[test]
fn a_removed_item_hands_focus_to_the_next_then_the_previous() {
    // Middle: the one after it.
    assert_eq!(
        belongs_on(&ids(&["c", "b", "a"]), &ids(&["c", "a"]), &id("b")),
        Some(id("a"))
    );
    // First: the one after it.
    assert_eq!(
        belongs_on(&ids(&["c", "b", "a"]), &ids(&["b", "a"]), &id("c")),
        Some(id("b"))
    );
    // Last: the one before it.
    assert_eq!(
        belongs_on(&ids(&["c", "b", "a"]), &ids(&["c", "b"]), &id("a")),
        Some(id("b"))
    );
}

#[test]
fn nothing_left_is_nowhere() {
    assert_eq!(belongs_on(&ids(&["a"]), &[], &id("a")), None);
}

#[test]
fn the_nearest_survivor_is_used_when_the_next_one_went_too() {
    // "b" and the one after it ("a") both went; "c" is what is left.
    assert_eq!(
        belongs_on(&ids(&["c", "b", "a"]), &ids(&["c"]), &id("b")),
        Some(id("c"))
    );
}

#[test]
fn a_reserved_id_missing_from_the_survey_is_reinstated_at_its_old_place_when_it_is_the_remembered_focus()
 {
    let old = ids(&["history", "refresh", "palette", "settings"]);
    let survey = ids(&["history", "palette", "settings"]); // "refresh" disabled
    let merged = merge_reserved(&old, &survey, &ids(&["refresh"]), Some(&id("refresh")));
    assert_eq!(merged, ids(&["history", "refresh", "palette", "settings"]));
}

#[test]
fn a_reserved_id_never_seen_before_is_left_out() {
    let merged = merge_reserved(&[], &ids(&["a"]), &ids(&["refresh"]), Some(&id("refresh")));
    assert_eq!(merged, ids(&["a"]));
}

#[test]
fn belongs_on_finds_a_reinstated_reserved_id_rather_than_its_neighbour() {
    let old = ids(&["history", "refresh", "palette", "settings"]);
    let merged = merge_reserved(
        &old,
        &ids(&["history", "palette", "settings"]),
        &ids(&["refresh"]),
        Some(&id("refresh")),
    );
    assert_eq!(
        belongs_on(&old, &merged, &id("refresh")),
        Some(id("refresh"))
    );
}

/// RFC-075 stage 3 Amendment A2 F1: the fix itself. "refresh" is
/// `reserved` and missing from the survey (its whole container is
/// gone, not merely disabled), but `remembered_focused` names a
/// *different* id ("palette") whose own loss is what this merge is
/// actually being asked about. Before the fix, every `reserved` id
/// was reinstated regardless of whose focus was being resolved —
/// "refresh" would have reappeared here too, and a neighbour search
/// for "palette" could have landed on it, an id nothing in the real
/// tree answers to. After the fix, an irrelevant reserved id is never
/// reinstated at all: `merged` holds only what the survey itself
/// reports, so `belongs_on`'s own neighbour search for "palette" sees
/// only real survivors.
#[test]
fn a_reserved_id_that_is_not_the_remembered_focus_is_never_reinstated() {
    let old = ids(&["history", "refresh", "palette", "settings"]);
    let survey = ids(&["history", "settings"]); // "refresh" disabled, "palette" gone outright
    let merged = merge_reserved(&old, &survey, &ids(&["refresh"]), Some(&id("palette")));
    assert_eq!(
        merged,
        ids(&["history", "settings"]),
        "\"refresh\" must not be reinstated on \"palette\"'s behalf"
    );
    assert_eq!(
        belongs_on(&old, &merged, &id("palette")),
        Some(id("settings")),
        "the neighbour search must land on a real survivor (\"settings\", the next one \
         after \"palette\" in the old order), never on the reinstated-for-someone-else \
         \"refresh\""
    );
}

/// RFC-075 stage 3: `follow`'s own "empty survey → freeze, never
/// reconcile" guard — confirmed through the real widget, not just
/// `merge_reserved`/`belongs_on` in isolation, since the thing being
/// guarded against is `follow` *itself* corrupting `state.focused`
/// while every `focusable()` call is hidden (the real shape of a
/// window open over this content, per `snora::Inert`).
#[test]
fn an_empty_survey_leaves_remembered_focus_untouched() {
    use crate::test_support::Harness;
    use iced::Element;
    use iced::widget::{Space, column, text};
    use iced_test::core::Size;
    use snora::design::Tokens;

    use super::focus_by_id_page as focus_by_id;

    #[derive(Debug, Clone, PartialEq)]
    enum Msg {
        Pressed(&'static str),
    }

    fn tokens() -> &'static Tokens {
        use std::sync::OnceLock;
        static T: OnceLock<Tokens> = OnceLock::new();
        T.get_or_init(Tokens::light)
    }

    fn three_controls() -> Element<'static, Msg> {
        let make = |label: &'static str, id: &'static str| {
            Element::from(
                snora::design::control(tokens(), text(label))
                    .height(crate::widget::BUTTON_HEIGHT)
                    .id(Id::new(id))
                    .on_press(Msg::Pressed(label)),
            )
        };
        focus_by_id(
            column![
                make("One", "one"),
                make("Two", "two"),
                make("Three", "three")
            ]
            .spacing(8),
            &[],
            false,
        )
    }

    let size = Size::new(400.0, 400.0);
    let mut h = Harness::new(three_controls(), size, None);
    h.tab(false);
    h.tab(false);
    h.redraw();
    assert_eq!(h.focused_id(), Some(Id::new("two")));

    // The window opens: this content becomes `Inert`'s own hidden
    // content — simulated here directly as "draws nothing at all",
    // the same empty survey `Inert` itself produces.
    h = h.rebuilt(focus_by_id(Space::new(), &[], false));
    h.redraw();
    assert_eq!(h.focused_id(), None, "nothing to find while hidden");

    // The window closes: the same content comes back.
    h = h.rebuilt(three_controls());
    h.redraw();
    assert_eq!(
        h.focused_id(),
        Some(Id::new("two")),
        "focus must still be on \"Two\" — not reset to \"One\" (the start) or lost \
         entirely — once this content is reachable again"
    );
}

use super::{NoticeAction, NoticeTone, notice};
use crate::test_support::{Harness, pixel_diff};
use crate::theme::KnotraTheme;
use iced::widget::Id;
use iced_test::core::Size;
use snora::design::Tokens;

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Pressed,
    Dismissed,
}

fn theme() -> &'static KnotraTheme {
    use std::sync::OnceLock;
    static T: OnceLock<KnotraTheme> = OnceLock::new();
    T.get_or_init(KnotraTheme::light)
}

fn tokens() -> &'static Tokens {
    &theme().tokens
}

const SIZE: Size = Size {
    width: 400.0,
    height: 200.0,
};

fn dismiss() -> NoticeAction<Msg> {
    NoticeAction {
        label: "x".to_owned(),
        on_press: Msg::Dismissed,
        id: Id::new("dismiss"),
    }
}

/// Where the tone mark's own shape lands, in both render paths: the
/// accent bar's fixed 4px, then the box's own `[sm, md]` padding
/// (`boxed_notice`'s outer row and `Notice::render()`'s own `main_row`
/// use the same two token values for this, read directly in both --
/// this module's own top doc comment), then `shape_in`'s own
/// recentring of the `body_size` square inside a slot as tall as
/// `line_height_pixels(body_size)` (both paths pass the same `first_
/// line` when there is no title, as here). Computed, not measured by
/// a selector, because neither path's mark carries an id a selector
/// could find (`StatusMark`'s own `operate()` reports `None`; see
/// that module's own `mark.rs`).
fn mark_rect(tokens: &Tokens) -> (u32, u32, u32, u32) {
    let side = snora::design::style::text::body_size(tokens).0;
    let slot = super::tone_mark::line_height_pixels(side);
    let x = 4.0 + tokens.spacing.md;
    let y = (tokens.spacing.sm + (slot - side) / 2.0).round();
    (x as u32, y as u32, side as u32, side as u32)
}

fn crop(rgba: &[u8], width: u32, rect: (u32, u32, u32, u32)) -> Vec<u8> {
    let (x, y, w, h) = rect;
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for row in y..y + h {
        let start = ((row * width + x) * 4) as usize;
        let end = start + (w * 4) as usize;
        out.extend_from_slice(&rgba[start..end]);
    }
    out
}

/// RFC-079 Amendment A2 (G2): the boxed path's own tone mark draws the
/// same pixels as `Notice::render()`'s own, in the same place -- one
/// sentence (the `Notice` path) against two sentences and an action
/// (the boxed path), both `Warning`, both titleless so `first_line`
/// is `body_size` in both (this module's own `boxed_notice`). On the
/// baseline (`e6ba4e2`) this failed: the boxed path drew `knotra_ui::
/// widget::icon::warning()`, a Lucide triangle, not `StatusMark`'s
/// rounded-rectangle shape.
#[test]
fn the_boxed_marks_pixels_match_notices_own() {
    let t = tokens();

    let simple = notice(
        t,
        NoticeTone::Warning,
        None,
        vec!["one sentence".to_owned()],
        Vec::<NoticeAction<Msg>>::new(),
        None,
        None,
    );
    let mut h_simple = Harness::new(simple, SIZE, None);
    let (simple_rgba, sw, _sh) = h_simple.screenshot(&theme().base);

    let boxed = notice(
        t,
        NoticeTone::Warning,
        None,
        vec!["one sentence".to_owned(), "a second sentence".to_owned()],
        vec![NoticeAction {
            label: "Act".to_owned(),
            on_press: Msg::Pressed,
            id: Id::new("act"),
        }],
        None,
        None,
    );
    let mut h_boxed = Harness::new(boxed, SIZE, None);
    let (boxed_rgba, bw, _bh) = h_boxed.screenshot(&theme().base);

    let rect = mark_rect(t);
    let simple_mark = crop(&simple_rgba, sw, rect);
    let boxed_mark = crop(&boxed_rgba, bw, rect);

    if let Err(diff) = pixel_diff(
        &simple_mark,
        (rect.2, rect.3),
        &boxed_mark,
        (rect.2, rect.3),
    ) {
        panic!("the mark's own pixels differ between the two paths: {diff}");
    }
}

/// RFC-079 Amendment A2 (G1/G2): dismiss sits beside the mark and the
/// first line of content in both paths, at the same inset from the
/// box's own top-right corner -- not among the actions (which do not
/// exist at all in the `Notice` path), and not alone on a line of its
/// own. On the baseline (`e6ba4e2`) the boxed path's dismiss sat in
/// `actions_row`, below the content, so its y differed from the
/// `Notice` path's by a full content-column height.
#[test]
fn dismiss_sits_at_the_same_inset_from_the_box_in_both_paths() {
    let t = tokens();

    // Both scenes have exactly one focusable control -- dismiss, and
    // nothing else (the boxed scene is forced by two sentences alone,
    // no action) -- so `only_focusable_bounds` cannot pick up the
    // wrong one, and this is the same no-action/one-sentence-more
    // shape the kept-copy sentence leaves behind after "Use default
    // settings" succeeds (RFC-079 Amendment A2 G3).
    let simple = fills_window(notice(
        t,
        NoticeTone::Warning,
        None,
        vec!["one sentence".to_owned()],
        Vec::<NoticeAction<Msg>>::new(),
        Some(dismiss()),
        None,
    ));
    let mut h_simple = Harness::new(simple, SIZE, None);
    let simple_bounds = only_focusable_bounds(&mut h_simple);

    let boxed = fills_window(notice(
        t,
        NoticeTone::Warning,
        None,
        vec!["one sentence".to_owned(), "a second sentence".to_owned()],
        Vec::<NoticeAction<Msg>>::new(),
        Some(dismiss()),
        None,
    ));
    let mut h_boxed = Harness::new(boxed, SIZE, None);
    let boxed_bounds = only_focusable_bounds(&mut h_boxed);

    let box_right = SIZE.width;
    let simple_right_inset = box_right - (simple_bounds.x + simple_bounds.width);
    let boxed_right_inset = box_right - (boxed_bounds.x + boxed_bounds.width);
    assert_eq!(
        simple_right_inset, boxed_right_inset,
        "dismiss's own inset from the box's right edge must match: \
         {simple_bounds:?} vs {boxed_bounds:?}"
    );
    assert_eq!(
        simple_bounds.y, boxed_bounds.y,
        "dismiss's own inset from the box's top edge must match: \
         {simple_bounds:?} vs {boxed_bounds:?}"
    );
}

/// `notice()`'s own callers always wrap it in a `Length::Fill`-width
/// container (`startup_banner.rs`'s own `view()` does) -- `notice()`
/// itself never claims the window's width on its own, so a test that
/// skips this wrapper would measure a box shrunk to its own content,
/// not the box real pages show.
fn fills_window<'a>(el: super::Element<'a, Msg>) -> super::Element<'a, Msg> {
    iced::widget::container(el).width(iced::Length::Fill).into()
}

/// The bounds of the one and only focusable control in `h`'s tree,
/// through the real `Operation::focusable` path -- the same
/// mechanism [`Harness::focused_id`] already uses. Not by id: `Notice
/// ::dismiss` never takes the id a [`NoticeAction`] carries (this
/// module's own doc comment on [`NoticeAction`] says so -- only the
/// boxed path reads it), so the `Notice`-path scene's own dismiss has
/// none a selector could match.
fn only_focusable_bounds<M: 'static>(h: &mut Harness<M>) -> iced_test::core::Rectangle {
    #[derive(Default)]
    struct FindOnlyFocusable(Vec<iced_test::core::Rectangle>);
    impl iced_test::core::widget::Operation for FindOnlyFocusable {
        fn traverse(
            &mut self,
            operate: &mut dyn FnMut(&mut dyn iced_test::core::widget::Operation),
        ) {
            operate(self);
        }
        fn focusable(
            &mut self,
            _id: Option<&Id>,
            bounds: iced_test::core::Rectangle,
            _state: &mut dyn iced_test::core::widget::operation::Focusable,
        ) {
            self.0.push(bounds);
        }
    }
    let mut found = FindOnlyFocusable::default();
    h.operate(&mut found);
    match found.0.as_slice() {
        [only] => *only,
        other => panic!(
            "expected exactly one focusable control, found {}: {other:?}",
            other.len()
        ),
    }
}

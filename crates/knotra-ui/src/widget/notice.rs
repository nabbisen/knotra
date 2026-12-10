//! Toned status-banner primitive (RFC-032), deferred from Stage 1
//! (`098`) until Stage 5 gave it a real consumer.
//!
//! Checked first, per Handoff 030 §5, whether this could be a thin
//! pass-through over `snora::design::notice::Notice` the way `chip`
//! could not be (`094`: the ring needed a `Style` `snora`'s function did
//! not expose). **It can** — `Notice`'s builder (tone/title/body/action/
//! dismiss) has no focus-ring requirement at all (RFC-032's own doc
//! comment: "Focus rings follow the iced 0.14 limitation... documented,
//! not a regression"), so nothing here needed KnotraTheme-level access
//! the way `chip`/`checkbox`/`select` did. This wrapper exists only so
//! call sites go through `knotra_ui::widget` rather than `snora::design`
//! directly (RFC-034 R2/RFC-035 R19), and so `Tone` is nameable from
//! `knotra-app` without a direct `snora` import.
//!
//! **One real constraint did surface**: `Notice`'s own `.action()` is a
//! single slot, and `.dismiss()` is a fixed `"x"` glyph, not a second
//! labelled action. RFC-032 R7's load-error notice needs *two*
//! independent actions — Retry, and a Show/Hide-details toggle — so this
//! wrapper renders only the tone/title/body/one-action part; the
//! details-disclosure affordance and the conditionally-shown raw text are
//! composed by the caller *around* this `Element`, not through it. That
//! is not a workaround for a missing capability (unlike `chip`'s ring) —
//! a details-reveal toggle was never part of what `Notice` models, and
//! composing a second control beside a primitive's output is the same
//! shape `row.rs`'s row actions and `toolbar.rs`'s disclosures already
//! use throughout this RFC.
//!
//! **A second constraint, found during contrast testing (`109` Finding
//! 2/Handoff 031 §3):** `Notice::render` colors its action-button label
//! with the tone's accent color unconditionally (`match self.tone {
//! Tone::Accent => p.accent, ..., Tone::Neutral => p.border, }`) — correct
//! for the five semantic tones, but `p.border` is a decorative/separator
//! role, not a text role, and measures 3.12:1 (light) / 3.50:1 (dark)
//! against `surface` (RFC-056 Stage 1: re-measured after the snora 0.38
//! bump raised border contrast; was 1.28:1/1.32:1 before), still under
//! WCAG AA
//! (`theme.rs::notice_tone_colors_meet_wcag_aa_against_surface_in_both_themes`).
//! `snora::design::Tone` itself is unchanged — narrowing it, or `Notice`'s
//! own tone-to-color mapping, is out of this wrapper's scope. Instead
//! [`NoticeTone`] is this module's own, narrower public parameter type:
//! the five tones `Notice`'s action label can safely carry, with `Neutral`
//! left out entirely rather than admitted and documented as unsafe. A
//! caller who genuinely needs `Tone::Neutral` styling can still reach
//! `snora::design::notice::Notice` directly; `notice()` just does not
//! offer it.
//!
//! **Otherwise** (RFC-079 Amendment A1 F6: the startup banner's Show
//! details/Read again/Use default settings must sit *inside* the banner's
//! own box, not as a row of page controls underneath it) this builds the
//! box itself -- accent bar, tone mark, sentences, dismiss, actions,
//! details -- since `Notice::render()`'s own box is a single opaque
//! `Element` with no way to add content inside it after the fact. The
//! border/background formula (`notice_outer_style`/`notice_accent_bar_style`
//! in `snora_widgets::design::notice`) is reproduced here rather than
//! called, because both are `pub(super)` there, not exposed to downstream
//! crates.
//!
//! **RFC-079 Amendment A2 (G1/G2): one look, whatever the banner holds.**
//! Review 358 found that the boxed path's own tone mark and dismiss
//! looked like a different notice from `Notice::render()`'s own -- a
//! different glyph for the mark, and a dismiss that sat among the
//! actions, or alone on a line of its own, instead of at the box's top
//! right -- and that the actions row could squeeze a control to zero
//! width instead of wrapping. The mark is now [`tone_mark::ToneMark`], a
//! byte-for-byte reproduction of `snora_interaction::StatusMark`'s own
//! drawing (that module's own doc comment explains why a reproduction,
//! not a dependency, is the fix). Dismiss is now the outer row's own
//! third sibling, alongside the accent bar and the padded content --
//! never nested inside the actions row below, and never inside the
//! content's own padding -- built by [`dismiss_button`] to the closest
//! achievable public-API match for `Notice`'s own internal dismiss
//! recipe (see that function's own doc comment for the one piece it
//! cannot reach). The actions row now carries only real actions, never
//! dismiss, and wraps instead of shrinking any control.

use iced::{
    Alignment, Border, Length,
    widget::{Space, column, container, row, text},
};
use snora::design::{Tokens, Tone};

use super::layout::Element;
use super::tone_mark::{self, MarkShape, ToneMark};

/// The tones [`notice`] can render — a deliberate subset of
/// `snora::design::Tone`'s six variants. See this module's doc comment for
/// why `Neutral` is excluded rather than accepted and documented as unsafe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeTone {
    Accent,
    Success,
    Warning,
    Danger,
    Info,
}

impl NoticeTone {
    fn to_snora(self) -> Tone {
        match self {
            NoticeTone::Accent => Tone::Accent,
            NoticeTone::Success => Tone::Success,
            NoticeTone::Warning => Tone::Warning,
            NoticeTone::Danger => Tone::Danger,
            NoticeTone::Info => Tone::Info,
        }
    }
}

/// One action button, beside the others (`actions`) or the single one
/// `Notice::action` itself models. `id` is only read on the boxed path
/// ([`notice`]'s own doc comment) — `Notice::action` tracks its own
/// internal id when there is exactly one action and no details.
pub struct NoticeAction<Message> {
    pub label: String,
    pub on_press: Message,
    pub id: iced::widget::Id,
}

/// A toned status banner: optional title, one or more body sentences
/// (each its own line), any number of actions, an optional dismiss, and
/// an optional details block -- all inside the one bordered box.
///
/// **Two render paths.** `snora::design::notice::Notice` itself (see this
/// module's own top doc comment) models at most one action, one body
/// string and nothing after it — exactly conflict.rs's own call shape
/// (one sentence, no actions, no details). When `actions` and `details`
/// are both empty *and* `sentences` has at most one entry, this delegates
/// straight to `Notice::render()`, unchanged: pixel-identical to every
/// caller this function had before RFC-079 Amendment A1 (verified in that
/// amendment's own evidence by pixel comparison).
///
/// **Otherwise** this builds the box itself (see this module's own top
/// doc comment for the shape and for RFC-079 Amendment A2's G1/G2 fix).
#[must_use]
pub fn notice<'a, Message: Clone + 'a>(
    tokens: &'a Tokens,
    tone: NoticeTone,
    title: Option<String>,
    sentences: Vec<String>,
    actions: Vec<NoticeAction<Message>>,
    dismiss: Option<NoticeAction<Message>>,
    details: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    // `sentences.len() <= 1` too: two-or-more sentences must never be
    // joined by any literal separator, not even `"\n"` (RFC-079 Amendment
    // A1 F3 is absolute on this -- "no joiner" -- and `Notice::new` takes
    // only one string), so that case always takes the boxed path below,
    // one `text` line per sentence, even when it has no actions or
    // details of its own (e.g. the startup banner's "partly unread" +
    // "kept a copy" pair, with neither Show details nor Read again).
    if actions.is_empty() && details.is_none() && sentences.len() <= 1 {
        let mut builder = snora::design::notice::Notice::new(
            tokens,
            tone.to_snora(),
            sentences.into_iter().next().unwrap_or_default(),
            super::APP_DIRECTION,
        );
        if let Some(title) = title {
            builder = builder.title(title);
        }
        if let Some(dismiss) = dismiss {
            builder = builder.dismiss(dismiss.on_press);
        }
        return builder.render();
    }

    boxed_notice(tokens, tone, title, sentences, actions, dismiss, details)
}

/// The tone's one accent colour (bar and border), reproducing
/// `snora_widgets::design::notice::notice_accent_color`'s own match —
/// `pub(super)` there, so not reusable directly. `Tone`'s six variants
/// (including `Neutral`, which [`NoticeTone`] itself excludes) are matched
/// exhaustively on purpose, the same as the function it mirrors: a
/// seventh `Tone` fails to compile here until it is given a colour too.
fn tone_accent_color(tokens: &Tokens, tone: Tone) -> iced::Color {
    let p = &tokens.palette;
    snora::design::style::color::to_iced_color(match tone {
        Tone::Accent => p.accent,
        Tone::Success => p.success,
        Tone::Warning => p.warning,
        Tone::Danger => p.danger,
        Tone::Info => p.info,
        Tone::Neutral => p.border,
    })
}

/// The shape-based mark each tone takes (RFC-143), mirroring
/// `snora_widgets::design::notice::tone_mark`'s own exhaustive match
/// byte-for-byte: `Danger` takes the error mark, `Accent` (like
/// `Neutral`, which [`NoticeTone`] excludes) has none, since both tones
/// say no status.
fn tone_mark_shape(tone: NoticeTone) -> Option<MarkShape> {
    match tone {
        NoticeTone::Info => Some(MarkShape::Info),
        NoticeTone::Success => Some(MarkShape::Success),
        NoticeTone::Warning => Some(MarkShape::Warning),
        NoticeTone::Danger => Some(MarkShape::Error),
        NoticeTone::Accent => None,
    }
}

/// The dismiss "x", built to the closest achievable match for
/// `snora_widgets::design::notice::Notice`'s own internal dismiss button:
/// the same text size (`label_size`), the same horizontal padding its own
/// `BUTTON_DEFAULT_PADDING` uses (`10`, that constant's own doc comment
/// calls it "what `iced::widget::button` pads its content with when it is
/// not told otherwise" -- a documented default, not a private number, so
/// citing it here does not reach into `snora-widgets`' own `pub(crate)`
/// items), and the same ghost style.
///
/// **Two pieces this cannot match, both named rather than silently
/// dropped (RFC-079 Amendment A2 G2's own test on `boxed_notice_mark_and_
/// dismiss_tests` says which):**
/// - `Notice`'s own dismiss draws `snora_interaction::MarkGlyph::Cross`, a
///   vector glyph `snora-interaction`-private and not reachable from
///   `knotra-ui` (this module's own top doc comment) -- a literal glyph
///   character is the closest public-API approximation, and its own
///   natural width need not equal a vector glyph's.
/// - `Notice`'s own dismiss sets no explicit height (`BUTTON_DEFAULT_
///   PADDING`'s own `5`-top/bottom plus a `label_size` line gives it a
///   natural height under `BUTTON_HEIGHT`), which `button_height_guard.rs`
///   (RFC-073 D8) does not reach since it only scans knotra's own
///   `crates/`, not a pinned dependency's -- but this widget lives in
///   `crates/knotra-ui/src/widget/`, squarely inside that guard's scan,
///   and D8's own floor is a real hit-area requirement, not a formality
///   to route around. `BUTTON_HEIGHT` here matches what `ghost_control`
///   already gave this exact button before this amendment (unchanged,
///   not a new floor).
fn dismiss_button<'a, Message: Clone + 'a>(
    tokens: &Tokens,
    text_color: iced::Color,
    dismiss: NoticeAction<Message>,
) -> Element<'a, Message> {
    let t = tokens.clone();
    snora::design::control(
        tokens,
        text(dismiss.label)
            .size(snora::design::style::text::label_size(tokens))
            .color(text_color),
    )
    .height(super::layout::BUTTON_HEIGHT)
    .padding([0.0, 10.0])
    .id(dismiss.id)
    .on_press(dismiss.on_press)
    .style(move |_theme, status| snora::design::style::button::ghost(&t, status))
    .into()
}

fn boxed_notice<'a, Message: Clone + 'a>(
    tokens: &'a Tokens,
    tone: NoticeTone,
    title: Option<String>,
    sentences: Vec<String>,
    actions: Vec<NoticeAction<Message>>,
    dismiss: Option<NoticeAction<Message>>,
    details: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let text_color = snora::design::style::color::to_iced_color(tokens.palette.text_primary);
    let surface = snora::design::style::color::to_iced_color(tokens.palette.surface);
    let accent = tone_accent_color(tokens, tone.to_snora());
    let has_title = title.is_some();

    let mut content = column![].spacing(tokens.spacing.xs);
    if let Some(title) = title {
        content = content.push(
            text(title)
                .size(snora::design::style::text::title_size(tokens))
                .color(text_color),
        );
    }
    for sentence in sentences {
        content = content.push(
            text(sentence)
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens))
                .color(text_color)
                .width(Length::Fill),
        );
    }

    // RFC-079 Amendment A2 (G2): the mark sits level with the first
    // line of content, in this same row -- dismiss is a separate
    // sibling of the outer row below, never nested here and never in
    // the actions row. `first_line` mirrors `Notice::render()`'s own
    // choice (the title's size when there is one, the body's otherwise)
    // so the mark's slot height matches `Notice`'s exactly.
    let body_size = snora::design::style::text::body_size(tokens).0;
    let first_line = if has_title {
        snora::design::style::text::label_size(tokens).0
    } else {
        body_size
    };

    let mut top_row = row![].spacing(tokens.spacing.sm).align_y(Alignment::Start);
    if let Some(shape) = tone_mark_shape(tone) {
        top_row = top_row.push(ToneMark::new(
            shape,
            body_size,
            tone_mark::line_height_pixels(first_line),
            text_color,
            surface,
        ));
    }
    top_row = top_row.push(container(content).width(Length::Fill));

    let mut banner_col = column![top_row].spacing(tokens.spacing.sm);

    if !actions.is_empty() {
        // RFC-079 Amendment A2 (G1): `secondary_control` for the real
        // actions, matching what Read again/Use default settings already
        // looked like outside the box -- wrapping, so a narrow window
        // moves a control to a new line rather than shrinking it.
        let mut actions_row = row![].spacing(tokens.spacing.xs).align_y(Alignment::Center);
        for action in actions {
            actions_row = actions_row.push(super::secondary_control(
                tokens,
                action.label,
                action.on_press,
                action.id,
            ));
        }
        banner_col = banner_col.push(actions_row.wrap());
    }

    if let Some(details) = details {
        banner_col = banner_col.push(details);
    }

    let radius = tokens.radius.md;
    let mut outer_row = row![
        container(Space::new().width(Length::Fill).height(Length::Fill))
            .width(4.0)
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(iced::Background::Color(accent)),
                ..Default::default()
            }),
        container(banner_col)
            .padding([tokens.spacing.sm, tokens.spacing.md])
            .width(Length::Fill),
    ];
    // RFC-079 Amendment A2 (G1/G2): dismiss is this row's own third
    // sibling, never nested inside the `[sm, md]`-padded content
    // container above -- the same split `Notice::render()`'s own
    // `main_row` uses for its trailing controls container, so dismiss
    // lands at the same inset from the box's own top-right corner in
    // both paths (its own test says which). Padded `[sm, sm]`, matching
    // `Notice`'s own controls container exactly.
    if let Some(dismiss) = dismiss {
        outer_row = outer_row.push(
            container(dismiss_button(tokens, text_color, dismiss))
                .padding([tokens.spacing.sm, tokens.spacing.sm]),
        );
    }
    container(outer_row.height(Length::Shrink))
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(surface)),
            border: Border {
                color: accent,
                width: 1.0,
                radius: radius.into(),
            },
            ..Default::default()
        })
        .id(BOXED_NOTICE_ID)
        .into()
}

/// A fixed id on the boxed box itself (RFC-079 Amendment A1 §5), not a
/// per-call parameter -- nothing else gives this box any focus/operation
/// meaning, so a caller measuring it (e.g. "the actions lie wholly inside
/// the banner") can `iced_selector::id(BOXED_NOTICE_ID)` without `notice`
/// having to grow a parameter only tests need. Only the startup banner
/// takes the boxed path today, so it is unique in practice; even if a
/// second boxed notice is ever shown at once, this id carries no
/// behavior (unlike a focus-tracked control's), so a duplicate is
/// harmless to anything but a test that assumes uniqueness.
pub const BOXED_NOTICE_ID: &str = "knotra_ui.notice.box";

#[cfg(test)]
mod tests {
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
}

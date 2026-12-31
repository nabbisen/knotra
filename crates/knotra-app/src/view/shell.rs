//! RFC-034 R12/R13 — the persistent application shell.
//!
//! Replaces `view/workspace_tabs.rs`: a workspace switcher (name + attention
//! count, whose menu owns switch/create/rename/delete), Dashboard/History
//! navigation with an unambiguous active state, and a right cluster
//! (operation status, refresh, command palette, settings). Rendered into
//! `snora::AppLayout::header`; the switcher's dropdown renders into
//! `AppLayout::header_menu`, a separate engine layer positioned below this
//! bar (see `switcher_menu` below).
//!
//! **RFC-075 stage 2 §3:** every control in the bar itself (the switcher's
//! own trigger, Dashboard/History, Check now, the command palette, and
//! Settings) is now a `snora::design::control` — a real Tab stop with its
//! own ring, Enter/Space, and `.id(...)` (`view::ids::shell`). **The
//! switcher's dropdown stays knotra's own model until stage 3** (the
//! handoff's own carve-out): [`switcher_menu_layer_focus`] and
//! [`switcher_menu`] are unchanged below.

use iced::{
    Alignment, Element, Length,
    advanced::text::Wrapping,
    widget::{Space, column, container, row, text, tooltip},
};
use knotra_ui::widget::{self, BUTTON_HEIGHT, Tokens, centered_button_row, icon};

use crate::{
    message::{Message, WorkspaceMessage},
    state::{AppState, Screen},
    view::{ids, measured_responsive},
};

/// RFC-075 stage 3 §4: the workspace menu's own entry — the first
/// workspace row that is not the active one (`WorkspaceSwitched` starts a
/// change there, so the active row disables itself and is never the
/// entry); "Add workspace" if every workspace is somehow the active one
/// (a single-workspace menu).
pub fn switcher_menu_entry_id(state: &AppState) -> Option<iced::widget::Id> {
    if !state.workspace_mgr.switcher_open {
        return None;
    }
    let active_id = state
        .all_workspaces
        .get(state.active_workspace_idx)
        .map(|ws| ws.id);
    Some(
        state
            .all_workspaces
            .iter()
            .find(|ws| Some(&ws.id) != active_id.as_ref())
            .map(|ws| ids::switcher::row(&ws.id))
            .unwrap_or_else(ids::switcher::add_workspace),
    )
}

/// RFC-075 stage 3 §4: every enabled row's own id, in reading order — the
/// list ↓/↑ moves real focus among (`knotra_ui::widget::keyboard::
/// focus_among`), skipping the active workspace row (disabled) and
/// "Delete" when it is the workspace's only one.
pub fn switcher_menu_ids(state: &AppState) -> Vec<iced::widget::Id> {
    let active_id = state
        .all_workspaces
        .get(state.active_workspace_idx)
        .map(|ws| ws.id);
    let mut ids: Vec<iced::widget::Id> = state
        .all_workspaces
        .iter()
        .filter(|ws| Some(&ws.id) != active_id.as_ref())
        .map(|ws| ids::switcher::row(&ws.id))
        .collect();
    ids.push(ids::switcher::add_workspace());
    ids.push(ids::switcher::rename());
    if state.all_workspaces.len() > 1 {
        ids.push(ids::switcher::delete());
    }
    ids
}

/// Height of the persistent shell bar (RFC-033 D7: 48-52px). Also used to
/// position the switcher dropdown (`header_menu`) directly beneath it, since
/// `AppLayout` renders `header_menu` as its own full-window stack layer with
/// no positioning relative to the header — the content must place itself.
const SHELL_HEIGHT: f32 = 52.0;

/// Width of the switcher dropdown.
const SWITCHER_WIDTH: f32 = 260.0;

/// RFC-033 Amendment A2 §1: the horizontal gap `bar`'s own `row![...]`
/// below puts between every one of its children.
const BAR_SPACING: f32 = 8.0;

/// RFC-033 Amendment A2 §1: `bar`'s own left/right padding, both sides —
/// matches the literal `.padding([0, 12])` on `bar` below; kept as one
/// named constant so the budget computed for the workspace name and the
/// real row's own padding cannot drift apart.
const BAR_PADDING_X: f32 = 24.0;

/// RFC-033 Amendment A2 §1: the workspace name's own header element, for a
/// candidate `shown` string — the button-with-chevron shape (2+
/// workspaces) or the plain-text shape (1 workspace), exactly as `view()`
/// itself renders, so probing a candidate's natural width and rendering
/// the winning candidate for real both come from this one function, never
/// two separately maintained copies that could drift apart. No tooltip
/// here: a tooltip is an on-hover overlay, not part of normal layout, and
/// adds no width of its own to probe or measure (confirmed by reading
/// `iced::widget::tooltip`'s own `Widget::layout`, which lays out its
/// trigger content alone) — `view()` wraps the winning candidate in one,
/// conditionally, after choosing it.
fn header_candidate<'a>(
    tokens: &Tokens,
    multi_workspace: bool,
    shown: String,
) -> Element<'a, Message> {
    let name_text = text(shown)
        .size(snora::design::style::text::body_size(tokens))
        .line_height(snora::design::style::text::body_line_height(tokens))
        .wrapping(Wrapping::None);
    if multi_workspace {
        let t = tokens.clone();
        // RFC-073 D8: `BUTTON_HEIGHT` — a header control.
        snora::design::control(
            tokens,
            centered_button_row(
                row![name_text, widget::icon::icon_element(&icon::chevron_down())].spacing(6),
            ),
        )
        .height(Length::Fixed(BUTTON_HEIGHT))
        .id(ids::shell::workspace_switcher())
        .padding([0.0, 12.0])
        .on_press(Message::Workspace(WorkspaceMessage::SwitcherToggled))
        .style(move |_theme, status| widget::style::ghost(&t, status))
        .into()
    } else {
        container(name_text).id(ids::shell::workspace_name()).into()
    }
}

/// `full`, cut to its first `keep` characters (never splitting one), with
/// a trailing "…" when `keep` is less than `full`'s own character count.
/// iced 0.14/snora 0.72 have no ellipsis-on-overflow text feature
/// (confirmed: `iced::advanced::text::Wrapping` only wraps or does not —
/// nothing truncates on its own) — this draws the plain Unicode ellipsis
/// character, which both this font and every other the project ships
/// draws like any other glyph. Character-based, not grapheme-based: this
/// project's own translated and user-typed text has no combining-mark
/// case that would need the distinction (no new dependency was added to
/// cut by grapheme cluster instead).
fn candidate_name(full: &str, keep: usize) -> String {
    let char_count = full.chars().count();
    if keep >= char_count {
        full.to_owned()
    } else {
        let mut out: String = full.chars().take(keep).collect();
        out.push('…');
        out
    }
}

// RFC-012 R12: the current destination is the *most* salient item —
// `secondary` (Active) when it is, `ghost` otherwise. `Control`'s own
// ring draws the keyboard-focus indicator now; nothing here keys off it
// directly any more (RFC-075 D1).
//
// RFC-075 Amendment A2: the current tab always has an `on_press`, never
// `on_press_maybe((!active).then_some(...))`. A disabled control is not
// a focus target (confirmed in `snora-0.69.0`/`snora-interaction`'s own
// source), so disabling the tab the moment it becomes current is what
// sent focus to its neighbour (Refresh) after Enter switched the screen.
// `Control::keeps_focus` does not help here either: its own doc says a
// disabled control's declaration "has no effect" — tested, confirmed
// empirically, not just read. Enabling it is therefore both necessary
// and sufficient on its own: nothing else in the header bar changes
// count or position when the screen below it does, so the undeclared
// default (focus returns to the same, still-present control) already
// keeps focus here; `keeps_focus` would add a call for no further
// effect. Pressing the current tab again still publishes `Navigate` (the
// facade has no "focus stop, publishes nothing" — that is
// `snora_interaction::Control::focus_only`, not re-exported by
// `snora::design::control`), but `Message::Navigate`'s own handler is a
// no-op when the screen does not change.
///
/// RFC-033 Amendment A2 §1: a plain function, not an inline closure — it
/// needs to be built once for a `measured_responsive_width` probe (whose
/// own natural width never depends on the workspace name) and once more
/// for the real content, and a `String` label cannot be shared between
/// two `Fn` closures without an explicit clone at every call site either
/// way; a named function makes both call sites look the same.
fn nav_control_el<'a>(
    tokens: &Tokens,
    label: String,
    active: bool,
    target: Screen,
    id: iced::widget::Id,
) -> Element<'a, Message> {
    let t = tokens.clone();
    snora::design::control(
        tokens,
        centered_button_row(row![
            text(label)
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens))
        ]),
    )
    .height(Length::Fixed(BUTTON_HEIGHT))
    .id(id)
    .padding([0.0, 12.0])
    .on_press(Message::Navigate(target))
    .style(move |_theme, status| {
        if active {
            widget::style::secondary(&t, iced::widget::button::Status::Active)
        } else {
            widget::style::ghost(&t, status)
        }
    })
    .into()
}

/// RFC-033 Amendment A3 rules 2/3, pure: whether "Refreshing…" fits the
/// room genuinely left over once the name and cluster have taken their
/// own width, and whether the refresh button's own tooltip should carry
/// the same text instead when it does not fit. Pulled out of `view`'s own
/// closure so `shell_name_budget.rs`'s own tests can exercise the
/// decision directly, with hand-picked numbers, rather than needing to
/// simulate a real tooltip hover to observe it.
pub(crate) fn status_shown_and_tooltip(
    is_refreshing: bool,
    status_candidate_width: f32,
    leftover: f32,
) -> (bool, bool) {
    let status_shown = is_refreshing && status_candidate_width <= leftover.max(0.0);
    let show_refresh_tooltip = is_refreshing && !status_shown;
    (status_shown, show_refresh_tooltip)
}

/// RFC-033 Amendment A3 rule 1: `shown` is decided by the real room left
/// *after* the workspace name has already taken its own refresh-
/// independent width — never by `is_refreshing` directly — so the name's
/// own budget (computed without this text at all, per rule 1) and
/// whether this text actually gets to render never disagree with each
/// other.
fn status_text_el<'a>(tokens: &Tokens, shown: bool, checking_label: &str) -> Element<'a, Message> {
    if shown {
        text(checking_label.to_owned())
            .size(snora::design::style::text::body_size(tokens))
            .line_height(snora::design::style::text::body_line_height(tokens))
            .into()
    } else {
        Space::new().width(Length::Shrink).into()
    }
}

// RFC-071 D10: Refresh, the command palette and Settings show their own
// name beside the icon in the standard and wide bands; the compact band
// keeps the icon-only control with today's tooltip, unchanged.
//
// RFC-033 Amendment A3 rule 3: `tooltip_text`, when given, replaces the
// button's own usual label as its tooltip — compact already always shows
// one; the standard/wide forms gain one only for this one case, where
// they otherwise have none at all.
fn refresh_button_el<'a>(
    tokens: &Tokens,
    compact: bool,
    is_refreshing: bool,
    check_now_label: &str,
    tooltip_text: Option<&str>,
) -> Element<'a, Message> {
    let on_press =
        (!is_refreshing).then_some(Message::Workspace(WorkspaceMessage::RefreshRequested));
    if compact {
        icon_control_with_tooltip(
            tokens,
            &icon::refresh(),
            tooltip_text.unwrap_or(check_now_label).to_owned(),
            on_press,
            ids::shell::refresh(),
            false,
        )
    } else {
        header_icon_control_maybe_tooltip(
            tokens,
            &icon::refresh(),
            check_now_label.to_owned(),
            on_press,
            ids::shell::refresh(),
            tooltip_text.map(ToOwned::to_owned),
        )
    }
}

fn palette_button_el<'a>(
    tokens: &Tokens,
    compact: bool,
    palette_label: &str,
) -> Element<'a, Message> {
    let on_press = Some(Message::Palette(crate::message::PaletteMessage::Opened));
    if compact {
        icon_control_with_tooltip(
            tokens,
            &icon::command_palette(),
            palette_label.to_owned(),
            on_press,
            ids::shell::palette(),
            false,
        )
    } else {
        header_icon_control(
            tokens,
            &icon::command_palette(),
            palette_label.to_owned(),
            on_press,
            ids::shell::palette(),
            false,
        )
    }
}

/// RFC-089 D8: `is_current` — Settings is a destination like Dashboard and
/// History, and looks current the same way, through [`icon_control_with_tooltip`]
/// or [`header_icon_control`]'s own new state rather than a style built here.
fn settings_button_el<'a>(
    tokens: &Tokens,
    compact: bool,
    settings_label: &str,
    is_current: bool,
) -> Element<'a, Message> {
    let on_press = Some(Message::Navigate(Screen::Settings));
    if compact {
        icon_control_with_tooltip(
            tokens,
            &icon::settings(),
            settings_label.to_owned(),
            on_press,
            ids::shell::settings(),
            is_current,
        )
    } else {
        header_icon_control(
            tokens,
            &icon::settings(),
            settings_label.to_owned(),
            on_press,
            ids::shell::settings(),
            is_current,
        )
    }
}

/// RFC-033 Amendment A3 §5: the sibling probes' own fixed positions in
/// `sizes` — nothing here ever depends on the workspace name's own
/// length, so this stays a plain, constant-size array regardless of how
/// long a name this window's `view()` call is asked to show.
const NAV_DASHBOARD: usize = 0;
const NAV_HISTORY: usize = 1;
const REFRESH_COMPACT: usize = 2;
const REFRESH_FULL: usize = 3;
const PALETTE_COMPACT: usize = 4;
const PALETTE_FULL: usize = 5;
const SETTINGS_COMPACT: usize = 6;
const SETTINGS_FULL: usize = 7;
const STATUS_CANDIDATE: usize = 8;
const SIBLING_COUNT: usize = 9;

// RFC-033 Amendment A2 §1 / A3: the real row has the name's own slot,
// the two nav tabs, `Space::Fill`, the status slot, and the three
// right-hand controls — 8 children in all, 7 gaps between them. Still
// true under A3: the right-hand cluster always renders exactly 3
// controls (compact or full, never a mix), and the status slot always
// renders exactly one child (text or an empty `Space`), so the real
// row's own shape never changes size.
const GAP_COUNT: usize = 7;

pub fn view(state: &AppState) -> Element<'_, Message> {
    let tokens = &state.theme.tokens;

    let workspace_name = state
        .workspace
        .as_ref()
        .map(|ws| ws.name.as_str())
        .unwrap_or_else(|| state.t("dashboard.no_workspace"))
        .to_owned();
    let multi_workspace = state.all_workspaces.len() > 1;
    let char_count = workspace_name.chars().count();

    let dashboard_active = matches!(state.screen, Screen::Dashboard);
    let history_active = matches!(state.screen, Screen::History);
    // RFC-089 D8: Settings is a destination too, like Dashboard/History —
    // it should look current for the same reason they do.
    let settings_active = matches!(state.screen, Screen::Settings);
    let dashboard_label = state.t("nav.dashboard").to_owned();
    let history_label = state.t("nav.history").to_owned();
    let is_refreshing = state.is_refreshing;
    let checking_label = state.t("plain.status.checking").to_owned();
    let check_now_label = state.t("plain.check_now").to_owned();
    let palette_label = state.t("palette.title").to_owned();
    let settings_label = state.t("nav.settings").to_owned();

    // RFC-033 Amendment A4 §1: both forms of the right-hand cluster's
    // three controls are still probed, unconditionally — `view` below
    // picks whichever `WidthMode::from_width(available.width)` calls for
    // (compact: icons only; standard/wide: icons and words), never from
    // the name's own length and never from `state.width_mode` itself
    // (fed by resize events, and possibly stale relative to this
    // closure's own freshly measured `available.width`).
    let d1 = dashboard_label.clone();
    let h1 = history_label.clone();
    let cn1 = check_now_label.clone();
    let cn2 = check_now_label.clone();
    let p1 = palette_label.clone();
    let p2 = palette_label.clone();
    let s1 = settings_label.clone();
    let s2 = settings_label.clone();
    let c1 = checking_label.clone();
    let refresh_on_press =
        (!is_refreshing).then_some(Message::Workspace(WorkspaceMessage::RefreshRequested));
    let refresh_on_press_2 = refresh_on_press.clone();
    let palette_on_press = Some(Message::Palette(crate::message::PaletteMessage::Opened));
    let palette_on_press_2 = palette_on_press.clone();
    let settings_on_press = Some(Message::Navigate(Screen::Settings));
    let settings_on_press_2 = settings_on_press.clone();
    let sibling_probes: Vec<measured_responsive::Probe<'_>> = vec![
        Box::new(move || {
            nav_control_el(
                tokens,
                d1.clone(),
                dashboard_active,
                Screen::Dashboard,
                ids::shell::nav_dashboard(),
            )
        }),
        Box::new(move || {
            nav_control_el(
                tokens,
                h1.clone(),
                history_active,
                Screen::History,
                ids::shell::nav_history(),
            )
        }),
        Box::new(move || {
            icon_control_with_tooltip(
                tokens,
                &icon::refresh(),
                cn1.clone(),
                refresh_on_press.clone(),
                ids::shell::refresh(),
                false,
            )
        }),
        Box::new(move || {
            header_icon_control(
                tokens,
                &icon::refresh(),
                cn2.clone(),
                refresh_on_press_2.clone(),
                ids::shell::refresh(),
                false,
            )
        }),
        Box::new(move || {
            icon_control_with_tooltip(
                tokens,
                &icon::command_palette(),
                p1.clone(),
                palette_on_press.clone(),
                ids::shell::palette(),
                false,
            )
        }),
        Box::new(move || {
            header_icon_control(
                tokens,
                &icon::command_palette(),
                p2.clone(),
                palette_on_press_2.clone(),
                ids::shell::palette(),
                false,
            )
        }),
        Box::new(move || {
            icon_control_with_tooltip(
                tokens,
                &icon::settings(),
                s1.clone(),
                settings_on_press.clone(),
                ids::shell::settings(),
                settings_active,
            )
        }),
        Box::new(move || {
            header_icon_control(
                tokens,
                &icon::settings(),
                s2.clone(),
                settings_on_press_2.clone(),
                ids::shell::settings(),
                settings_active,
            )
        }),
        Box::new(move || status_text_el(tokens, true, &c1)),
    ];
    debug_assert_eq!(sibling_probes.len(), SIBLING_COUNT);

    let measured = measured_responsive::measured_responsive_width(
        sibling_probes,
        move |available, sizes, measure| {
            let nav_width = sizes[NAV_DASHBOARD].width + sizes[NAV_HISTORY].width;
            let cluster_compact_width = sizes[REFRESH_COMPACT].width
                + sizes[PALETTE_COMPACT].width
                + sizes[SETTINGS_COMPACT].width;
            let cluster_full_width =
                sizes[REFRESH_FULL].width + sizes[PALETTE_FULL].width + sizes[SETTINGS_FULL].width;
            let status_candidate_width = sizes[STATUS_CANDIDATE].width;
            let fixed_gaps = BAR_SPACING * GAP_COUNT as f32;

            // RFC-033 Amendment A3 rule 1: the name's own budget never
            // reads the status text's width at all — only `nav_width`,
            // whichever cluster form is chosen below, and the row's own
            // fixed gaps/padding. Its own chosen `keep` is therefore
            // identical whether or not a refresh is under way.
            let name_budget_for = |cluster_width: f32| {
                (available.width - nav_width - cluster_width - fixed_gaps - BAR_PADDING_X).max(0.0)
            };

            // RFC-033 Amendment A4 §1: icons only in the compact band,
            // icons and words in standard/wide — decided purely by
            // `WidthMode::from_width(available.width)`, nothing else.
            // Amendment A3's own version of this decision instead
            // maximised the cluster (preferred the full, icon+label form
            // whenever the name still had room for a bare "…"), which in
            // practice cut the name at ordinary sizes just to spell out
            // "Command palette" in full — the opposite of RFC-071 D10's
            // "icons only in the compact band." `available.width`, not
            // `state.width_mode`: that field is fed by resize events and
            // may be stale relative to this closure's own freshly
            // measured width.
            let use_full_cluster = !matches!(
                crate::view::dashboard::WidthMode::from_width(available.width),
                crate::view::dashboard::WidthMode::Compact
            );
            let cluster_width = if use_full_cluster {
                cluster_full_width
            } else {
                cluster_compact_width
            };
            let compact = !use_full_cluster;

            let name_budget = name_budget_for(cluster_width);

            // RFC-033 Amendment A3 rule 5: a binary search over `keep`,
            // not one probe per candidate — a candidate's own measured
            // width never shrinks as `keep` grows, so "the largest `keep`
            // that still fits" is exactly the classic
            // last-true-in-a-monotonic-sequence search: at most
            // `ceil(log2(char_count)) + 1` more `measure` calls, about a
            // dozen even at this handoff's own 300-letter stress case,
            // never growing without bound the way probing every `keep` up
            // front did. `lo` starts at 0 (the name's own bare "…"
            // candidate) and never moves below it, so when not even "…"
            // fits the budget this cluster choice left (a window narrower
            // than `knotra` asks for, or a window manager that ignores
            // that ask), the search still ends at `keep = 0` rather than
            // looping or panicking — the bare "…" is drawn even though it
            // overflows its own allotted space.
            let mut fits = |keep: usize| -> bool {
                measure(header_candidate(
                    tokens,
                    multi_workspace,
                    candidate_name(&workspace_name, keep),
                ))
                .width
                    <= name_budget
            };
            let mut lo = 0usize;
            let mut hi = char_count;
            while lo < hi {
                let mid = lo + (hi - lo).div_ceil(2);
                if fits(mid) {
                    lo = mid;
                } else {
                    hi = mid - 1;
                }
            }
            let keep = lo;

            let shown = candidate_name(&workspace_name, keep);
            let cut = keep < char_count;
            let name_width =
                measure(header_candidate(tokens, multi_workspace, shown.clone())).width;
            let header = header_candidate(tokens, multi_workspace, shown);
            let workspace_header: Element<'_, Message> = if cut {
                // RFC-071 Amendment A3 D14: a tooltip is a transient hint —
                // `body_small`, the same size `icon_control_with_tooltip`'s
                // own tooltip already uses.
                let full_name_tooltip = widget::overlay::raised_card(
                    tokens,
                    text(workspace_name.clone())
                        .size(snora::design::style::text::body_small_size(tokens))
                        .line_height(snora::design::style::text::body_small_line_height(tokens)),
                );
                tooltip(header, full_name_tooltip, tooltip::Position::Bottom).into()
            } else {
                header
            };

            // RFC-033 Amendment A3 rules 2/3: "Refreshing…" only ever
            // shows in the slack genuinely left over once the name (at
            // its own, refresh-independent width) and the chosen cluster
            // have already taken their own room — never cut, never
            // squeezing anything else. When it does not fit, the refresh
            // button's own tooltip carries the same text instead, so the
            // information is never simply lost.
            let leftover = available.width
                - nav_width
                - cluster_width
                - name_width
                - fixed_gaps
                - BAR_PADDING_X;
            let (status_shown, show_refresh_tooltip) =
                status_shown_and_tooltip(is_refreshing, status_candidate_width, leftover);
            let refresh_tooltip_override = show_refresh_tooltip.then_some(checking_label.as_str());

            let bar = row![
                workspace_header,
                nav_control_el(
                    tokens,
                    dashboard_label.clone(),
                    dashboard_active,
                    Screen::Dashboard,
                    ids::shell::nav_dashboard(),
                ),
                nav_control_el(
                    tokens,
                    history_label.clone(),
                    history_active,
                    Screen::History,
                    ids::shell::nav_history(),
                ),
                Space::new().width(Length::Fill),
                status_text_el(tokens, status_shown, &checking_label),
                refresh_button_el(
                    tokens,
                    compact,
                    is_refreshing,
                    &check_now_label,
                    refresh_tooltip_override,
                ),
                palette_button_el(tokens, compact, &palette_label),
                settings_button_el(tokens, compact, &settings_label, settings_active),
            ]
            .spacing(BAR_SPACING)
            .align_y(Alignment::Center)
            .padding([0, 12]);

            // RFC-033 Amendment A1 §4: found live by the walk, not assumed —
            // this row had no vertical alignment of its own room to use,
            // since its own (Shrink) height equalled its tallest child's
            // exactly — nothing to centre within. Now `Fill`-height (this
            // whole bar is built inside `measured_responsive_width`, itself
            // `Shrink`-height against the outer container's own
            // `Fixed(SHELL_HEIGHT)` — see `view()`'s own final
            // `container(...)` below, unchanged since Amendment A1), the
            // row's pre-existing `.align_y(Center)` now has real room: 8px
            // spare at `SHELL_HEIGHT` (52px) against `BUTTON_HEIGHT` (44px),
            // 4px above and below every control's own focus ring.
            bar.height(Length::Fill).into()
        },
    );

    container(measured)
        .width(Length::Fill)
        .height(Length::Fixed(SHELL_HEIGHT))
        .align_y(Alignment::Center)
        .into()
}

/// The compact band's icon-only header control, with today's tooltip, on
/// `snora::design::control`.
///
/// RFC-089 D8: `current`, styled like `nav_control_el`'s own `active` — every
/// other caller (Refresh, the command palette) passes `false`, unchanged.
fn icon_control_with_tooltip<'a>(
    tokens: &Tokens,
    icon: &snora::Icon,
    accessible_label: impl Into<String>,
    on_press: Option<Message>,
    id: iced::widget::Id,
    current: bool,
) -> Element<'a, Message> {
    let t = tokens.clone();
    let btn = snora::design::control(
        tokens,
        centered_button_row(row![widget::icon::icon_element(icon)]),
    )
    .height(Length::Fixed(BUTTON_HEIGHT))
    .width(Length::Fixed(BUTTON_HEIGHT))
    .id(id)
    .on_press_maybe(on_press)
    .style(move |_theme, status| {
        if current {
            widget::style::secondary(&t, iced::widget::button::Status::Active)
        } else {
            widget::style::ghost(&t, status)
        }
    });

    tooltip(
        btn,
        widget::overlay::raised_card(
            tokens,
            // RFC-071 Amendment A3 D14: a tooltip is a transient hint, not
            // primary content read to act — `body_small`, today's size.
            text(accessible_label.into())
                .size(snora::design::style::text::body_small_size(tokens))
                .line_height(snora::design::style::text::body_small_line_height(tokens)),
        ),
        tooltip::Position::Bottom,
    )
    .into()
}

/// The standard/wide bands' icon-and-label header control, on
/// `snora::design::control`.
///
/// RFC-089 D8: `current`, styled like `nav_control_el`'s own `active` — every
/// other caller (Refresh, the command palette) passes `false`, unchanged.
fn header_icon_control<'a>(
    tokens: &Tokens,
    icon: &snora::Icon,
    label: impl Into<String>,
    on_press: Option<Message>,
    id: iced::widget::Id,
    current: bool,
) -> Element<'a, Message> {
    let t = tokens.clone();
    snora::design::control(
        tokens,
        centered_button_row(
            row![
                widget::icon::icon_element_sized(icon, 16.0),
                text(label.into())
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
            ]
            .spacing(6),
        ),
    )
    .height(Length::Fixed(BUTTON_HEIGHT))
    .id(id)
    .padding([0.0, 12.0])
    .on_press_maybe(on_press)
    .style(move |_theme, status| {
        if current {
            widget::style::secondary(&t, iced::widget::button::Status::Active)
        } else {
            widget::style::ghost(&t, status)
        }
    })
    .into()
}

/// As [`header_icon_control`], except with `tooltip_text` wrapped around
/// it when given — RFC-033 Amendment A3 rule 3: the standard/wide bands'
/// icon+label control has no tooltip at all today (its own label already
/// carries the name); the refresh button gains one only while "Refreshing…"
/// itself has no room to show as the header's own status text, so the
/// information is never simply lost.
fn header_icon_control_maybe_tooltip<'a>(
    tokens: &Tokens,
    icon: &snora::Icon,
    label: impl Into<String>,
    on_press: Option<Message>,
    id: iced::widget::Id,
    tooltip_text: Option<String>,
) -> Element<'a, Message> {
    let control = header_icon_control(tokens, icon, label, on_press, id, false);
    match tooltip_text {
        Some(text_value) => tooltip(
            control,
            widget::overlay::raised_card(
                tokens,
                // RFC-071 Amendment A3 D14: a tooltip is a transient hint —
                // `body_small`, the same size every other header tooltip
                // already uses.
                text(text_value)
                    .size(snora::design::style::text::body_small_size(tokens))
                    .line_height(snora::design::style::text::body_small_line_height(tokens)),
            ),
            tooltip::Position::Bottom,
        )
        .into(),
        None => control,
    }
}

/// The switcher's dropdown content, rendered through `AppLayout::header_menu`
/// when open. `None` when closed — callers must not set the layout slot at
/// all in that case (an empty `Some` would still opt into the click-outside
/// backdrop per `AppLayout` semantics).
///
/// RFC-075 stage 3 §4: "a list on its own" — every row here is now a real
/// snora control and Tab stop (unlike the command palette's/Change work
/// area's own highlight-only lists); ↓/↑ move real focus between them
/// (`switcher_menu_ids`, driven from `app.rs`), wrapping, skipping
/// disabled rows.
pub fn switcher_menu(state: &AppState) -> Option<Element<'_, Message>> {
    if !state.workspace_mgr.switcher_open {
        return None;
    }

    let tokens = &state.theme.tokens;
    let active_id = state
        .all_workspaces
        .get(state.active_workspace_idx)
        .map(|ws| ws.id);

    let mut items = column![].spacing(2);
    for ws in &state.all_workspaces {
        let is_active = Some(&ws.id) == active_id.as_ref();
        // R1: disabling the active workspace's own row carried no
        // indication at all of why. RFC-089 D2: this used to reuse
        // `plain.switch.reason_current`, "Change work area"'s own key
        // (`context_switch.rs`'s `reason_key`) -- one string standing for
        // two different things, a workspace here and a work area there.
        // `workspace.switcher.reason_current` is this row's own key now.
        // RFC-073 D8: `SMALL_BUTTON_HEIGHT` — a menu row.
        // RFC-089 Amendment A1 §1: `reasoned_ghost_row_maybe`, not
        // `reasoned_control_maybe` — this row is borderless, so its
        // reason must sit under the label, not the row's own invisible
        // edge.
        items = items.push(widget::reasoned_ghost_row_maybe(
            tokens,
            ws.name.clone(),
            (!is_active).then_some(Message::Workspace(WorkspaceMessage::WorkspaceSwitched(
                ws.id,
            ))),
            is_active.then(|| state.t("workspace.switcher.reason_current")),
            widget::style::ghost,
            ids::switcher::row(&ws.id),
        ));
    }

    // RFC-033 Amendment A6, K1: the switcher exists only when
    // `all_workspaces.len() > 1` (the guard at the top of this function),
    // and that is the exact condition that would disable Delete — so
    // inside the switcher, Delete is always enabled. A plain control, not
    // a `*_maybe` with a reason line that can never show.
    let content = column![
        items,
        widget::ghost_control(
            tokens,
            state.t("plain.add_workspace"),
            Message::Workspace(WorkspaceMessage::CreateWorkspaceDialogOpened),
            ids::switcher::add_workspace(),
        ),
        widget::ghost_control(
            tokens,
            state.t("workspace.rename.short"),
            Message::Workspace(WorkspaceMessage::RenameWorkspaceDialogOpened),
            ids::switcher::rename(),
        ),
        widget::danger_control(
            tokens,
            state.t("workspace.delete.short"),
            Message::Workspace(WorkspaceMessage::DeleteWorkspaceRequested),
            ids::switcher::delete(),
        ),
    ]
    .spacing(2)
    .width(Length::Fixed(SWITCHER_WIDTH));

    let surface = widget::overlay::raised_card(tokens, content);

    Some(knotra_ui::widget::focus_by_id_window(
        container(surface).padding(iced::Padding {
            top: SHELL_HEIGHT + 4.0,
            left: 8.0,
            ..iced::Padding::ZERO
        }),
        &[],
    ))
}

#[cfg(test)]
mod tests;

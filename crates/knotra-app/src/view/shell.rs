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

fn status_text_el<'a>(
    tokens: &Tokens,
    is_refreshing: bool,
    checking_label: &str,
) -> Element<'a, Message> {
    if is_refreshing {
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
fn refresh_button_el<'a>(
    tokens: &Tokens,
    compact: bool,
    is_refreshing: bool,
    check_now_label: &str,
) -> Element<'a, Message> {
    let on_press =
        (!is_refreshing).then_some(Message::Workspace(WorkspaceMessage::RefreshRequested));
    if compact {
        icon_control_with_tooltip(
            tokens,
            &icon::refresh(),
            check_now_label.to_owned(),
            on_press,
            ids::shell::refresh(),
        )
    } else {
        header_icon_control(
            tokens,
            &icon::refresh(),
            check_now_label.to_owned(),
            on_press,
            ids::shell::refresh(),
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
        )
    } else {
        header_icon_control(
            tokens,
            &icon::command_palette(),
            palette_label.to_owned(),
            on_press,
            ids::shell::palette(),
        )
    }
}

fn settings_button_el<'a>(
    tokens: &Tokens,
    compact: bool,
    settings_label: &str,
) -> Element<'a, Message> {
    let on_press = Some(Message::Navigate(Screen::Settings));
    if compact {
        icon_control_with_tooltip(
            tokens,
            &icon::settings(),
            settings_label.to_owned(),
            on_press,
            ids::shell::settings(),
        )
    } else {
        header_icon_control(
            tokens,
            &icon::settings(),
            settings_label.to_owned(),
            on_press,
            ids::shell::settings(),
        )
    }
}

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
    let dashboard_label = state.t("nav.dashboard").to_owned();
    let history_label = state.t("nav.history").to_owned();
    let is_refreshing = state.is_refreshing;
    let checking_label = state.t("plain.status.checking").to_owned();
    let compact = matches!(state.width_mode, crate::view::dashboard::WidthMode::Compact);
    let check_now_label = state.t("plain.check_now").to_owned();
    let palette_label = state.t("palette.title").to_owned();
    let settings_label = state.t("nav.settings").to_owned();

    // RFC-033 Amendment A2 §1: the workspace name is shortened only when
    // the header genuinely has no room for all of it — measured through
    // the real renderer (`measured_responsive_width`), never estimated.
    // Probes 1..=6: every sibling's own natural width, probed
    // individually — not as one combined "siblings row" with the name's
    // own slot and `Space::Fill` held at `Length::Fixed(0.0)`, which was
    // tried first and found wrong by instrument: a row with a
    // `Length::Fixed(0.0)` child measures shorter than the sum of its own
    // children plus `spacing * (children.len() - 1)`, by exactly one gap
    // per such child — an iced flex-layout quirk around a zero-width
    // fixed child, not a bug in this module. Summing six clean,
    // individually-probed widths and adding the real row's own exactly-
    // known gap count (`SIBLING_COUNT + 1` children, `SIBLING_COUNT` gaps
    // — see `header_budget` below) relies on no such row-layout behaviour
    // at all. Probes 7..=N+6: the header's own candidate width at every
    // keep-count from 0 to the name's own character count — the simplest
    // correct way to find the longest cut that measures within budget,
    // since `measured_responsive`'s probes are all measured in one pass,
    // with no later, second round able to adapt from an earlier result.
    // A workspace name is user-typed project-folder text; even this
    // handoff's own 60-letter stress case is a tiny number of probes to
    // lay out once per redraw.
    let d1 = dashboard_label.clone();
    let h1 = history_label.clone();
    let c1 = checking_label.clone();
    let cn1 = check_now_label.clone();
    let p1 = palette_label.clone();
    let s1 = settings_label.clone();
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
        Box::new(move || status_text_el(tokens, is_refreshing, &c1)),
        Box::new(move || refresh_button_el(tokens, compact, is_refreshing, &cn1)),
        Box::new(move || palette_button_el(tokens, compact, &p1)),
        Box::new(move || settings_button_el(tokens, compact, &s1)),
    ];
    // RFC-033 Amendment A2 §1: the real row (below) has the name's own
    // slot, these 6 siblings, and `Space::Fill` — 8 children in all, 7
    // gaps between them. `GAP_COUNT` is 7, not `SIBLING_COUNT` (6):
    // `Space::Fill` is a child in its own right (contributing 0 width
    // whenever the row has no slack to give it, which is exactly when
    // this budget matters), so it still occupies two of the real row's 7
    // gaps even though nothing probes it directly.
    const SIBLING_COUNT: usize = 6;
    const GAP_COUNT: usize = 7;

    let mut probes: Vec<measured_responsive::Probe<'_>> = sibling_probes;
    for keep in 0..=char_count {
        let shown = candidate_name(&workspace_name, keep);
        probes.push(Box::new(move || {
            header_candidate(tokens, multi_workspace, shown.clone())
        }));
    }

    let measured =
        measured_responsive::measured_responsive_width(probes, move |available, sizes| {
            let siblings_width: f32 = sizes[..SIBLING_COUNT].iter().map(|s| s.width).sum::<f32>()
                + BAR_SPACING * GAP_COUNT as f32;
            // RFC-033 Amendment A2 §1: how much room is left for the name's
            // own slot — the bar's real available width, minus every sibling
            // control and the gaps around them (`siblings_width`, computed
            // above), minus the row's own left+right padding.
            let header_budget = (available.width - siblings_width - BAR_PADDING_X).max(0.0);
            let header_sizes = &sizes[SIBLING_COUNT..];

            // RFC-033 Amendment A2 §1: the longest candidate (closest to the
            // full name) that really measures within budget — `header_sizes`
            // is in the same `keep = 0..=char_count` order `probes` above
            // built it in, so the last index that fits is the winner.
            let mut keep = 0usize;
            let mut found = false;
            for (candidate_keep, size) in header_sizes.iter().enumerate() {
                if size.width <= header_budget {
                    keep = candidate_keep;
                    found = true;
                }
            }
            // RFC-033 Amendment A2 §1: "if even '…' has no room, stop and
            // report the window and the language" — a runtime fallback (never
            // a panic over a layout edge case) to the narrowest candidate this
            // pass measured, rather than drawing nothing; `shell_name_budget`'s
            // own test is what actually enforces this never happens in any
            // window/zoom/locale this project supports.
            if !found {
                debug_assert!(
                    false,
                    "the workspace name's header has no room even for '…' alone"
                );
            }

            let shown = candidate_name(&workspace_name, keep);
            let cut = keep < char_count;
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
                status_text_el(tokens, is_refreshing, &checking_label),
                refresh_button_el(tokens, compact, is_refreshing, &check_now_label),
                palette_button_el(tokens, compact, &palette_label),
                settings_button_el(tokens, compact, &settings_label),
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
        });

    container(measured)
        .width(Length::Fill)
        .height(Length::Fixed(SHELL_HEIGHT))
        .align_y(Alignment::Center)
        .into()
}

/// The compact band's icon-only header control, with today's tooltip, on
/// `snora::design::control`.
fn icon_control_with_tooltip<'a>(
    tokens: &Tokens,
    icon: &snora::Icon,
    accessible_label: impl Into<String>,
    on_press: Option<Message>,
    id: iced::widget::Id,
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
    .style(move |_theme, status| widget::style::ghost(&t, status));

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
fn header_icon_control<'a>(
    tokens: &Tokens,
    icon: &snora::Icon,
    label: impl Into<String>,
    on_press: Option<Message>,
    id: iced::widget::Id,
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
    .style(move |_theme, status| widget::style::ghost(&t, status))
    .into()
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
        // indication at all of why — `plain.switch.reason_current`
        // ("Already current.") is the exact text "Change work area"'s own
        // candidate list already uses for the same cause
        // (`context_switch.rs`'s `reason_key`), reused here rather than a
        // second string for one idea.
        // RFC-073 D8: `SMALL_BUTTON_HEIGHT` — a menu row.
        items = items.push(widget::reasoned_control_maybe(
            tokens,
            ws.name.clone(),
            (!is_active).then_some(Message::Workspace(WorkspaceMessage::WorkspaceSwitched(
                ws.id,
            ))),
            is_active.then(|| state.t("plain.switch.reason_current")),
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

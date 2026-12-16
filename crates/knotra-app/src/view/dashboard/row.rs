//! A single dashboard project row: identity, status/progress summary, and
//! the tier-specific action.

use iced::widget::{Space, column, container, row, text};
use iced::{Alignment, Element, Length};
#[cfg(test)]
use knotra_ui::widget::centered_button_label;
use knotra_ui::widget::{
    Tokens, body_badge_diameter, centered_button_row, checkbox_control_unlabeled, name_link,
    status_badge,
};
use knotra_vcs::model::project::Project;

use crate::{
    message::{ConflictOpsMessage, DetailPanelMessage, Message, SelectionMessage},
    state::{
        AppState,
        dashboard::{
            DashboardCause, DashboardEntry, DashboardTier, ProgressKind, badge_for_all_set,
            badge_for_cause, badge_for_loading, badge_for_progress, workspace_has_mixed_vcs_kinds,
        },
    },
    view::ids,
};

use super::width_mode::WidthMode;

/// Bounded row-track widths (R9), sized for the 1000-1279px standard-width
/// breakpoint (`.git-exclude/reviewed/062-...md` "Standard, 1000-1279px:
/// bounded three-track project rows"): identity, then status/progress, then
/// the tier action, each a fixed width rather than `FillPortion` so the
/// three columns line up down the entire list. Originally measured against
/// a 1000px window (a now-removed 180px sidebar from an earlier shell
/// layout left ~820px of content, minus the dashboard body's 24px
/// horizontal padding, the row's own 16px padding, and 16px of
/// inter-column spacing, leaving ~764px before a scrollbar), with the
/// original sum (700px of tracks + 16px of gaps = 716px) keeping a margin
/// at that floor. The sidebar itself, and the `SIDEBAR_WIDTH` constant
/// that named it, are long gone from the shell (RFC-071 D8a removes the
/// leftover constant); this measurement stays historical rather than
/// rewritten to describe a shell that no longer exists. RFC-071 D8 then
/// grew `ACTION_TRACK_WIDTH` from 100px to 160px (see its own doc comment
/// below) — the sum is now 760px of tracks + 16px of gaps = 776px,
/// already past the old 764px sidebar-era floor; the floor itself no
/// longer applies (there is no sidebar to leave ~764px of content), and a
/// real build confirms today's three tracks still fit cleanly in a real
/// 1000px-wide window (the screenshots behind `ACTION_TRACK_WIDTH`'s own
/// measurement), so this is not a live regression — only the historical
/// arithmetic's own margin claim, which this note corrects rather than
/// leaves silently wrong. Stage 4 centres and may revisit these; they must
/// not grow indefinitely at wide widths (the audit's explicit warning), so
/// this stage keeps them fixed rather than picking something that only
/// works at one size.
const IDENTITY_TRACK_WIDTH: f32 = 280.0;
const MIDDLE_TRACK_WIDTH: f32 = 320.0;

/// RFC-071 D8: grown from 100px to fit `row_action_button`'s label at
/// `body` (16px) — Amendment A3 D14 moved that label off `body_small`
/// (14px) without revisiting this width, so the longest pair in either
/// language, "Choose resolution" / 「解決方法を選ぶ」 (`dashboard.resolve`,
/// the longer of the two possible action labels — confirmed by reading
/// `crates/knotra-ui/src/i18n.rs`), wrapped onto two lines at the old
/// value. Measured the same way Task 098 found its own button-padding
/// defect: a real build, a real NeedsHelp/conflict row at the Standard
/// band (~1040px window), screenshotted in both languages at each
/// candidate width. 100/140/150px wrapped "Choose resolution"; 160px was
/// the smallest round value (matching this file's own `IDENTITY_`/
/// `MIDDLE_TRACK_WIDTH` convention of clean round numbers) where both
/// languages rendered on one line with visible margin from the track's own
/// edge, at 160/180/200px alike — the button is content-sized, not
/// track-stretched, so 160px is the point past which a wider track buys
/// nothing.
const ACTION_TRACK_WIDTH: f32 = 160.0;

pub(super) fn view_project_row<'a>(
    state: &'a AppState,
    entry: DashboardEntry<'a>,
    mode: WidthMode,
) -> Element<'a, Message> {
    let tokens = &state.theme.tokens;
    let project = entry.project;

    let checkbox_element = selection_checkbox(state, tokens, project);
    let name = name_button(tokens, project);
    let action = row_action(tokens, state, &entry, project);
    // RFC-073 Amendment A6 §2: an unborn HEAD's own `context.label` is just
    // the branch name — on its own indistinguishable from an ordinary
    // branch with commits — so this composes "<branch> · No commits yet"
    // here, the one place both layouts read `work_area` from.
    let work_area = entry
        .status
        .and_then(|status| status.context.as_ref())
        .map(|context| {
            if context.unborn {
                format!(
                    "{} · {}",
                    context.label,
                    state.t("dashboard.no_commits_yet")
                )
            } else {
                context.label.clone()
            }
        })
        .unwrap_or_else(|| state.t("dashboard.work_area_unknown").to_owned());

    match mode {
        WidthMode::Compact => {
            view_compact_row(state, &entry, checkbox_element, name, action, work_area)
        }
        WidthMode::Standard | WidthMode::Wide => {
            view_standard_row(state, &entry, checkbox_element, name, action, work_area)
        }
    }
}

/// The selection checkbox, when selection mode is on — shared between the
/// standard and compact layouts, which place it differently but never
/// change its behaviour or focus target.
fn selection_checkbox<'a>(
    state: &'a AppState,
    tokens: &Tokens,
    project: &'a Project,
) -> Option<Element<'a, Message>> {
    if !state.selection_mode {
        return None;
    }
    let id = project.id.clone();
    let is_checked = state.selection.contains(&project.id);
    let accessible_label = format!(
        "{} — {}",
        state.t("plain.selection.select_project"),
        project.name
    );
    let box_widget = checkbox_control_unlabeled(
        tokens,
        is_checked,
        move |_checked| Message::Selection(SelectionMessage::Toggled(id.clone())),
        ids::row::checkbox(&project.id),
    );
    Some(
        iced::widget::tooltip(
            box_widget,
            knotra_ui::widget::overlay::raised_card(
                tokens,
                // RFC-071 Amendment A3 D14: a tooltip is a transient hint,
                // not primary content read to act — `body_small`, the same
                // size the old `checkbox`'s own accessible-label tooltip
                // used (`knotra_ui::widget::checkbox`).
                text(accessible_label)
                    .size(snora::design::style::text::body_small_size(tokens))
                    .line_height(snora::design::style::text::body_small_line_height(tokens)),
            ),
            iced::widget::tooltip::Position::Bottom,
        )
        .into(),
    )
}

/// RFC-075 stage 2 §3: the project-name link, on `knotra_ui::widget::
/// name_link` — see that primitive's own doc comment for the one "same
/// look" difference this stage reports (the underline-on-focus, lost
/// along with knotra's own manually-drawn ring).
fn name_button<'a>(tokens: &Tokens, project: &'a Project) -> Element<'a, Message> {
    name_link(
        tokens,
        project.name.clone(),
        Message::DetailPanel(DetailPanelMessage::Opened(project.id.clone())),
        ids::row::name(&project.id),
    )
}

/// RFC-074 Stage 3 D3: all five of the handoff's own conditions, in one
/// place, shared with [`crate::state::sync::would_pull`] — the same
/// "would this project's plan entry resolve to Pull" fact `build_plan`
/// uses — so a row's own button and the plan it opens can never disagree
/// about which projects qualify. "Not missing" and "not in selection
/// mode" are checked directly here rather than inferred from
/// `entry.tier` (a `path_missing` project is always `NeedsHelp`, so this
/// is belt-and-suspenders, the same style `palette.rs`'s own `workspace_
/// has_fetchable_project` and `any_upstream` checks already use).
pub(super) fn would_get_latest(
    state: &AppState,
    project_id: &knotra_vcs::ProjectId,
    status: Option<&knotra_vcs::ProjectStatus>,
) -> bool {
    if state.selection_mode || state.missing_projects.contains(project_id) {
        return false;
    }
    status.is_some_and(|status| status.remote.behind > 0 && crate::state::sync::would_pull(status))
}

/// The tier-specific row action — shared between layouts. `Space::new()`
/// when nothing qualifies (per RFC-032 R10's tier density: a row carries
/// at most one action, never more).
fn row_action<'a>(
    tokens: &Tokens,
    state: &'a AppState,
    entry: &DashboardEntry<'a>,
    project: &'a Project,
) -> Element<'a, Message> {
    if entry.tier != DashboardTier::NeedsHelp {
        // RFC-074 Stage 3 D3: the one other row action, "Get latest
        // safely" — never alongside the NeedsHelp actions below (a row
        // never shows two actions), since `would_get_latest` requires no
        // conflict and a clean work area, both of which put a project in
        // `NeedsHelp`/`InProgress`'s dirty tiers instead, never here.
        return if would_get_latest(state, &project.id, entry.status) {
            row_action_control(
                tokens,
                state.t("plain.get_latest"),
                (!state.operation_interlock.is_busy()).then_some(Message::Sync(
                    crate::message::SyncMessage::RowPullRequested(project.id.clone()),
                )),
                knotra_ui::widget::style::secondary,
                ids::row::get_latest(&project.id),
            )
        } else {
            Space::new().into()
        };
    }
    let id = ids::row::action(&project.id);
    // RFC-077 D1: "Needs a choice" and "Ready to finish" both open the
    // sheet — the row's action is one, not two.
    if matches!(
        entry.cause,
        Some(DashboardCause::Conflict) | Some(DashboardCause::ReadyToFinish)
    ) {
        // The row's one mutating action (RFC-032 R10): opens the
        // conflict-resolution overlay, so it carries `secondary`'s
        // stronger weight.
        //
        // RFC-035 R13/Handoff 030 §6.2: no busy-reason text here anymore.
        // With multiple needs-help/conflict rows on screen, each printing
        // "Busy" while the interlock is held is the same duplication R13
        // targets in the selection bar, just repeated per row instead of
        // per action. The control still disables correctly (`on_press_maybe`
        // stays gated on `!is_busy()`); it just stops re-explaining why,
        // the same way row.rs's other actions never explained "busy" either.
        row_action_control(
            tokens,
            state.t("dashboard.resolve"),
            (!state.operation_interlock.is_busy()).then_some(Message::ConflictOps(
                ConflictOpsMessage::OpenRequested(Some(project.id.clone())),
            )),
            knotra_ui::widget::style::secondary,
            id,
        )
    } else {
        // Dispatches the same `DetailPanel::Opened` message the project
        // name does — a link-weight affordance to the same destination,
        // not a distinct mutating action, so `ghost` matches the name's
        // own treatment rather than `secondary`.
        row_action_control(
            tokens,
            state.t("plain.show_details"),
            Some(Message::DetailPanel(DetailPanelMessage::Opened(
                project.id.clone(),
            ))),
            knotra_ui::widget::style::ghost,
            id,
        )
    }
}

/// Amendment A1 §3 (Review 299 F3): `knotra_ui::widget::secondary_control_
/// maybe`/`ghost_control` both build on `buttons.rs`'s shared
/// `make_control`, whose `[0, 18]` padding is right for a *standalone*
/// button but is not what [`ACTION_TRACK_WIDTH`] was measured against —
/// the pre-stage-2 `row_action_button` used `[0, 12]`, and the 160px track
/// was sized around *that* box, not an 18px one. The extra 6px of padding
/// on each side was enough to visibly shift the label right and push the
/// box's own right edge onto the track's border (seen directly in C2, at
/// x 636-796 — the track's own right edge is x 796). Rebuilt here, on the
/// same `snora::design::control` the generic vocabulary itself uses, with
/// the one byte-for-byte difference that actually matters: the padding.
fn row_action_control<'a, M: Clone + 'a>(
    tokens: &Tokens,
    label: &'a str,
    on_press: Option<M>,
    style_fn: fn(&Tokens, iced::widget::button::Status) -> iced::widget::button::Style,
    id: iced::widget::Id,
) -> iced::Element<'a, M> {
    let t = tokens.clone();
    snora::design::control(
        tokens,
        centered_button_row(iced::widget::row![
            text(label)
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens))
        ]),
    )
    .height(Length::Fixed(knotra_ui::widget::BUTTON_HEIGHT))
    .id(id)
    .padding([0.0, 12.0])
    .on_press_maybe(on_press)
    .style(move |_theme, status| style_fn(&t, status))
    .into()
}

/// RFC-071 D3: the badge for a row's own status line — picks the one
/// `badge_for_*` function that matches what the row's status text already
/// shows (`cause_label` for `NeedsHelp`, the count line for `InProgress`,
/// `work_area` for `AllSet`), so the badge is never out of step with the
/// words beside it. The count line's own fallback to
/// `plain.status.uncommitted_changes` when `relevant_count` is `None` is
/// the one remaining fallback case — `NeedsHelp`'s `cause` never is
/// (see `cause_label`'s own doc comment).
fn entry_badge(entry: &DashboardEntry<'_>) -> (knotra_ui::widget::Tone, snora::Icon) {
    match entry.tier {
        DashboardTier::Loading => badge_for_loading(),
        DashboardTier::NeedsHelp => badge_for_cause(
            entry
                .cause
                .expect("a NeedsHelp entry always carries a cause"),
        ),
        DashboardTier::InProgress => badge_for_progress(
            entry
                .relevant_count
                .map(|c| c.kind)
                .unwrap_or(ProgressKind::Uncommitted),
        ),
        DashboardTier::AllSet => badge_for_all_set(),
    }
}

/// Standard/wide layout (R9): bounded three-track row, unchanged from Stage 3.
fn view_standard_row<'a>(
    state: &'a AppState,
    entry: &DashboardEntry<'a>,
    checkbox_element: Option<Element<'a, Message>>,
    name: Element<'a, Message>,
    action: Element<'a, Message>,
    work_area: String,
) -> Element<'a, Message> {
    let tokens = &state.theme.tokens;
    let mut identity = row![].spacing(4).align_y(Alignment::Center);
    if let Some(checkbox_element) = checkbox_element {
        identity = identity.push(checkbox_element);
    }
    let mut identity_details = column![name].spacing(2);
    // RFC-073 D3: the kind label tells something only when the workspace
    // holds both Git and Jujutsu projects.
    if entry.tier == DashboardTier::NeedsHelp
        && workspace_has_mixed_vcs_kinds(state.workspace_status.as_ref())
    {
        let vcs = entry
            .status
            .map(|status| status.identity.vcs_kind.to_string())
            .unwrap_or_else(|| state.t("status.unknown").to_owned());
        identity_details = identity_details.push(
            text(vcs)
                .size(snora::design::style::text::body_small_size(tokens))
                .line_height(snora::design::style::text::body_small_line_height(tokens)),
        );
    }
    identity = identity.push(identity_details);

    // RFC-071 D1: a project's status line is `body`, same as D9's density
    // adjustments expect — the VCS sub-line above it (metadata) keeps
    // `body_small`. RFC-071 D3: the status line carries a tone badge before
    // its words — never colour alone, the badge's symbol and the words both
    // carry the meaning.
    let (tone, glyph) = entry_badge(entry);
    let diameter = body_badge_diameter(tokens);
    let middle: Element<'_, Message> = match entry.tier {
        DashboardTier::Loading => row![
            status_badge(tokens, tone, &glyph, diameter),
            text(state.t("dashboard.loading_row"))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into(),
        DashboardTier::NeedsHelp => row![
            status_badge(tokens, tone, &glyph, diameter),
            text(cause_label(
                state,
                entry
                    .cause
                    .expect("a NeedsHelp entry always carries a cause")
            ))
            .size(snora::design::style::text::body_size(tokens))
            .line_height(snora::design::style::text::body_line_height(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into(),
        DashboardTier::InProgress => {
            let count = entry
                .relevant_count
                .map(|count| format!("{}: {}", progress_label(state, count.kind), count.value))
                .unwrap_or_else(|| state.t("plain.status.uncommitted_changes").to_owned());
            // RFC-071 Amendment A3 D9: one status line, joining the two
            // existing catalog texts with " · " — no new wording — the
            // same one-line shape NeedsHelp and AllSet already use below,
            // instead of `work_area` and `count` on two separate lines.
            row![
                status_badge(tokens, tone, &glyph, diameter),
                text(format!("{work_area} · {count}"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
        }
        DashboardTier::AllSet => row![
            status_badge(tokens, tone, &glyph, diameter),
            text(work_area)
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into(),
    };

    container(
        row![
            container(identity).width(Length::Fixed(IDENTITY_TRACK_WIDTH)),
            container(middle).width(Length::Fixed(MIDDLE_TRACK_WIDTH)),
            container(action).width(Length::Fixed(ACTION_TRACK_WIDTH)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([7, 8])
    .into()
}

/// Compact layout (R8, 800-999px): two lines. Line one is identity and the
/// row action (pushed to the far edge by a `Fill` spacer, same idiom the
/// toolbar/shell use for pinning a control to the opposite end of a row);
/// line two is a single combined status/reason line. Tier density is
/// unchanged from the standard layout (RFC-032 R10) — this only rearranges
/// the same content onto two lines instead of three tracks.
fn view_compact_row<'a>(
    state: &'a AppState,
    entry: &DashboardEntry<'a>,
    checkbox_element: Option<Element<'a, Message>>,
    name: Element<'a, Message>,
    action: Element<'a, Message>,
    work_area: String,
) -> Element<'a, Message> {
    let mut line_one = row![].spacing(4).align_y(Alignment::Center);
    if let Some(checkbox_element) = checkbox_element {
        line_one = line_one.push(checkbox_element);
    }
    line_one = line_one.push(name);
    line_one = line_one.push(Space::new().width(Length::Fill));
    line_one = line_one.push(action);

    let tokens = &state.theme.tokens;
    let line_two = compact_status_line(state, entry, &work_area);
    let (tone, glyph) = entry_badge(entry);

    container(
        column![
            line_one,
            row![
                status_badge(tokens, tone, &glyph, body_badge_diameter(tokens)),
                // RFC-071 Amendment A3 D9: `Length::Fill` so this line
                // wraps instead of rendering unbounded past the window's
                // edge — a `Row` with no `Fill` child sizes itself to its
                // children's natural width, and `text` only wraps when its
                // own layout width is bounded.
                text(line_two)
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens))
                    .width(Length::Fill),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(2),
    )
    .width(Length::Fill)
    .padding([7, 8])
    .into()
}

/// The compact layout's single status/reason line, folding what the
/// standard layout spreads across the identity column's VCS sub-line and
/// the middle track into one line per tier — same content, not more or
/// less (RFC-032 R10).
fn compact_status_line(state: &AppState, entry: &DashboardEntry<'_>, work_area: &str) -> String {
    match entry.tier {
        DashboardTier::Loading => state.t("dashboard.loading_row").to_owned(),
        // RFC-073 D3: the kind label tells something only when the
        // workspace holds both Git and Jujutsu projects.
        DashboardTier::NeedsHelp
            if workspace_has_mixed_vcs_kinds(state.workspace_status.as_ref()) =>
        {
            let vcs = entry
                .status
                .map(|status| status.identity.vcs_kind.to_string())
                .unwrap_or_else(|| state.t("status.unknown").to_owned());
            let cause = entry
                .cause
                .expect("a NeedsHelp entry always carries a cause");
            format!("{vcs} · {}", cause_label(state, cause))
        }
        DashboardTier::NeedsHelp => cause_label(
            state,
            entry
                .cause
                .expect("a NeedsHelp entry always carries a cause"),
        )
        .to_owned(),
        DashboardTier::InProgress => {
            let count = entry
                .relevant_count
                .map(|count| format!("{}: {}", progress_label(state, count.kind), count.value))
                .unwrap_or_else(|| state.t("plain.status.uncommitted_changes").to_owned());
            format!("{work_area} · {count}")
        }
        DashboardTier::AllSet => work_area.to_owned(),
    }
}

/// A `NeedsHelp` row always carries a real cause — `classify` never sets
/// `tier: NeedsHelp` with `cause: None` (RFC-073 A8 handoff D21 moved the
/// one case that used to, "not yet read", to its own `Loading` tier) — so
/// this takes `DashboardCause` directly, not `Option`, with no fallback
/// arm for a case that cannot happen.
fn cause_label(state: &AppState, cause: DashboardCause) -> &'static str {
    match cause {
        DashboardCause::MissingPath => state.t("dashboard.cause.missing_path"),
        DashboardCause::Conflict => state.t("dashboard.cause.conflict"),
        DashboardCause::ReadyToFinish => state.t("dashboard.cause.ready_to_finish"),
        DashboardCause::ConflictDetectionUnavailable => {
            state.t("dashboard.cause.conflict_detection_unavailable")
        }
        DashboardCause::ReadUnavailable => state.t("dashboard.cause.read_unavailable"),
        DashboardCause::DetachedContext => state.t("dashboard.cause.detached_context"),
    }
}

fn progress_label(state: &AppState, kind: ProgressKind) -> &'static str {
    match kind {
        ProgressKind::Uncommitted => state.t("dashboard.progress.uncommitted"),
        ProgressKind::Untracked => state.t("dashboard.progress.untracked"),
        ProgressKind::Ahead => state.t("dashboard.progress.ahead"),
        ProgressKind::Behind => state.t("dashboard.progress.behind"),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod row_get_latest_tests;

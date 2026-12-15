// RFC-052 A1: `unused_imports`/`unused_variables` masked nothing in any
// target and are gone. `dead_code` is narrowed to the test build only —
// `view()` and `field_row` (only reachable from inside it) are called from
// `view.rs` in the real binary, but no `#[test]` in this crate calls into
// the render tree, so the test compilation's call graph never reaches them
// and flags both as dead. The binary build carries no suppression at all.
#![cfg_attr(test, allow(dead_code))]
//! RFC-0014 — Project detail side panel.
//!
//! Opens as a right-docked panel when the user clicks a project name.
//! Showing all status fields, recent operations, and available actions.
//!
//! RFC-048: every user-facing string here now routes through `state.t()`
//! under the `detail.*` prefix — the panel made zero `t()` calls before
//! this and was entirely English for every Japanese user. `detail.*` is
//! deliberately not a first-level prefix (RFC-048 D1): this is the expert
//! surface RFC-021's plain-language layer defers *to*, so `Branch`,
//! `Fetch`, `Conflict` etc. are translated, not re-worded.

use iced::{
    Alignment, Element, Length,
    widget::{Space, column, container, row, scrollable, text},
};

use knotra_ui::widget::{
    BUTTON_HEIGHT, Tokens, Tone, body_badge_diameter, centered_button_row, danger_control, icon,
    list, reasoned_control_maybe, record_row, secondary_control, status_badge, strong, style,
};
use knotra_vcs::{ProjectId, model::operation::OperationLog};

use crate::{
    message::{DetailPanelMessage, Message, ProjectMessage, WorkspaceMessage},
    state::{AppState, detail_panel::RecentCommitsPhase},
    view::time,
};

/// RFC-073 A8 handoff Amendment A4 §2 (Review 373 S2): `project_run_outcome`,
/// the same rollback-aware mapping History's own per-project rows use — a
/// project a later failure undid is never drawn "Done"'s badge here
/// either. Split out from `view`'s own `recent_ops` closure so this
/// mapping is directly testable.
fn recent_operation_badge(log: &OperationLog, id: &ProjectId) -> (Tone, snora::Icon) {
    let run_outcome = log
        .result
        .per_project
        .iter()
        .find(|pp| &pp.project_id == id)
        .map(|pp| super::history::project_run_outcome(&log.result, &log.recovery_hints, pp))
        .unwrap_or(super::history::ProjectRunOutcome::Failed);
    super::history::badge_for_project_run_outcome(run_outcome)
}

/// RFC-071 Amendment A2 commit 2: the label sits on its own line, the value
/// directly below it — replaces RFC-048 D3's two-column layout, whose fixed
/// `label_width` was always a guessed fit for one language at one font
/// size (Review 248 §4: at 14 px, "Remote:"/"Untracked:" already exceeded
/// their own guessed widths). A stacked layout needs nothing measured: no
/// font, language or zoom level can make a label not fit its own line, and
/// a long value (a path) wraps under its label instead of colliding with
/// it. The label stays `body_small`, now in `text_secondary` so it reads as
/// a caption rather than competing with its own value; the value keeps its
/// role unchanged.
///
/// RFC-071 Amendment A6 §2, correcting Amendment A3 D14's first pass: the
/// label stays `body_small` (a caption, in `text_secondary`), but the
/// value moves to `body` — the path, the branch, the VCS kind, the
/// counts are the content this panel exists to show, not incidental
/// metadata beside something else. D14's KEEP list names "the VCS kind,
/// the branch beside a name, counts inside metadata" for a value sitting
/// *beside* a name (a dashboard row's own sub-line); here the value is
/// the panel's entire content for that field, not a qualifier next to
/// anything else.
fn field_row<'a>(
    tokens: &Tokens,
    label: &'a str,
    value: impl std::fmt::Display,
) -> Element<'a, Message> {
    column![
        text(label)
            .size(snora::design::style::text::body_small_size(tokens))
            .line_height(snora::design::style::text::body_small_line_height(tokens))
            .color(snora::design::style::color::to_iced_color(
                tokens.palette.text_secondary
            )),
        text(value.to_string())
            .size(snora::design::style::text::body_size(tokens))
            .line_height(snora::design::style::text::body_line_height(tokens)),
    ]
    .spacing(1)
    .into()
}

pub fn view<'a>(state: &'a AppState) -> Option<Element<'a, Message>> {
    let tokens = &state.theme.tokens;
    let id = state.detail_panel.open_project_id.as_ref()?;

    let project = state
        .workspace
        .as_ref()
        .and_then(|ws| ws.projects.iter().find(|p| &p.id == id))?;

    let status = state
        .workspace_status
        .as_ref()
        .and_then(|ws| ws.projects.iter().find(|ps| &ps.project_id == id));

    // --- Header ---
    // Review 249 §2: the close control takes `overlay::surface`'s own
    // close button whole (the lucide `X` icon, `ghost` style), not only
    // its colour. RFC-075 stage 3 §1: a real snora control now, like
    // `overlay::surface`'s own.
    // RFC-073 D8: `BUTTON_HEIGHT`, matching `overlay::surface`'s own close
    // button, whose shape this takes whole.
    let t = tokens.clone();
    let close_btn = snora::design::control(
        tokens,
        centered_button_row(row![icon::icon_element(&icon::close())]),
    )
    .height(Length::Fixed(BUTTON_HEIGHT))
    .width(Length::Fixed(BUTTON_HEIGHT))
    .id(crate::view::ids::detail_panel::close())
    .on_press(Message::DetailPanel(DetailPanelMessage::Closed))
    .style(move |_theme, status| knotra_ui::widget::style::ghost(&t, status));

    let header = row![
        text(project.name.clone())
            .size(snora::design::style::text::body_size(tokens))
            .line_height(snora::design::style::text::body_line_height(tokens)),
        Space::new().width(Length::Fill),
        close_btn,
    ]
    .align_y(Alignment::Center);

    // --- Identity section ---
    let vcs = status
        .map(|s| s.identity.vcs_kind.to_string())
        .unwrap_or_else(|| "—".into());
    let path = project.path.clone();
    let remote = status
        .and_then(|s| s.remote.upstream.clone())
        .unwrap_or_else(|| "—".into());

    let identity = column![
        // RFC-071 Amendment A3 D14: a section header is dialog-body
        // structure the user reads to orient themselves — `body`.
        // Amendment A5 §4: `strong` (Bold), the same weight every other
        // section heading in this app already uses.
        strong(
            text(state.t("detail.section_identity"))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens)),
        ),
        field_row(tokens, state.t("detail.label_vcs"), vcs),
        field_row(tokens, state.t("detail.label_path"), path),
        field_row(tokens, state.t("detail.label_remote"), remote),
    ]
    .spacing(3);

    // --- Status section ---
    let status_col = if let Some(s) = status {
        let branch = s.context.as_ref().map(|c| c.label.as_str()).unwrap_or("—");
        let ahead = s.remote.ahead;
        let behind = s.remote.behind;
        let dirty = s.working_tree.uncommitted_count;
        let untracked = s.working_tree.untracked_count;
        let conflict = if s.conflict.has_conflict {
            state.t("detail.conflict_yes")
        } else if s.conflict.detection_unavailable {
            state.t("detail.conflict_unknown")
        } else {
            state.t("detail.conflict_no")
        };
        // RFC-073 A8 handoff §1: the row's label is the state's name, the
        // same condition the dashboard uses for its `ready_to_finish`
        // cause (`crate::state::dashboard::conflict_is_ready_to_finish`) —
        // not a second copy of it.
        let conflict_label = if crate::state::dashboard::conflict_is_ready_to_finish(&s.conflict) {
            "detail.label_conflict_ready_to_finish"
        } else {
            "detail.label_conflict"
        };

        column![
            strong(
                text(state.t("detail.section_status"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
            ),
            field_row(tokens, state.t("detail.label_branch"), branch),
            field_row(tokens, state.t("detail.label_ahead"), ahead),
            field_row(tokens, state.t("detail.label_behind"), behind),
            field_row(tokens, state.t("detail.label_dirty"), dirty),
            field_row(tokens, state.t("detail.label_untracked"), untracked),
            field_row(tokens, state.t(conflict_label), conflict),
        ]
        .spacing(3)
    } else {
        column![
            strong(
                text(state.t("detail.section_status"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
            ),
            // RFC-071 Amendment A3 D14: a status message — `body`.
            text(state.t("detail.loading"))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens))
        ]
    };

    // --- Recent operations section (last 5 involving this project) ---
    let recent_ops: Vec<Element<'_, Message>> = state
        .operation_logs
        .iter()
        .rev()
        .filter(|log| log.result.per_project.iter().any(|pp| &pp.project_id == id))
        .take(5)
        .map(|log| {
            let (tone, glyph) = recent_operation_badge(log, id);
            // RFC-048 §2: `operation_kind_label` (`view.rs`), not
            // `log.result.kind`'s raw English `Display` — the fourth
            // consumer, after `activity_strip.rs` and `history.rs`'s two.
            // RFC-071 Amendment A3 D14: list content (a recent-operation
            // entry) — `body`, the same role History gives its own entry
            // titles.
            //
            // Amendment A5 §6: `[7, 8]`, the same vertical padding every
            // other list row in this app wraps itself in
            // (`dashboard/row.rs`'s own project row) — this row had none
            // at all, so a wrapped time ran up against the next row's own
            // rule line (`widget::list`'s own doc comment: the separator
            // sits directly between adjacent items, with no padding of
            // its own — a row's padding is its own call site's concern).
            // `align_y::Start`, not `Center`: the badge sits beside the
            // text's *first* line, not the vertical centre of however
            // many lines the kind-and-time string wraps to.
            container(
                row![
                    status_badge(tokens, tone, &glyph, body_badge_diameter(tokens)),
                    text(format!(
                        "{} — {}",
                        super::operation_kind_label(state, &log.result.kind),
                        // Task 120 §1: local, short date, no "UTC" label.
                        time::format(log.result.started_at, time::local_zone(), "%m/%d %H:%M")
                    ))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
                ]
                .spacing(6)
                .align_y(Alignment::Start),
            )
            .padding([7, 8])
            .into()
        })
        .collect();

    // RFC-071 D8a: the section header sits outside `list(...)` — the same
    // "header never gets its own separator line" rule the dashboard's
    // section header and History's entries follow.
    let recent = column![
        // RFC-071 Amendment A3 D14: section header — `body`.
        strong(
            text(state.t("detail.section_recent_operations"))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens)),
        ),
        list(
            tokens,
            if recent_ops.is_empty() {
                vec![
                    // RFC-071 Amendment A3 D14: a status message — `body`.
                    text(state.t("detail.none"))
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens))
                        .into(),
                ]
            } else {
                recent_ops
            },
        ),
    ]
    .spacing(3);

    // --- Recent commits section (RFC-039 D3/D5) ---
    // Three states, three sentences (D5/R5) — none of them an empty section
    // (RFC-044 D3). The VCS layer's `error` string is shown, not discarded
    // (§5's explicit anti-pattern: `ProjectConflictDetail.note`, deleted
    // unread by RFC-045).
    let commits_body: Vec<Element<'_, Message>> = match &state.detail_panel.commits_phase {
        RecentCommitsPhase::Loading(loading_id) if loading_id == id => {
            // RFC-071 Amendment A3 D14: a status message — `body`.
            vec![
                text(state.t("detail.commits_loading"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens))
                    .into(),
            ]
        }
        RecentCommitsPhase::Loaded {
            project_id,
            commits,
        } if project_id == id => {
            if let Some(err) = &commits.error {
                // RFC-071 Amendment A3 D14: an error message — `body`.
                vec![
                    text(format!("{} {}", state.t("detail.commits_error"), err))
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens))
                        .into(),
                ]
            } else if commits.entries.is_empty() {
                // RFC-071 Amendment A3 D14: a status message — `body`.
                vec![
                    text(state.t("detail.commits_empty"))
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens))
                        .into(),
                ]
            } else {
                commits
                    .entries
                    .iter()
                    .map(|entry| {
                        let short_hash = &entry.hash[..entry.hash.len().min(7)];
                        // RFC-071 Amendment A3 D14: list content (a commit's
                        // own subject) — `body`.
                        let summary = text(format!("{short_hash}  {}", entry.subject))
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens));
                        // RFC-071 Amendment A3 D14: kept `body_small` —
                        // author and date are metadata beside the commit,
                        // the same role as a project's VCS kind beside its
                        // name.
                        // Task 120 §1: local, no "UTC" label.
                        let detail = text(format!(
                            "{} — {}",
                            entry.author,
                            time::format(entry.date, time::local_zone(), "%Y-%m-%d %H:%M")
                        ))
                        .size(snora::design::style::text::body_small_size(tokens))
                        .line_height(snora::design::style::text::body_small_line_height(tokens));
                        record_row(summary.into(), Some(detail.into()))
                    })
                    .collect()
            }
        }
        // RFC-071 Amendment A3 D14: a status message — `body`.
        _ => vec![
            text(state.t("detail.commits_loading"))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens))
                .into(),
        ],
    };

    // RFC-071 D8a: same header-outside-the-list composition as `recent`
    // above.
    let commits = column![
        // RFC-071 Amendment A3 D14: section header — `body`.
        strong(
            text(state.t("detail.section_recent_commits"))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens)),
        ),
        list(tokens, commits_body),
    ]
    .spacing(3);

    // --- Actions ---
    // Review 249 §2: Refresh and Fetch stay `secondary` — neither is the
    // panel's one mutating action. RFC-075 stage 3 §1: real snora
    // controls now, each its own Tab stop.
    // RFC-073 D8: all three `BUTTON_HEIGHT`.
    let refresh_btn = secondary_control(
        tokens,
        state.t("detail.refresh"),
        Message::Project(ProjectMessage::StatusRefreshRequested(id.clone())),
        crate::view::ids::detail_panel::refresh(),
    );

    // R1: silently disabling with no reason while another operation holds
    // the lock would leave the busy state unexplained here — unlike
    // `row.rs`'s per-row actions (RFC-035 R13), this is the panel's one
    // Fetch, not one of many rows that would each repeat the same text.
    let fetch_busy = state.operation_interlock.is_busy();
    let fetch_btn = reasoned_control_maybe(
        tokens,
        state.t("detail.fetch"),
        (!fetch_busy).then_some(Message::Project(ProjectMessage::FetchRequested(id.clone()))),
        fetch_busy.then(|| state.t("plain.activity.busy")),
        style::secondary,
        crate::view::ids::detail_panel::fetch(),
    );

    // Review 249 §2: "Remove from workspace" stays `danger` — the one
    // mutating action in this area, styled so it looks like what it does.
    // Its confirmation window (RFC-066 D6) is unchanged.
    let remove_btn = danger_control(
        tokens,
        state.t("detail.remove_from_workspace"),
        Message::Workspace(WorkspaceMessage::RemoveProjectRequested(id.clone())),
        crate::view::ids::detail_panel::remove(),
    );

    let actions = column![
        // RFC-071 Amendment A3 D14: section header — `body`.
        strong(
            text(state.t("detail.section_actions"))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens)),
        ),
        // RFC-073 Amendment A7 §1: wraps, same as the dashboard's own chip
        // row (Task 110) — "Check for updates" (Stage 4's renaming of
        // "Fetch") no longer fits beside "Refresh" at every width/zoom
        // this panel's fixed 300px is shown at; wrapped, it moves to its
        // own line instead of clipping inside the shared row.
        row![refresh_btn, fetch_btn].spacing(6).wrap(),
        remove_btn,
    ]
    .spacing(6);

    let content = column![header, identity, status_col, recent, commits, actions,]
        .spacing(16)
        .padding(16);

    // Task 117: the panel's own surface, not the page's `background` — the
    // only thing between it and the main column used to be the main
    // column's own scrollbar, with nothing on screen saying where the page
    // ends and the panel begins. `view.rs` draws the panel's leading edge
    // (`palette.border`) as its own element; this container only needs its
    // own fill.
    let surface = snora::design::style::color::to_iced_color(tokens.palette.surface);
    Some(
        container(scrollable(content))
            .width(Length::Fixed(300.0))
            .height(Length::Fill)
            .style(move |_theme| iced::widget::container::Style {
                background: Some(surface.into()),
                ..iced::widget::container::Style::default()
            })
            .into(),
    )
}

#[cfg(test)]
mod tests {
    use crate::view::time;

    /// Task 113, re-pointed by Task 120 §1: this file's own two inline
    /// directive strings — a recent operation's `started_at` and a recent
    /// commit's `entry.date` — read here exactly as the real call sites
    /// spell them (`%m/%d %H:%M` and `%Y-%m-%d %H:%M`), now through
    /// `time::format` itself (not a bare `strftime`, which the real call
    /// sites no longer use) with a fixed zone, Asia/Tokyo, so this stays
    /// deterministic regardless of whichever zone runs the test. Fixed
    /// instant: 1_709_528_767 = 2024-03-04T05:06:07Z — 2024-03-04 14:06 in
    /// Tokyo (UTC+9, no DST), the same conversion `view/time.rs`'s own
    /// tests already prove generally; this only pins which pattern each
    /// real call site passes.
    #[test]
    fn recent_operation_timestamp_format_is_stable() {
        let ts = jiff::Timestamp::from_second(1_709_528_767).unwrap();
        let tz = jiff::tz::TimeZone::get("Asia/Tokyo").expect("Asia/Tokyo must be in the tzdb");
        assert_eq!(time::format(ts, Some(&tz), "%m/%d %H:%M"), "03/04 14:06");
    }

    #[test]
    fn recent_commit_date_format_is_stable() {
        let ts = jiff::Timestamp::from_second(1_709_528_767).unwrap();
        let tz = jiff::tz::TimeZone::get("Asia/Tokyo").expect("Asia/Tokyo must be in the tzdb");
        assert_eq!(
            time::format(ts, Some(&tz), "%Y-%m-%d %H:%M"),
            "2024-03-04 14:06"
        );
    }

    /// RFC-073 A8 handoff Amendment A4 §2 (Review 373 S2), strengthened by
    /// Amendment A5 §2 (Review 374 T2): a project whose own operation
    /// succeeded, in a run that then rolled it back, must never get this
    /// panel's success badge — its own `success: true` field is not the
    /// last word, the run's own rollback fields are. Rolled back is
    /// `Tone::Info` specifically (Amendment A5 §1, Review 374 T1: info, not
    /// danger, so a red row is always one that needs acting on); a project
    /// whose own rollback failed is `Tone::Danger`, since that one really
    /// does need acting on.
    #[test]
    fn recent_operation_badge_for_a_rolled_back_project_is_not_success() {
        use knotra_ui::widget::Tone;
        use knotra_vcs::ProjectId;
        use knotra_vcs::model::operation::{
            OperationId, OperationKind, OperationLog, OperationResult, ProjectOperationOutcome,
            ProjectOperationResult, RecoveryHint, RecoverySituation,
        };

        fn project_result(id: ProjectId) -> ProjectOperationResult {
            ProjectOperationResult {
                project_id: id,
                project_name: Some("svc".to_owned()),
                outcome: ProjectOperationOutcome::Succeeded,
                success: true,
                skip_reason: None,
                commands_executed: vec!["git tag v1.0.0".to_owned()],
                stdout: String::new(),
                stderr: String::new(),
                exit_code: Some(0),
                error_message: None,
            }
        }

        let id = ProjectId::new();
        let now = jiff::Timestamp::now();
        let log = OperationLog {
            result: OperationResult {
                operation_id: OperationId::new(),
                kind: OperationKind::Freeze,
                started_at: now,
                finished_at: now,
                per_project: vec![project_result(id.clone())],
                rollback_attempted: true,
                rollback_succeeded: Some(true),
            },
            recovery_hints: Vec::new(),
        };

        let (tone, _glyph) = super::recent_operation_badge(&log, &id);
        assert_ne!(
            tone,
            Tone::Success,
            "a rolled-back project's own operation succeeded, but the run undid it"
        );
        assert_eq!(
            tone,
            Tone::Info,
            "a rolled-back project's badge must be the info tone, not danger"
        );

        let failed_id = ProjectId::new();
        let rollback_failed_log = OperationLog {
            result: OperationResult {
                operation_id: OperationId::new(),
                kind: OperationKind::Freeze,
                started_at: now,
                finished_at: now,
                per_project: vec![project_result(failed_id.clone())],
                rollback_attempted: true,
                rollback_succeeded: Some(false),
            },
            recovery_hints: vec![RecoveryHint {
                project_id: failed_id.clone(),
                situation: "rollback failed".to_owned(),
                situation_kind: Some(RecoverySituation::ReleasePointNotRemoved),
                suggested_commands: vec!["git tag -d v1.0.0".to_owned()],
                see_also: None,
            }],
        };
        let (tone, _glyph) = super::recent_operation_badge(&rollback_failed_log, &failed_id);
        assert_eq!(
            tone,
            Tone::Danger,
            "a project whose own rollback failed must get the danger badge"
        );
    }
}

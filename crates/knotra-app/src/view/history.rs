//! History view — searchable, expandable operation log.
//!
//! RFC-038 Stage 4: operation kinds now route through
//! `super::operation_kind_label` (lifted from `activity_strip.rs` so both
//! files share one mapping, §1a) instead of `OperationKind`'s raw English
//! `Display`; the project count uses a "label: count" phrasing that needs
//! no singular/plural branching in either language (§1b); the search
//! toolbar is width-bounded, each entry's summary is a two-line hierarchy
//! (kind/status/actions, then timestamp/count) with a chevron on the
//! disclosure toggle, and both empty states sit near the content origin
//! rather than centred in a 250px dead block (H4, §2); and each entry's
//! summary/detail composition now goes through
//! `knotra_ui::widget::record_row` (D3/R6) instead of building its own
//! `column`/`container`, so RFC-039 can reuse the same collapsible-record
//! shape for per-project history rather than copying it.

use iced::{
    Alignment, Element, Length, Padding,
    widget::{Space, column, container, row, scrollable, text},
};
use knotra_ui::widget::{
    SMALL_BUTTON_HEIGHT, Tokens, Tone, WIDE_CONTENT_WIDTH, body_badge_diameter,
    centered_button_label, centered_button_row, icon, list_keyed, record_row, status_badge,
    status_symbol, strong, style, styled_text_input,
};
use knotra_vcs::model::operation::{
    OperationId, OperationLog, OperationResult, ProjectOperationOutcome, ProjectOperationResult,
    RecoveryHint,
};

use crate::{
    message::{HistoryMessage, Message},
    state::AppState,
    view::{command_copy_row::command_copy_row, dashboard::WidthMode, ids, time},
};

/// Matches `view/settings.rs`'s own bounded-form width (`FORM_MAX_WIDTH`) —
/// the same "large bounded content" convention (H4's "bounded search/filter
/// toolbar" ask), not a new number invented for this screen.
const TOOLBAR_MAX_WIDTH: f32 = 680.0;

// ---------------------------------------------------------------------------
// Top-level
// ---------------------------------------------------------------------------

pub fn view(state: &AppState) -> Element<'_, Message> {
    let header = view_header(state);
    let toolbar = view_toolbar(state);
    let body = view_body(state);

    column![header, toolbar, scrollable(body).height(Length::Fill)]
        .height(Length::Fill)
        .into()
}

// ---------------------------------------------------------------------------
// Header
// ---------------------------------------------------------------------------

fn view_header(state: &AppState) -> Element<'_, Message> {
    let tokens = &state.theme.tokens;
    // RFC-034 R13: per-screen back navigation removed — Dashboard/History are
    // reached through the persistent shell now, not a screen-owned button.
    row![strong(
        text(state.t("history.title")).size(snora::design::style::text::heading_size(tokens))
    )]
    .spacing(12)
    .align_y(Alignment::Center)
    .padding(Padding::new(12.0))
    .into()
}

// ---------------------------------------------------------------------------
// Search toolbar
// ---------------------------------------------------------------------------

fn view_toolbar(state: &AppState) -> Element<'_, Message> {
    let tokens = state.theme.tokens.clone();
    // RFC-073 handoff Amendment A3 §2: `BUTTON_HEIGHT` through the shared
    // builder.
    let input = styled_text_input(
        &tokens,
        state.t("history.search_hint"),
        &state.history_search,
    )
    .on_input(|s| Message::History(HistoryMessage::SearchChanged(s)))
    .id(ids::history::search())
    .width(Length::Fill);

    container(input)
        .width(Length::Fill)
        .max_width(TOOLBAR_MAX_WIDTH)
        .padding(Padding {
            top: 0.0,
            bottom: 8.0,
            left: 12.0,
            right: 12.0,
        })
        .into()
}

// ---------------------------------------------------------------------------
// Body: log entry list
// ---------------------------------------------------------------------------

fn view_body(state: &AppState) -> Element<'_, Message> {
    let tokens = &state.theme.tokens;
    // RFC-047 D3: a directory that could not be read is its own state, not
    // "no history yet" — checked before the empty-list branch below, since
    // an unreadable directory always yields zero logs and would otherwise
    // be indistinguishable from a genuine first run.
    if state.history_directory_unreadable {
        return empty_state(tokens, state.t("history.directory_unreadable"));
    }

    if state.operation_logs.is_empty() {
        // RFC-047 D2: "N entries could not be read" is the more important
        // message when the list is otherwise empty — it replaces
        // `history.empty` rather than sitting beside it, since there is
        // nothing else on screen for it to sit above.
        return if state.history_unreadable_count > 0 {
            empty_state(tokens, unreadable_count_message(state))
        } else {
            empty_state(tokens, state.t("history.empty"))
        };
    }

    let q = state.history_search.to_lowercase();

    let entries: Vec<(OperationId, Element<'_, Message>)> = state
        .operation_logs
        .iter()
        .filter(|log| {
            // Matches against what is now on screen (the plain-language
            // kind label, §1a) rather than `OperationKind`'s raw English
            // `Display` — a user typing part of what they see should find
            // it; matching the technical name they no longer see would not.
            q.is_empty()
                || super::operation_kind_label(state, &log.result.kind)
                    .to_lowercase()
                    .contains(&q)
                || log.result.per_project.iter().any(|p| {
                    project_name_matches_search(state, p, &q)
                        || p.stdout.to_lowercase().contains(&q)
                        || p.stderr.to_lowercase().contains(&q)
                })
        })
        .map(|log| (log.result.operation_id, view_log_entry(state, log)))
        .collect();

    if entries.is_empty() {
        return empty_state(tokens, state.t("history.no_match"));
    }

    // RFC-071 D8a: the history entries are the list; a notice above a
    // populated list (RFC-047 D2) is not one of its entries, so it sits
    // outside `list(...)` the same way the dashboard's section header
    // sits outside its own row-list, rather than picking up a separator
    // line of its own.
    let notice = (state.history_unreadable_count > 0).then(|| {
        // RFC-071 Amendment A3 D14: a status message, read to understand
        // what happened — `body`.
        Element::from(
            text(unreadable_count_message(state))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens)),
        )
    });

    let mut list_body = column![].spacing(6).padding(12);
    if let Some(notice) = notice {
        list_body = list_body.push(notice);
    }
    let list_column = list_body.push(list_keyed(tokens, entries));

    // RFC-071 D7: the same wide-band ceiling Dashboard and Settings use —
    // an entry's result and actions then sit within `WIDE_CONTENT_WIDTH` of
    // its title, left-aligned at the toolbar's own edge rather than
    // centred. Standard/Compact are already narrower than the ceiling, so
    // they are left as plain fill, same as Dashboard's own match.
    match state.width_mode {
        WidthMode::Wide => container(list_column.width(Length::Fixed(WIDE_CONTENT_WIDTH)))
            .align_left(Length::Fill)
            .into(),
        WidthMode::Compact | WidthMode::Standard => list_column.into(),
    }
}

pub(crate) fn unreadable_count_message(state: &AppState) -> String {
    let n = crate::placeholders::group_thousands(state.history_unreadable_count as u64);
    crate::placeholders::fill(state.t("history.unreadable_count"), &[("n", n.as_str())])
}

/// H4: near the content origin, not vertically centred in a large reserved
/// block. Was `container(...).height(250).center_y(250)` — the message sat
/// 125px down inside a fixed dead area regardless of how little content
/// surrounded it. Now top-of-content, ordinary padding, no reserved height.
///
/// RFC-047: takes `impl Into<String>` rather than `&str` so the two states
/// that carry a count (`unreadable_count_message`) can build an owned
/// message alongside the two that don't (`state.t(...)`), through the same
/// helper rather than a parallel one.
fn empty_state(tokens: &Tokens, message: impl Into<String>) -> Element<'static, Message> {
    container(
        text(message.into())
            .size(snora::design::style::text::body_size(tokens))
            .line_height(snora::design::style::text::body_line_height(tokens)),
    )
    .width(Length::Fill)
    .padding(24)
    .into()
}

// ---------------------------------------------------------------------------
// Single log entry
// ---------------------------------------------------------------------------

fn view_log_entry<'a>(state: &'a AppState, log: &'a OperationLog) -> Element<'a, Message> {
    let tokens = &state.theme.tokens;
    let result = &log.result;
    let expanded = state.history_expanded.contains(&result.operation_id);

    let status = summarise_status(result);
    // Local, no seconds, no "UTC" label — unlike `export_text`'s
    // own copied-log timestamp below, which stays UTC and labelled on
    // purpose (it is meant to leave the application).
    let timestamp = time::format(result.started_at, time::local_zone(), "%Y-%m-%d %H:%M");
    let project_count = result.per_project.len();

    // RFC-050 D3: the shared disclosure vocabulary (`plain.show_details`/
    // `plain.hide_details`, already used by five other call sites) rather
    // than this file's own `history.expand`/`history.collapse` — whose
    // Japanese used 閉じる ("close") for a control that closes nothing;
    // `action.close` already owns that word for actual closing.
    let toggle_label = if expanded {
        state.t("plain.hide_details")
    } else {
        state.t("plain.show_details")
    };
    // H4: a text-only toggle read as a generic button, not a disclosure
    // control. `chevron_right`/`chevron_down` are the same idiom already
    // used for the dashboard's section headers and the workspace switcher
    // (`view/dashboard/section.rs`) — right reads as "click to open", down
    // as "already open, contents below".
    let chevron = if expanded {
        icon::chevron_down()
    } else {
        icon::chevron_right()
    };

    let op_id_toggle = result.operation_id;

    // H4: a fixed metadata hierarchy — kind, status, and the two actions on
    // one primary line; timestamp and project count, both secondary, on a
    // smaller line beneath. Was one row interleaving all five with `"  "`
    // string-padding standing in for real spacing.
    //
    // RFC-071 Amendment A3 D14: `status_label`/`toggle_label`/`copy_log`
    // move to `body` here too — a status and a button's own label are both
    // explicitly in D14's "read to act or understand" category, not the
    // incidental metadata the secondary row below still is.
    let primary_row = row![
        // RFC-071 D1: the entry's title — body, strong, same as a dashboard
        // project name.
        strong(
            text(super::operation_kind_label(state, &result.kind))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens))
        ),
        Space::new().width(Length::Fill),
        // RFC-073 D9: `status_badge`, not a plain-text glyph.
        row![
            status_badge(
                tokens,
                status.badge.0,
                &status.badge.1,
                body_badge_diameter(tokens)
            ),
            text(state.t(status.label_key))
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        // RFC-071 D5: an entry's own actions are not the page's main act —
        // both `secondary`, not the bare-default (effectively filled) look
        // they had before.
        // RFC-073 D8: `SMALL_BUTTON_HEIGHT` — a per-entry control in a
        // potentially long list, the floor rather than `BUTTON_HEIGHT`.
        // RFC-075 stage 4 §2: real snora controls now, each with its own
        // id built from the entry's stable key (its `OperationId`) — Copy
        // log never disables itself (its own `on_press` is unconditional,
        // checked directly), so neither joins `reserved`.
        {
            let t = tokens.clone();
            snora::design::control(
                tokens,
                centered_button_row(
                    row![
                        text(toggle_label)
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens)),
                        icon::icon_element(&chevron)
                    ]
                    .spacing(4),
                ),
            )
            .height(SMALL_BUTTON_HEIGHT)
            .padding([0.0, 10.0])
            .id(ids::history::toggle(&op_id_toggle))
            .on_press(Message::History(HistoryMessage::EntryToggled(op_id_toggle)))
            .style(move |_theme, status| style::secondary(&t, status))
        },
        {
            // `secondary_control` itself is `BUTTON_HEIGHT` (44px), not
            // this row's own `SMALL_BUTTON_HEIGHT` (36px) — built directly
            // on `snora::design::control` instead, to keep "the same look
            // at rest" the handoff asks for (no height exception named for
            // Copy log, unlike the selects/checkbox).
            let t = tokens.clone();
            snora::design::control(
                tokens,
                centered_button_label(
                    text(state.t("history.copy_log"))
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                ),
            )
            .height(SMALL_BUTTON_HEIGHT)
            .padding([0.0, 10.0])
            .id(ids::history::copy(&result.operation_id))
            .on_press(Message::CopyToClipboard(export_text(
                result,
                &log.recovery_hints,
                &copied_log_names(state, result),
            )))
            .style(move |_theme, status| style::secondary(&t, status))
        },
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    // RFC-071 Amendment A3 D14: kept `body_small` — a timestamp and a count
    // inside metadata are D14's own named examples of incidental metadata.
    let secondary_row = row![
        text(timestamp)
            .size(snora::design::style::text::body_small_size(tokens))
            .line_height(snora::design::style::text::body_small_line_height(tokens)),
        text(format!(
            "{} {}",
            state.t("history.project_count_label"),
            project_count
        ))
        .size(snora::design::style::text::body_small_size(tokens))
        .line_height(snora::design::style::text::body_small_line_height(tokens)),
    ]
    .spacing(12);

    let summary = column![primary_row, secondary_row].spacing(2);
    let detail = expanded.then(|| view_log_detail(state, log));

    // D3/R6: the summary-always/detail-when-expanded composition this file
    // and RFC-039's per-project rows both need — `_op_id_copy` (a second,
    // unused clone of `operation_id`) is gone here as a natural consequence
    // of this rewrite, not a separate cleanup.
    record_row(summary.into(), detail)
}

// ---------------------------------------------------------------------------
// Project name resolution
// ---------------------------------------------------------------------------

/// What History calls a project named in a logged
/// `ProjectOperationResult` — one resolver, used by all three display sites
/// (details, the copied log, search) and by nothing else. Each caller
/// decides how to draw its own case; this only decides *which* case.
enum ProjectNameResolution {
    /// The log's own stored name — the common case for any entry logged by
    /// this version of knotra or later.
    Stored(String),
    /// No stored name (an entry logged before this field existed), but a
    /// project with this id is still registered in some workspace — its
    /// name as of right now, which may differ from what it was called when
    /// the operation ran.
    Current(String),
    /// No stored name, and no project with this id in any workspace today.
    Removed,
}

fn resolve_project_name(
    state: &AppState,
    pr: &knotra_vcs::model::operation::ProjectOperationResult,
) -> ProjectNameResolution {
    if let Some(name) = &pr.project_name {
        ProjectNameResolution::Stored(name.clone())
    } else if let Some(name) = state.find_project_name(&pr.project_id) {
        ProjectNameResolution::Current(name)
    } else {
        ProjectNameResolution::Removed
    }
}

/// History search matches **both** the stored name
/// and the project's current name, independently — not
/// [`resolve_project_name`]'s single answer, which picks the stored name
/// over the current one whenever a stored name exists (so that a later
/// rename never rewrites what an entry's own *details* say happened). A
/// search box has no such reason to prefer one: a project renamed after an
/// operation must still be found by the name the dashboard shows today, as
/// well as by the name it had when the operation ran. Both are
/// case-insensitive; the id is never matched (no screen shows it any
/// more). A project with neither a stored name nor a current registration
/// (removed, from an old log) never matches — there is no name text to
/// search by. `q` is already lower-cased by the caller.
fn project_name_matches_search(
    state: &AppState,
    pr: &knotra_vcs::model::operation::ProjectOperationResult,
    q: &str,
) -> bool {
    let stored_matches = pr
        .project_name
        .as_deref()
        .is_some_and(|name| name.to_lowercase().contains(q));
    let current_matches = state
        .find_project_name(&pr.project_id)
        .is_some_and(|name| name.to_lowercase().contains(q));
    stored_matches || current_matches
}

/// The details view's own use of [`resolve_project_name`] — a
/// name when there is one, `history.removed_project` (translated) when
/// there is not. Pulled out as its own pure function so this one line of
/// policy (which text each case shows) is directly testable, the same
/// reason `shows_error` (`knotra-ui`'s own field module) exists.
fn detail_project_name(
    state: &AppState,
    pr: &knotra_vcs::model::operation::ProjectOperationResult,
) -> String {
    match resolve_project_name(state, pr) {
        ProjectNameResolution::Stored(name) | ProjectNameResolution::Current(name) => name,
        ProjectNameResolution::Removed => state.t("history.removed_project").to_owned(),
    }
}

// ---------------------------------------------------------------------------
// Expanded detail
// ---------------------------------------------------------------------------

/// RFC-073 handoff Amendment A3 §3: `stderr`'s first `take` lines, each
/// drawn in its own container with the same indent (RFC-089 D7: layout, not
/// characters prepended to the string) — not one joined string, which left
/// every line after the first at the panel's bare left edge (Git's
/// "hint: " continuation lines, for one), and not one `Padding` around the
/// whole block either, which would only reach the first wrapped line of a
/// long one.
fn indented_stderr_preview_lines(stderr: &str, take: usize) -> Vec<&str> {
    stderr.lines().take(take).collect()
}

/// `view_log_detail`'s own rollback body line, split out as
/// a plain-string function so a test can assert the whole sentence
/// directly for both outcomes.
fn rollback_body_text(state: &AppState, rollback_succeeded: Option<bool>) -> &'static str {
    state.t(if rollback_succeeded == Some(true) {
        "history.rollback_succeeded"
    } else {
        "history.rollback_failed"
    })
}

fn view_log_detail<'a>(state: &'a AppState, log: &'a OperationLog) -> Element<'a, Message> {
    let tokens = &state.theme.tokens;
    let result = &log.result;
    let mut rows: Vec<Element<'a, Message>> = Vec::new();

    // Rollback status.
    //
    // `history.rollback_succeeded`/`history.rollback_failed`,
    // one whole sentence per outcome, replace the old
    // `rollback_note`/`plain.activity.succeeded`/`plain.activity.failed`
    // join (`"{}  {}"`, a double space and no verb linking the two —
    // "Rolled back  succeeded" is not a sentence). `summarise_status`'s
    // own short "Rolled back" status-chip label keeps reusing
    // `rollback_note` unchanged; this body line no longer does.
    if result.rollback_attempted {
        let rb_text = rollback_body_text(state, result.rollback_succeeded);
        // RFC-071 Amendment A3 D14: a status message — `body`.
        rows.push(
            text(rb_text)
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens))
                .into(),
        );
    }

    // Per-project results. RFC-071 Amendment A3 D14: this whole expanded
    // block is list content/reasons, read to understand and act on a
    // result — `body`, including the raw command lines (they are the
    // list's own content, not incidental metadata beside something else).
    //
    // RFC-081 D3: `command_index` counts every recovery command across
    // every project's own hint in this one entry (not reset per
    // project) — `ids::history::copy_command` is keyed by this entry's
    // own `OperationId`, since the same project can appear, with its
    // own hint, in more than one entry open at once, and a project-id-
    // keyed id would collide between them.
    let mut command_index = 0usize;
    for pr in &result.per_project {
        // RFC-073 A8 handoff Amendment A4 §2: rollback-aware, not just the
        // three-way success/failed/skipped badge — a project a later
        // failure undid is never drawn with `Done`'s badge.
        let run_outcome = project_run_outcome(result, &log.recovery_hints, pr);
        let (tone, glyph) = badge_for_project_run_outcome(run_outcome);
        let name = detail_project_name(state, pr);
        rows.push(
            row![
                status_badge(tokens, tone, &glyph, body_badge_diameter(tokens)),
                text(name)
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens)),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .padding(Padding {
                left: 14.0,
                ..Padding::ZERO
            })
            .into(),
        );
        if let Some(reason) = &pr.skip_reason {
            rows.push(
                container(
                    text(super::skip_reason_display(state, reason))
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                )
                .padding(Padding {
                    left: 14.0,
                    ..Padding::ZERO
                })
                .into(),
            );
        }
        // RFC-073 A8 handoff Amendment A4 §2: on its own
        // line below the name, same position a skip reason uses — a
        // project's own rollback state is exactly that kind of "why this
        // badge" context, for a project this run's badge above no longer
        // calls "Done".
        match run_outcome {
            ProjectRunOutcome::RolledBack => rows.push(
                container(
                    text(state.t("history.rollback_note"))
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                )
                .padding(Padding {
                    left: 28.0,
                    ..Padding::ZERO
                })
                .into(),
            ),
            ProjectRunOutcome::RollbackFailed => rows.push(
                container(
                    text(state.t("history.status_rollback_failed"))
                        .size(snora::design::style::text::body_size(tokens))
                        .line_height(snora::design::style::text::body_line_height(tokens)),
                )
                .padding(Padding {
                    left: 28.0,
                    ..Padding::ZERO
                })
                .into(),
            ),
            ProjectRunOutcome::Done | ProjectRunOutcome::Failed | ProjectRunOutcome::Skipped => {}
        }

        // RFC-081 Amendment A3 §1: the step sits right
        // under the project, before the commands run and the tool's own
        // message — the order a reader needs (what happened and what to
        // do, first; the transparency detail after). Looked up by
        // `project_id` since `log.recovery_hints` is keyed that way, not
        // carried on `pr` itself (RFC-073 D9's own doc comment on this
        // function's `recovery_hints` parameter).
        if let Some(hint) = log
            .recovery_hints
            .iter()
            .find(|hint| hint.project_id == pr.project_id)
        {
            // RFC-081 D5/S6: the sentence, through the catalog — never
            // `hint.situation` itself (Copy log only). `situation_kind`
            // is `None` only for a History file saved before this field
            // existed; such an old entry draws no sentence at all, only
            // its commands (if it has any).
            if let Some(kind) = hint.situation_kind {
                rows.push(
                    container(
                        text(super::situation_sentence(state, kind, None))
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens)),
                    )
                    .padding(Padding {
                        left: 16.0,
                        ..Padding::ZERO
                    })
                    .into(),
                );
            }
            for cmd in &hint.suggested_commands {
                // RFC-080 D3: `cmd` is rendered and copied as exactly the
                // same text — no `    $ ` prefix baked into the string
                // itself, as it was before. The indent is layout
                // (`Space`), not characters inside `cmd`.
                rows.push(
                    row![
                        Space::new().width(Length::Fixed(16.0)),
                        command_copy_row(
                            state,
                            tokens,
                            cmd.clone(),
                            ids::history::copy_command(&result.operation_id, command_index),
                        ),
                    ]
                    .into(),
                );
                command_index += 1;
            }
        }

        // Commands (transparency).
        if !pr.commands_executed.is_empty() {
            rows.push(
                text(state.t("history.commands_header"))
                    .size(snora::design::style::text::body_size(tokens))
                    .line_height(snora::design::style::text::body_line_height(tokens))
                    .into(),
            );
            for cmd in &pr.commands_executed {
                rows.push(
                    container(
                        text(cmd.clone())
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens)),
                    )
                    .padding(Padding {
                        left: 14.0,
                        ..Padding::ZERO
                    })
                    .into(),
                );
            }
        }

        // Stderr excerpt on failure.
        if pr.is_failed() && !pr.stderr.is_empty() {
            for line in indented_stderr_preview_lines(&pr.stderr, 3) {
                rows.push(
                    container(
                        text(line.to_owned())
                            .size(snora::design::style::text::body_size(tokens))
                            .line_height(snora::design::style::text::body_line_height(tokens)),
                    )
                    .padding(Padding {
                        left: 14.0,
                        ..Padding::ZERO
                    })
                    .into(),
                );
            }
        }
    }

    column(rows).spacing(2).padding([4, 12]).into()
}

// ---------------------------------------------------------------------------
// Clipboard/export text — RFC-038 A1
// ---------------------------------------------------------------------------

/// Builds this operation's clipboard/export text. RFC-038 A1: the export is
/// English by design — it leaves the app and lands in issue trackers and
/// search boxes where the reader is frequently not the localised user, and
/// each catalog lookup here would be a *variable*-keyed one, the one shape
/// `every_literal_t_call_names_an_existing_key` cannot check; a missing key
/// in a release build would paste the raw catalog key straight into the
/// user's pasted report (`Catalog::t()` is `debug_assert!` then
/// `unwrap_or(key)`). Taking `&OperationResult` rather than `&AppState`
/// makes that guarantee structural: `t()` is a method on `AppState`, so this
/// function cannot regain a catalog lookup without the parameter coming
/// back — R7a is enforced by the signature, not merely followed by the
/// body.
///
/// `skip_reason` is emitted verbatim, not translated: for the stable
/// `RetryExclusionReason` codes (`retry:not_in_active_workspace` and
/// friends, `knotra-vcs/src/model/operation.rs:93`) this is the canonical,
/// greppable identifier — stable across users and locales, needing no
/// second English mapping that could drift from the code. RFC-046 D1 made
/// this the only shape `skip_reason` is ever written in going forward
/// (`app/sync.rs`'s prior locale-baked-text writer was fixed at the source,
/// not papered over here); a log entry written before that fix still holds
/// rendered prose, and this export inherits whatever locale was active when
/// such an entry was logged, same as the on-screen path's
/// `skip_reason_display` fallback (`view.rs`) — RFC-046 D4's deliberate
/// compatibility with pre-fix records, not a live defect.
/// Resolves each `result.per_project` entry's display name for
/// [`export_text`] — computed here, where `state` is available, rather
/// than inside `export_text` itself, which must not gain an `&AppState`
/// parameter (see its own doc comment, R7a). "Removed project" is a literal
/// English string by the same existing exemption the rest of the copied
/// log already relies on — the export is English by design, so this is not
/// routed through `state.t()`. One name per `result.per_project`, same
/// order, same length.
fn copied_log_names(state: &AppState, result: &OperationResult) -> Vec<String> {
    result
        .per_project
        .iter()
        .map(|pr| match resolve_project_name(state, pr) {
            ProjectNameResolution::Stored(name) | ProjectNameResolution::Current(name) => name,
            ProjectNameResolution::Removed => "Removed project".to_owned(),
        })
        .collect()
}

/// `names` is [`copied_log_names`]'s output — one entry per
/// `result.per_project`, same order — kept as a parameter rather than
/// resolved inside this function because `export_text` itself must not
/// gain an `&AppState` parameter (see this function's own doc comment
/// above, R7a); the caller resolves names where `state` is available and
/// hands the plain strings in.
///
/// `recovery_hints` is the owning [`OperationLog`]'s own field — RFC-073
/// A8 handoff Amendment A4 §2: without it this export could not tell a
/// rolled-back project (still `success: true`) from one that genuinely
/// succeeded.
fn export_text(
    result: &OperationResult,
    recovery_hints: &[RecoveryHint],
    names: &[String],
) -> String {
    let kind = result.kind.to_string();
    // Still UTC, still labelled, on purpose (the copied log
    // leaves the application) — routed through the one shared helper
    // anyway (`None` zone), rather than calling `.strftime` directly, so
    // `time_format_guard.rs`'s own scan needs no exception for this site.
    let ts = time::format(result.started_at, None, "%Y-%m-%d %H:%M:%S");
    let status = summarise_status(result);
    let status_text = format!("{} {}", status.glyph, status.label_en);
    let mut text_parts = vec![format!("# {} — {} — {}", kind, ts, status_text)];
    for (pr, name) in result.per_project.iter().zip(names) {
        let ok = match project_run_outcome(result, recovery_hints, pr) {
            ProjectRunOutcome::Done => "ok",
            ProjectRunOutcome::Failed => "FAILED",
            ProjectRunOutcome::Skipped => "SKIPPED",
            ProjectRunOutcome::RolledBack => "ROLLED BACK",
            ProjectRunOutcome::RollbackFailed => "ROLLBACK FAILED",
        };
        text_parts.push(format!("  {name} ({}) [{}]", pr.project_id, ok));
        if let Some(reason) = &pr.skip_reason {
            text_parts.push(format!("    {}", reason));
        }
        for cmd in &pr.commands_executed {
            text_parts.push(format!("    $ {}", cmd));
        }
        if !pr.stderr.is_empty() {
            for line in pr.stderr.lines().take(5) {
                text_parts.push(format!("    {}", line));
            }
        }
    }
    text_parts.join("\n")
}

// ---------------------------------------------------------------------------
// Status label helper
// ---------------------------------------------------------------------------

/// A history entry's overall status: a stable glyph, the i18n key for its
/// translated on-screen label, and the fixed English label the export uses
/// (RFC-038 A1) — all three set in the same match arm so they cannot drift
/// apart. The glyph is a status signal, not language — composing it in the
/// view keeps a translator from being able to drop or reorder it, and keeps
/// it from being duplicated across both catalogs. `label_en` exists so the
/// export never has to call `t()` to get English text; it must read the same
/// as the English catalog entry named beside it, but nothing enforces that
/// mechanically — if you retext a `history.status_*`/`history.rollback_note`
/// English value, update the matching `label_en` here too.
///
/// RFC-089 D5 is the one deliberate exception: Copy log is "English for
/// other tools and other people" (the RFC's own words), not the on-screen
/// wording, so `"Rolled back"`/`"Rollback failed"` below stay exactly as
/// they were while `history.rollback_note`/`history.status_rollback_failed`
/// themselves become "Undone"/"Undo failed" on screen.
struct StatusSummary {
    glyph: &'static str,
    label_key: &'static str,
    label_en: &'static str,
    // RFC-073 D9: the on-screen badge — `glyph`/`label_en` stay as they
    // were, since `export_text` below needs a plain-text indicator, not a
    // coloured `Element`. "Rolled back" and "Some failed" are aggregates
    // across many projects, not one of `ProjectOperationOutcome`'s three
    // values, so they are not read from `badge_for_operation_outcome`:
    // `Rolled back` (the attempt failed, but recovery succeeded) and
    // `Rollback failed`/`Failed` all get `danger`/alert — the words beside
    // them, not the symbol, carry which one happened; `Some failed` gets
    // its own `warning` tone, since it is genuinely neither a clean success
    // nor a clean failure.
    badge: (Tone, snora::Icon),
}

fn summarise_status(result: &OperationResult) -> StatusSummary {
    let succeeded = result.successful_projects().len();
    let failed = result.failed_projects().len();
    let skipped = result.skipped_projects().len();

    if result.rollback_attempted {
        if result.rollback_succeeded == Some(true) {
            // Reuses the existing `history.rollback_note` key — the same
            // "Rolled back" text `view_log_detail` already renders below.
            StatusSummary {
                glyph: "↩",
                label_key: "history.rollback_note",
                label_en: "Rolled back",
                badge: (Tone::Danger, status_symbol::alert()),
            }
        } else {
            StatusSummary {
                glyph: "✗",
                label_key: "history.status_rollback_failed",
                label_en: "Rollback failed",
                badge: (Tone::Danger, status_symbol::alert()),
            }
        }
    } else if succeeded > 0 && failed == 0 {
        // RFC-073 A8 follow-up §2: a run with at least one done project and
        // no failures reads Done even when another project was skipped (the
        // most common Get latest run, where one project needed a choice) —
        // skipped is only its own arm below when nothing was done at all.
        StatusSummary {
            glyph: "✓",
            label_key: "history.status_success",
            label_en: "Done",
            badge: (Tone::Success, status_symbol::all_set()),
        }
    } else if failed > 0 && (succeeded > 0 || skipped > 0) {
        StatusSummary {
            glyph: "⚠",
            label_key: "history.status_partial",
            label_en: "Some failed",
            badge: (Tone::Warning, status_symbol::alert()),
        }
    } else if skipped > 0 && failed == 0 {
        StatusSummary {
            glyph: "-",
            label_key: "history.status_skipped",
            label_en: "Skipped",
            badge: (Tone::Info, status_symbol::skipped()),
        }
    } else {
        StatusSummary {
            glyph: "✗",
            label_key: "history.status_failed",
            label_en: "Failed",
            badge: (Tone::Danger, status_symbol::alert()),
        }
    }
}

/// RFC-073 handoff Amendment A3 §1: the same success/partial/failure tone
/// and icon decision this file already makes for its own entries
/// (including the rollback cases, which a simple success/failed/skipped
/// count does not know about), exposed for the activity strip's aggregate
/// summary — one source of truth for what "partial" means, rather than a
/// second, narrower guess living beside it.
pub(crate) fn aggregate_badge(result: &OperationResult) -> (Tone, snora::Icon) {
    summarise_status(result).badge
}

/// RFC-073 A8 handoff Amendment A4 §2: a project's own
/// state within a logged run. `ProjectOperationResult` carries no
/// per-project rollback field of its own — only freezer.rs's own, richer
/// `FreezeProjectResult` does — so this reasons from the run's aggregate
/// `rollback_attempted`/`rollback_succeeded` plus its `recovery_hints`
/// instead: `execute_freeze_with_message` rolls back *everything* already
/// done in the run as soon as one project fails, so every project that
/// succeeded in a run with `rollback_attempted` really was subject to one.
/// `recovery_hints` is keyed by `project_id`; a project named there is one
/// whose own rollback failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProjectRunOutcome {
    Done,
    Failed,
    Skipped,
    RolledBack,
    RollbackFailed,
}

pub(crate) fn project_run_outcome(
    result: &OperationResult,
    recovery_hints: &[RecoveryHint],
    pr: &ProjectOperationResult,
) -> ProjectRunOutcome {
    if result.rollback_attempted && pr.effective_outcome() == ProjectOperationOutcome::Succeeded {
        let has_hint = recovery_hints
            .iter()
            .any(|hint| hint.project_id == pr.project_id);
        if result.rollback_succeeded != Some(true) && has_hint {
            ProjectRunOutcome::RollbackFailed
        } else {
            ProjectRunOutcome::RolledBack
        }
    } else {
        match pr.effective_outcome() {
            ProjectOperationOutcome::Succeeded => ProjectRunOutcome::Done,
            ProjectOperationOutcome::Failed => ProjectRunOutcome::Failed,
            ProjectOperationOutcome::Skipped => ProjectRunOutcome::Skipped,
        }
    }
}

/// RFC-073 D9: exhaustive, so a new [`ProjectRunOutcome`] variant without a
/// mapping fails to compile.
///
/// RFC-073 A8 handoff Amendment A5 §1: `RolledBack` is
/// `Info`/`skipped`, not `Danger`/`alert` — the accepted RFC's own addendum
/// gives it the info tone and the skipped symbol specifically so that a red
/// row is always one that needs acting on, and a rolled-back project does
/// not; only `RollbackFailed` (the rollback itself did not finish) stays
/// red.
pub(crate) fn badge_for_project_run_outcome(outcome: ProjectRunOutcome) -> (Tone, snora::Icon) {
    match outcome {
        ProjectRunOutcome::Done => (Tone::Success, status_symbol::all_set()),
        ProjectRunOutcome::Skipped | ProjectRunOutcome::RolledBack => {
            (Tone::Info, status_symbol::skipped())
        }
        ProjectRunOutcome::Failed | ProjectRunOutcome::RollbackFailed => {
            (Tone::Danger, status_symbol::alert())
        }
    }
}

#[cfg(test)]
mod tests;

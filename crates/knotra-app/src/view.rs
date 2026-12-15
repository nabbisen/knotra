//! View functions for each screen.
//!
//! Each sub-module exports a single `view(state) -> Element<Message>` function.
//! Views are pure — they only read `AppState` and emit `Message`s.
pub mod activity_strip;
pub mod add_project_modal;
pub mod command_copy_row;
pub mod command_palette;
pub mod detail_panel;
pub mod overlays;
pub mod remove_project_dialog;
pub mod selection_bar;
pub mod shell;
pub mod shortcuts_overlay;
pub mod workspace_manager;

// RFC-037 Stage 1: `bulk_modals` was renamed to `overlays` (the RFC's own
// name for the split-up module). `tests.rs` still calls two `pub(crate)`
// changelog helpers (`changelog_result_counts`, `changelog_markdown_preview`)
// by their old `crate::view::bulk_modals::...` path, and R8 forbids editing
// `tests.rs` in this stage — so this alias keeps that path resolving without
// touching it. `#[cfg(test)]`-gated the same way `app.rs`'s
// `resolve_project_file_path` re-export is, since nothing outside `tests.rs`
// uses this path — not part of this RFC's scope table; flagged in the
// Stage 1 review request, not silently added.
#[cfg(test)]
pub(crate) use overlays as bulk_modals;

pub mod dashboard;
pub mod history;
pub mod ids;
mod measured_responsive;
pub mod settings;
pub mod startup_banner;
pub mod time;

use crate::{message::Message, state::AppState};
use iced::Element;

/// Render the full application layout.
///
/// Layer structure (bottom to top):
///
/// ```text
/// snora::render(AppLayout)          ← skeleton + modal overlays + snora close sinks
///   ├─ header: shell (RFC-034 R12) — workspace switcher, Dashboard/History
///   │          nav, right cluster (status, refresh, palette, settings)
///   ├─ body: (screen + sel_bar + activity_strip + detail_panel)
///   ├─ header_menu: shell::switcher_menu, when open — dismissed by
///   │               on_close_menus, independent of the dialog/sheet group
///   ├─ dialog: one of the twelve non-sheet `Layer`s — `AppLayout::dialog`
///   │          is a single slot
///   ├─ sheet: `Layer::Resolve`
///   └─ on_close_modals: Message::Shortcut(ShortcutMessage::Close)
/// ```
///
/// Task 098 Amendment A2: every window — including the command palette,
/// Add project and the shortcuts sheet, previously pushed as their own
/// centred `iced::widget::stack` layers above `render(layout)` — now goes
/// through `AppLayout::dialog`/`sheet`, so every one of them gets the
/// engine's own opaque surface, full-window dim, and scrim click-to-close.
/// `dialog`'s content is chosen from `layer::top_layer(state)` through one
/// exhaustive `match` with no `_` arm (below), rather than the old
/// `if`/`else` chain plus three independent `Option` flags — the window
/// drawn and the window `top_layer` (and so the keyboard) considers open
/// can no longer disagree, and a thirteenth `Layer` variant fails this
/// file to compile until it is given a row here. `WorkspaceMenu` stays in
/// `header_menu`, unchanged — it was never part of the dialog/sheet group.
pub fn app_view<'a>(state: &'a AppState) -> Element<'a, Message> {
    use crate::message::{ShortcutMessage, WorkspaceMessage};
    use crate::state::ActiveModal;
    use crate::state::layer::{self, Layer};
    use iced::Length;
    use iced::widget::{column, row, scrollable};
    use knotra_ui::widget::escape_first;
    use snora::{AppLayout, Dialog, Sheet, SheetEdge, SheetSize, render};

    // Task 111: every dialog/sheet's content is wrapped in `escape_first`
    // before it is handed to `Dialog::new`/`Sheet::new`, below — the same
    // `Message::Shortcut(ShortcutMessage::Close)` `on_close_modals` already
    // publishes, just seen and captured one layer earlier, ahead of the
    // content itself. See `escape_first`'s own module doc for why: a
    // focused `text_input` inside that content would otherwise capture
    // Escape first and the window would need a second press to close.
    let on_escape = Message::Shortcut(ShortcutMessage::Close);

    // -----------------------------------------------------------------------
    // Body: screen content + selection bar + activity strip. The persistent
    // workspace-tab strip moved into the shell header (RFC-034 R12/R13).
    //
    // `mode` is `state.width_mode` — read once here and passed to both
    // `dashboard::view` and `selection_bar::view`, so both siblings agree
    // (RFC-035 R8, Handoff 027 Ruling 6.2). **Reversed from a `responsive`
    // measurement to a state field fed by `Message::WindowResized`**
    // (Handoff 029): `focus_order` runs inside `update()`, where no
    // `responsive` closure's `Size` is reachable, so a widget-local
    // measurement could never be seen by keyboard handling. See
    // `width_mode.rs`'s module doc for the full history.
    // -----------------------------------------------------------------------
    let mode = state.width_mode;

    // RFC-074 Stage 1 D4: the bar's actions (Check for updates, Get latest
    // safely, Save release point, Change work area) all belong to the
    // dashboard — drawing it on History or Settings offered dashboard
    // actions on a screen that has nothing to do with them.
    //
    // `selection_bar::view` only ever returns `None` when `!state.
    // selection_mode` (`selection_bar.rs`'s own first line) — so whether it
    // is drawn is exactly `state.selection_mode` on the dashboard screen,
    // with no need to build it just to ask.
    let sel_bar_open =
        matches!(state.screen, crate::state::Screen::Dashboard) && state.selection_mode;

    // RFC-033 Amendment A6 K2 / Amendment A7: on the dashboard, its own
    // chrome (header, banner, toolbar, status), the selection bar, and the
    // activity strip are all laid out in one flex pass — never nesting
    // `dashboard::view`'s own `Length::Fill` column as a single Shrink-
    // competing sibling of theirs (that nesting let the toolbar get
    // squeezed below its natural height while still drawing wholly inside
    // the window, Review 364 K2). Amendment A7 adds a second concern one
    // flex pass alone cannot answer: at the floor, the *fixed* parts above
    // plus the list's own minimum can together exceed the window, with no
    // ordering that fixes it (Review 365). `measured_responsive` measures
    // every fixed piece's real natural height, at the real available
    // width, before choosing: if they fit, this is the flex pass above,
    // unchanged; if they do not, everything below the shell bar becomes
    // one scrollable instead, the list laid out at its own natural height
    // inside it (Amendment A7 §2 rules 2-3). History and Settings keep the
    // old nesting; neither has a selection bar or this floor problem, and
    // Amendment A7's own evidence covers the dashboard only.
    let main_col: Element<'a, Message> = if matches!(state.screen, crate::state::Screen::Dashboard)
    {
        use std::rc::Rc;

        use dashboard::Piece;
        use measured_responsive::measured_responsive;

        let p = dashboard::pieces(state, mode);

        let sel_bar: Option<Piece<'a>> = state.selection_mode.then(|| {
            let piece: Piece<'a> =
                Rc::new(move || selection_bar::view(state, mode).expect("selection_mode true"));
            piece
        });
        let activity: Option<Piece<'a>> = activity_strip::view(state).is_some().then(|| {
            let piece: Piece<'a> =
                Rc::new(move || activity_strip::view(state).expect("checked Some above"));
            piece
        });

        let mut probes: Vec<measured_responsive::Probe<'a>> = Vec::new();
        {
            let probe = p.list_min.clone();
            probes.push(Box::new(move || probe()));
        }
        for piece in [
            Some(p.header.clone()),
            p.banner.clone(),
            p.toolbar.clone(),
            sel_bar.clone(),
            activity.clone(),
            p.status.clone(),
        ]
        .into_iter()
        .flatten()
        {
            probes.push(Box::new(move || piece()));
        }

        measured_responsive(probes, move |available, sizes| {
            // RFC-033 Amendment A9 §1 (Review 367 L1): the real column
            // below puts `dashboard::BODY_SPACING` between every child,
            // the same count of children as `probes` (one per piece,
            // `list_min` standing in for the list's own slot) — a plain
            // sum of natural heights alone left out that spacing, so a
            // window as much as `BODY_SPACING * (probes.len() - 1)` too
            // short still measured as "fits". Counted here from the same
            // named constant the real column's own `.spacing(...)` calls
            // below use, so neither can drift from the other again.
            let list_min_height = sizes[0].height;
            let fixed_height: f32 = sizes[1..].iter().map(|s| s.height).sum();
            let gaps = dashboard::BODY_SPACING * (sizes.len().saturating_sub(1)) as f32;
            let scrolling = fixed_height + list_min_height + gaps > available.height;

            let mut children: Vec<Element<'a, Message>> = vec![(p.header)()];
            if let Some(banner) = &p.banner {
                children.push(banner());
            }
            if let Some(toolbar) = &p.toolbar {
                children.push(toolbar());
            }

            if scrolling {
                // Amendment A7 §2 rule 3: the list at its own natural
                // height, no inner scrollable of its own — the single
                // scrollable wrapping this whole column, below, is the
                // only one.
                children.push((p.list_content)());
                if let Some(bar) = &sel_bar {
                    children.push(bar());
                }
                if let Some(strip) = &activity {
                    children.push(strip());
                }
                if let Some(status) = &p.status {
                    children.push(status());
                }
                scrollable(column(children).spacing(dashboard::BODY_SPACING))
                    .height(Length::Fill)
                    .id(ids::body::body_scroll())
                    .into()
            } else {
                children.push(
                    scrollable((p.list_content)())
                        .height(Length::Fill)
                        .id(ids::body::list_scroll())
                        .into(),
                );
                if let Some(bar) = &sel_bar {
                    children.push(bar());
                }
                if let Some(strip) = &activity {
                    children.push(strip());
                }
                if let Some(status) = &p.status {
                    children.push(status());
                }
                column(children)
                    .height(Length::Fill)
                    .spacing(dashboard::BODY_SPACING)
                    .into()
            }
        })
    } else {
        let activity = activity_strip::view(state);
        let screen_content: Element<'_, Message> =
            if matches!(state.screen, crate::state::Screen::History) {
                history::view(state)
            } else {
                settings::view(state)
            };
        let mut col = column![screen_content].height(Length::Fill);
        if let Some(strip) = activity {
            col = col.push(strip);
        }
        col.into()
    };

    // Detail panel (RFC-0014) — horizontally adjacent to main column.
    //
    // Task 117: the panel's own leading edge, a 1px `palette.border` line
    // the full height of the row — the only thing between it and the main
    // column used to be the main column's own scrollbar, with nothing on
    // screen marking where the page ends and the panel begins. Built as
    // its own element here, not as a border on either neighbour, so only
    // this one line is drawn (the same choice `list.rs`'s own divider
    // makes, for the same reason: a border on the container would also
    // draw along the top/bottom/far edges, which this task does not ask
    // for).
    let body: Element<'_, Message> = if state.detail_panel.open_project_id.is_some() {
        if let Some(panel) = detail_panel::view(state) {
            use iced::widget::rule;
            let edge_color =
                snora::design::style::color::to_iced_color(state.theme.tokens.palette.border);
            let edge: Element<'_, Message> = rule::vertical(1.0)
                .style(move |_theme: &iced::Theme| rule::Style {
                    color: edge_color,
                    radius: 0.0.into(),
                    fill_mode: rule::FillMode::Full,
                    snap: true,
                })
                .into();
            row![main_col, edge, panel].into()
        } else {
            main_col
        }
    } else {
        main_col
    };

    // RFC-075 stage 2 Amendment A2 §2 (Review 300 F2): one `focus_by_id`
    // wrap for the **whole page** — the header and the body together, not
    // two separate wraps. Two separate instances were tried first and
    // found broken: whichever one focus had just left (crossing from the
    // header into the body, say) could not tell "my own remembered
    // control moved elsewhere, deliberately" from "my own remembered
    // control lost its spot" — both look identical from inside a
    // region that cannot see focus outside itself — so it reclaimed
    // focus right back, and Tab could never leave the header at all
    // (seen directly: every acceptance test got stuck on the first
    // chip). One wrap removes the "outside" entirely. `AppLayout`'s own
    // header/body composition (`build_skeleton`, `snora-0.65.0/src/
    // render.rs`) is itself nothing more than `column![container(header)
    // ..., container(body)...]` with no special stickiness — reproduced
    // here directly, through `AppLayout::new(page)` with no `.header(...)`
    // call, rather than fighting that slot apart again afterward (an
    // `Element` cannot be un-wrapped). The only thing this gives up is
    // `HEADER_REGION`/`BODY_REGION` (`.header(...)`'s own ids for snora's
    // F6 zone cycling) — knotra does not bind F6 to anything today.
    let page = column![shell::view(state), body];
    // RFC-075 stage 3 §1, Amendment A2 §1: `reserved` names only controls
    // the view draws *right now* — `ids::shell::refresh()` always (Check
    // now has no container to disappear with), `ids::selection_bar::
    // fetch()` only while the selection bar is drawn (`sel_bar.is_some()`,
    // the exact same condition `main_col`'s own push above reads),
    // `ids::detail_panel::fetch()` only while the panel is open (the same
    // `state.detail_panel.open_project_id.is_some()` `body`'s own branch
    // above reads). A reserved id whose own container has closed must
    // never be a candidate for `merge_reserved` to reinstate on anyone's
    // behalf but its own, former occupant's — Review 303 F1: naming it
    // here unconditionally let it be reinstated as a false "still there"
    // neighbour for whichever *other* control's focus the container's own
    // disappearance actually orphaned.
    let mut reserved = vec![ids::shell::refresh()];
    if sel_bar_open {
        reserved.push(ids::selection_bar::fetch());
    }
    if state.detail_panel.open_project_id.is_some() {
        reserved.push(ids::detail_panel::fetch());
    }
    // RFC-074 Stage 2 D5 / Stage 3 D5: the toolbar's own "Get latest
    // safely" and every row's own copy of it self-disable while an
    // operation runs, the same as the controls above — both conditions
    // (`get_latest_button_visible`, `visible_row_get_latest_ids`) are the
    // exact same shared predicates their own view-builder call sites
    // read, so this can never name an id while it is not actually drawn.
    // Both are gated on the dashboard screen first: neither the toolbar
    // nor a row exists in the tree on History or Settings, regardless of
    // what `get_latest_button_visible` alone would answer — the same
    // "named only while actually drawn" rule `sel_bar_open`'s own gate
    // above already follows (RFC-074 Stage 1 D4).
    if matches!(state.screen, crate::state::Screen::Dashboard) {
        if dashboard::get_latest_button_visible(state) {
            reserved.push(ids::toolbar::get_latest());
        }
        reserved.extend(dashboard::visible_row_get_latest_ids(state));
    }
    let page: Element<'_, Message> = knotra_ui::widget::focus_by_id_page(page, &reserved);

    // -----------------------------------------------------------------------
    // snora AppLayout: skeleton + standard modal overlays (RFC-0013).
    //
    // `AppLayout::dialog` is a single slot (last write wins). Task 098
    // Amendment A2: its content is chosen from `layer::top_layer(state)`
    // through one exhaustive `match`, which already encodes the full
    // priority order every window's close site and focus order already
    // agree on (`state/layer.rs`'s own doc comment) — so this match needs
    // no separate priority logic of its own, unlike the `if`/`else` chain
    // it replaces. `Resolve` is the one variant that maps to `sheet`
    // (right-docked) instead of `dialog` (centred); every other variant
    // maps to `dialog` or to nothing (`None`, `WorkspaceMenu` — the
    // latter stays in `header_menu`, set separately below).
    //
    // on_close_modals dispatches ShortcutMessage::Close. The update layer
    // closes exactly one topmost visible layer per close action.
    // -----------------------------------------------------------------------
    let mut layout = AppLayout::new(page)
        .direction(knotra_ui::widget::APP_DIRECTION)
        .on_close_modals(Message::Shortcut(ShortcutMessage::Close));

    // Switcher dropdown: a `header_menu` layer, distinct from the
    // dialog/sheet modal group above. Dismissed by `on_close_menus`
    // (click-outside) or by choosing a menu item — never by
    // `close_topmost_layer`'s Escape-driven stack (RFC-034 R11 leaves that
    // function's branch ordering untouched; this menu is not part of it).
    if let Some(menu) = shell::switcher_menu(state) {
        layout = layout
            .header_menu(menu)
            .on_close_menus(Message::Workspace(WorkspaceMessage::SwitcherToggled));
    }

    let top_layer = layer::top_layer(state);
    match top_layer {
        None | Some(Layer::WorkspaceMenu) => {}
        Some(Layer::ShortcutsSheet) => {
            let el: Element<'_, Message> = shortcuts_overlay::view(state);
            layout = layout.dialog(Dialog::new(escape_first(el, on_escape.clone())));
        }
        Some(Layer::Palette) => {
            let el: Element<'_, Message> = command_palette::view(state);
            layout = layout.dialog(Dialog::new(escape_first(el, on_escape.clone())));
        }
        Some(Layer::AddProject) => {
            if let Some(el) = add_project_modal::view(state) {
                layout = layout.dialog(Dialog::new(escape_first(el, on_escape.clone())));
            }
        }
        Some(Layer::WorkspaceCreate)
        | Some(Layer::WorkspaceRename)
        | Some(Layer::WorkspaceDelete) => {
            if let Some(el) = workspace_manager::view(state) {
                layout = layout.dialog(Dialog::new(escape_first(el, on_escape.clone())));
            }
        }
        Some(Layer::GetLatest) => {
            let el: Element<'_, Message> = overlays::pull_modal(state);
            layout = layout.dialog(Dialog::new(escape_first(el, on_escape.clone())));
        }
        Some(Layer::SaveReleasePoint) => {
            let el: Element<'_, Message> = overlays::tag_modal(state);
            layout = layout.dialog(Dialog::new(escape_first(el, on_escape.clone())));
        }
        Some(Layer::ChangeWorkArea) => {
            let el: Element<'_, Message> = overlays::switch_modal(state);
            layout = layout.dialog(Dialog::new(escape_first(el, on_escape.clone())));
        }
        Some(Layer::GenerateNotes) => {
            let el: Element<'_, Message> = overlays::changelog_modal(state);
            layout = layout.dialog(Dialog::new(escape_first(el, on_escape.clone())));
        }
        Some(Layer::Resolve(_)) => {
            // Right-docked resolve panel → snora Sheet anchored to the End edge.
            //
            // RFC-058 D3: `Sheet` exposes only `new`/`at`/`with_size`
            // (`snora-core-0.52.0::overlay::Sheet`) — no style
            // hook. Its own drawn edge (fill `background.base`, 1px
            // border `background.weak`) measures 1.29–1.35:1, well
            // under the 3:1 SC 1.4.11 floor, and knotra cannot change
            // it. The content passed here — `resolve_panel`, whose
            // outermost element is `overlay::surface` — is what
            // supplies the panel's only perceivable, compliant edge.
            // See `overlay.rs::surface`'s own comment for why that
            // border is load-bearing, not decorative.
            //
            // `pid` is read back from `state.active_modal`, not from the
            // `top_layer` match above, so it borrows from `state` (the
            // lifetime `resolve_panel` and this function's return type
            // both need) rather than from a local owned by this function.
            if let ActiveModal::Resolve(ref pid) = state.active_modal {
                let el: Element<'_, Message> = overlays::resolve_panel(state, pid);
                layout = layout.sheet(
                    Sheet::new(escape_first(el, on_escape.clone()))
                        .at(SheetEdge::End)
                        .with_size(SheetSize::Half),
                );
            }
        }
        Some(Layer::RemoveProject) => {
            if let Some(el) = remove_project_dialog::view(state) {
                layout = layout.dialog(Dialog::new(escape_first(el, on_escape.clone())));
            }
        }
    }

    render(layout)
}

/// The plain-language label for an operation kind — moved here from
/// `activity_strip.rs` (RFC-038 Stage 4 §1a) so `history.rs` can reuse the
/// same mapping instead of writing a second `match` over the same six
/// variants, which is exactly the parallel-systems shape RFC-034 R7 exists
/// to prevent. `view.rs` is the shared ancestor of both submodules, so
/// `super::operation_kind_label` resolves from either without a new module.
pub(crate) fn operation_kind_label<'a>(
    state: &'a AppState,
    kind: &knotra_vcs::model::operation::OperationKind,
) -> &'a str {
    use knotra_vcs::model::operation::OperationKind;
    state.t(match kind {
        OperationKind::StatusRefresh => "plain.activity.kind_refresh",
        OperationKind::Fetch => "plain.activity.kind_fetch",
        OperationKind::SmartPull => "plain.activity.kind_smart_pull",
        OperationKind::ContextSwitch => "plain.activity.kind_context_switch",
        OperationKind::Freeze => "plain.save_release_point",
        OperationKind::FreezeRollback => "plain.activity.kind_freeze_rollback",
    })
}

/// Maps a persisted `skip_reason` (RFC-046 D1: a stable `RetryExclusionReason`
/// code) through the catalog for on-screen display, falling back to the
/// stored value verbatim when it is not a recognised code — a value written
/// before that contract was enforced, RFC-046 D4's deliberate forward/backward
/// compatibility, not an error case. Moved here (from `history.rs`, its only
/// caller before RFC-046 A1/D6/R10) so `overlays/smart_pull.rs` can share this
/// one mapping too, rather than writing a second copy that must stay
/// identical to the first — the same parallel-systems shape
/// `operation_kind_label` above exists to prevent (RFC-034 R7), now also the
/// case RFC-038's `label_en` pairing needed a guard for (RFC-046 A1 R11).
pub(crate) fn skip_reason_display<'a>(state: &'a AppState, reason: &'a str) -> &'a str {
    if let Some(reason) = knotra_vcs::model::operation::RetryExclusionReason::from_code(reason) {
        return state.t(reason.i18n_key());
    }
    // Task 144 §3: the `SmartPullSkipReason` half of the same `skip_reason`
    // field (`app/sync.rs`'s `pull_skipped_entries`) — before this, only
    // `retry:` codes resolved here, so a `skip:` code (the entry's own
    // disposition, e.g. `Excluded`) fell through to `reason` itself:
    // hard-coded English, live, even in the Japanese UI.
    if let Some(reason) = knotra_vcs::model::operation::SmartPullSkipReason::from_code(reason) {
        return state.t(reason.i18n_key());
    }
    reason
}

/// RFC-081 D3: a failed project's own one-line reason, shown always
/// (never gated behind Show details) beside its row — the same
/// derivation Save release point's own window already used only for
/// itself (`overlays/freezer.rs`, before this was pulled out here),
/// now shared by every surface that reports a failed project.
///
/// Git's own `stderr` often leads with a `hint:` line of its own (e.g.
/// "hint: Please commit your changes or stash them"), which is advice
/// about the error, not the reason itself — every such line is skipped
/// in favour of the first one that is not. `error_message` (knotra's
/// own English, Copy log only — RFC-038 A1) is the fallback when
/// `stderr` has nothing usable at all (a missing folder has no command
/// output).
pub(crate) fn reason_line<'a>(stderr: &'a str, error_message: Option<&'a str>) -> Option<&'a str> {
    stderr
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("hint:"))
        .or(error_message)
}

/// RFC-081 D3/D5: a step's own sentence, through the catalog — the only
/// text a `RecoveryHint` ever draws on screen. `RecoveryHint::situation`
/// itself (English, developer-written) is for Copy log only and is never
/// drawn (D5's own test: "no `situation` string is drawn"); an old
/// History entry with `situation_kind: None` (RFC-081 S6, a file saved
/// before this field existed) draws no sentence at all.
///
/// `target` fills `RecoverySituation::SwitchFailed`'s own `{target}`
/// placeholder — the only situation with one. Every other situation's
/// sentence has no placeholder, so `target` is ignored for it. `None`
/// (History's own generic per-project rendering has no target name to
/// give) leaves that one placeholder empty rather than drawing it
/// literally.
pub(crate) fn situation_sentence(
    state: &AppState,
    kind: knotra_vcs::model::operation::RecoverySituation,
    target: Option<&str>,
) -> String {
    let template = state.t(kind.message_key());
    if kind == knotra_vcs::model::operation::RecoverySituation::SwitchFailed {
        crate::placeholders::fill(template, &[("target", target.unwrap_or(""))])
    } else {
        template.to_owned()
    }
}

#[cfg(test)]
mod reason_line_tests {
    use super::reason_line;

    /// RFC-081 handoff §3's own probed split-history `stderr`, exactly:
    /// "The reason line, given the probed split-history `stderr`, is
    /// 'fatal: Not possible to fast-forward, aborting.'"
    #[test]
    fn skips_the_leading_hint_line_for_the_handoff_s_own_probed_split_history_stderr() {
        let stderr = "hint: Diverging branches can't be fast-forwarded, you need to merge or \
                       rebase them.\nfatal: Not possible to fast-forward, aborting.\n";
        assert_eq!(
            reason_line(stderr, None),
            Some("fatal: Not possible to fast-forward, aborting.")
        );
    }

    #[test]
    fn skips_more_than_one_leading_hint_line() {
        let stderr = "hint: one\nhint: two\nfatal: the real reason\n";
        assert_eq!(reason_line(stderr, None), Some("fatal: the real reason"));
    }

    #[test]
    fn falls_back_to_error_message_when_stderr_has_nothing_usable() {
        assert_eq!(
            reason_line("", Some("a missing folder has no command output")),
            Some("a missing folder has no command output")
        );
        assert_eq!(
            reason_line("hint: only advice, no reason\n", Some("the fallback")),
            Some("the fallback")
        );
    }

    #[test]
    fn is_none_when_neither_stderr_nor_error_message_has_anything() {
        assert_eq!(reason_line("", None), None);
        assert_eq!(reason_line("hint: only advice\n", None), None);
    }
}

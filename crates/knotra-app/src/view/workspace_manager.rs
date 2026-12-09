//! Workspace management dialogs.
//!
//! RFC-034 R9: these three dialogs are the validating migration for the
//! overlay host. Content is unchanged from RFC-023; only the surrounding
//! surface (opaque, via [`knotra_ui::widget::overlay`]) and its routing
//! (through `AppLayout::dialog` in `view.rs`, giving the scrim and input
//! blocking) changed.

use iced::{
    Element,
    widget::{column, text},
};

use knotra_ui::widget::{
    danger_control_maybe, ghost_control, guided_field_focused,
    overlay::{OverlayWidth, SurfaceSize, dialog_footer, surface},
    primary_control_maybe,
};

use crate::{
    message::{Message, WorkspaceMessage},
    state::{AppState, workspace_mgr},
};

/// Whether the Confirm button's disabled-reason text should render.
/// Reproduces `guided_button`'s own rule verbatim: the reason shows only
/// while the button is genuinely disabled. `pub(crate)` so it can be
/// tested directly rather than by inspecting rendered output, which this
/// codebase's test suite has no existing way to do.
pub(crate) fn confirm_shows_reason(has_on_press: bool, reason: Option<&str>) -> bool {
    !has_on_press && reason.is_some()
}

/// RFC-075 stage 3 §3: the entry for whichever workspace-manager dialog
/// is open, or `None` if none is. The name field for create/rename; the
/// safe action, `Cancel`, for delete, which has no field (R6: a
/// destructive dialog should not default focus onto its destructive
/// action).
pub fn entry_id(state: &AppState) -> Option<iced::widget::Id> {
    if state.workspace_mgr.create_dialog.is_some() || state.workspace_mgr.rename_dialog.is_some() {
        return Some(crate::view::ids::workspace_manager::name());
    }
    if state.workspace_mgr.confirm_delete.is_some() {
        return Some(crate::view::ids::workspace_manager::delete_cancel());
    }
    None
}

pub fn view(state: &AppState) -> Option<Element<'_, Message>> {
    if let Some(dialog) = &state.workspace_mgr.create_dialog {
        return Some(workspace_name_dialog(state, NameDialog::Create(dialog)));
    }

    if let Some(dialog) = &state.workspace_mgr.rename_dialog {
        return Some(workspace_name_dialog(state, NameDialog::Rename(dialog)));
    }

    if let Some(dialog) = &state.workspace_mgr.confirm_delete {
        return Some(delete_dialog(state, dialog));
    }

    None
}

#[derive(Clone, Copy)]
enum NameDialog<'a> {
    Create(&'a workspace_mgr::CreateWorkspaceDialog),
    Rename(&'a workspace_mgr::RenameWorkspaceDialog),
}

fn workspace_name_dialog<'a>(state: &'a AppState, dialog: NameDialog<'a>) -> Element<'a, Message> {
    let (title, confirm_label, value, error, confirm, cancel) = match dialog {
        NameDialog::Create(dialog) => (
            state.t("workspace.create.title"),
            state.t("workspace.create.confirm"),
            dialog.name.as_str(),
            dialog.error.as_deref(),
            WorkspaceMessage::CreateWorkspaceConfirmed,
            WorkspaceMessage::CreateWorkspaceCancelled,
        ),
        NameDialog::Rename(dialog) => (
            state.t("workspace.rename.title"),
            state.t("workspace.rename.confirm"),
            dialog.new_name.as_str(),
            dialog.error.as_deref(),
            WorkspaceMessage::RenameWorkspaceConfirmed,
            WorkspaceMessage::RenameWorkspaceCancelled,
        ),
    };

    let field = match dialog {
        NameDialog::Create(_) => guided_field_focused(
            &state.theme.tokens,
            state.t("workspace.name_label"),
            state.t("workspace.name_hint"),
            value,
            |s| Message::Workspace(WorkspaceMessage::CreateWorkspaceNameChanged(s)),
            error,
            crate::view::ids::workspace_manager::name(),
        ),
        NameDialog::Rename(_) => guided_field_focused(
            &state.theme.tokens,
            state.t("workspace.name_label"),
            state.t("workspace.name_hint"),
            value,
            |s| Message::Workspace(WorkspaceMessage::RenameWorkspaceNameChanged(s)),
            error,
            crate::view::ids::workspace_manager::name(),
        ),
    };

    let reason = if value.trim().is_empty() {
        Some(state.t("workspace.error.empty_name"))
    } else {
        None
    };

    let tokens = &state.theme.tokens;
    let confirm_on_press = (!value.trim().is_empty()).then_some(Message::Workspace(confirm));
    let confirm_btn = primary_control_maybe(
        tokens,
        confirm_label,
        confirm_on_press.clone(),
        crate::view::ids::workspace_manager::confirm(),
    );
    let confirm: Element<'_, Message> = if confirm_shows_reason(confirm_on_press.is_some(), reason)
    {
        column![
            confirm_btn,
            // RFC-071 Amendment A3 D14: a reason — `body`.
            text(reason.unwrap_or_default())
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens))
        ]
        .spacing(6)
        .into()
    } else {
        confirm_btn
    };

    // RFC-033 Amendment A1: Cancel is plain text (`ghost`), together with
    // the one Primary (`confirm`) on the footer's right, Cancel first.
    let cancel_btn = ghost_control(
        tokens,
        state.t("action.cancel"),
        Message::Workspace(cancel.clone()),
        crate::view::ids::workspace_manager::cancel(),
    );

    let footer = dialog_footer(vec![], cancel_btn, Some(confirm));

    knotra_ui::widget::focus_by_id_window(
        surface(
            tokens,
            SurfaceSize {
                width: OverlayWidth::Standard.resolve(state.window_width),
                window_height: state.window_height,
            },
            title,
            Some(Message::Workspace(cancel)),
            crate::view::ids::workspace_manager::close(),
            field,
            footer,
        ),
        &[],
    )
}

/// Task 144 §3: the delete-workspace dialog's own two sentences, split
/// out as plain-string functions so a test can assert each whole
/// sentence directly.
pub(crate) fn delete_body_text(state: &AppState, name: &str) -> String {
    crate::placeholders::fill(state.t("workspace.delete.body"), &[("name", name)])
}

pub(crate) fn delete_project_count_text(state: &AppState, n: u64) -> String {
    let grouped = crate::placeholders::group_thousands(n);
    crate::placeholders::fill(
        state.t(if n == 1 {
            "workspace.delete.project_count_singular"
        } else {
            "workspace.delete.project_count_plural"
        }),
        &[("n", grouped.as_str())],
    )
}

fn delete_dialog<'a>(
    state: &'a AppState,
    dialog: &'a crate::state::workspace_mgr::DeleteWorkspaceDialog,
) -> Element<'a, Message> {
    let body_text = delete_body_text(state, &dialog.workspace_name);
    let project_count = delete_project_count_text(state, dialog.project_count as u64);

    let can_delete = state.all_workspaces.len() > 1 && dialog.error.is_none();
    let reason = if state.all_workspaces.len() <= 1 {
        Some(state.t("workspace.delete.disabled_last"))
    } else {
        dialog.error.as_deref()
    };

    let tokens = &state.theme.tokens;
    let confirm_on_press = can_delete.then_some(Message::Workspace(
        WorkspaceMessage::DeleteWorkspaceConfirmed,
    ));
    let confirm_btn = danger_control_maybe(
        tokens,
        state.t("workspace.delete.confirm"),
        confirm_on_press.clone(),
        crate::view::ids::workspace_manager::confirm_delete(),
    );
    let confirm: Element<'_, Message> = if confirm_shows_reason(confirm_on_press.is_some(), reason)
    {
        column![
            confirm_btn,
            // RFC-071 Amendment A3 D14: a reason — `body`.
            text(reason.unwrap_or_default())
                .size(snora::design::style::text::body_size(tokens))
                .line_height(snora::design::style::text::body_line_height(tokens))
        ]
        .spacing(6)
        .into()
    } else {
        confirm_btn
    };

    // RFC-033 Amendment A1: Cancel is plain text (`ghost`); the danger
    // `confirm` is this dialog's one Primary — together on the right,
    // Cancel first.
    let cancel_btn = ghost_control(
        tokens,
        state.t("action.cancel"),
        Message::Workspace(WorkspaceMessage::DeleteWorkspaceCancelled),
        crate::view::ids::workspace_manager::delete_cancel(),
    );

    let footer = dialog_footer(vec![], cancel_btn, Some(confirm));

    let body = column![
        text(body_text)
            .size(snora::design::style::text::body_size(tokens))
            .line_height(snora::design::style::text::body_line_height(tokens)),
        // RFC-071 Amendment A3 D14: a second sentence of the dialog's own
        // body, warning of a consequence — `body`, not a metadata count.
        text(project_count)
            .size(snora::design::style::text::body_size(tokens))
            .line_height(snora::design::style::text::body_line_height(tokens)),
    ]
    .spacing(8);

    knotra_ui::widget::focus_by_id_window(
        surface(
            tokens,
            SurfaceSize {
                width: OverlayWidth::Standard.resolve(state.window_width),
                window_height: state.window_height,
            },
            state.t("workspace.delete.title"),
            Some(Message::Workspace(
                WorkspaceMessage::DeleteWorkspaceCancelled,
            )),
            crate::view::ids::workspace_manager::close(),
            body,
            footer,
        ),
        &[],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::state::AppState;

    /// Task 144 §3: the delete-workspace body sentence, whole, in both
    /// languages — replaces a join that put a stray "." right after the
    /// closing quote in English ('This removes "X". from knotra.') and
    /// ASCII quotes/periods around a Japanese name.
    #[test]
    fn delete_body_text_is_one_whole_sentence_in_both_languages() {
        let en = AppState::new(AppConfig::default());
        assert_eq!(
            delete_body_text(&en, "Task 108 session"),
            "This removes \"Task 108 session\" from knotra. Project folders on this computer stay where they are."
        );

        let mut ja = AppState::new(AppConfig::default());
        ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
        assert_eq!(
            delete_body_text(&ja, "Task 108 session"),
            "削除対象：「Task 108 session」。knotra の一覧から削除します。プロジェクトフォルダーはこのまま残ります。"
        );
    }

    /// Task 144 §3: English singular/plural ("1 project" vs "N projects"
    /// — "1 projects in this workspace" was the bug); Japanese needs no
    /// split.
    #[test]
    fn delete_project_count_text_has_an_english_singular() {
        let en = AppState::new(AppConfig::default());
        assert_eq!(
            delete_project_count_text(&en, 1),
            "1 project in this workspace"
        );
        assert_eq!(
            delete_project_count_text(&en, 3),
            "3 projects in this workspace"
        );

        let mut ja = AppState::new(AppConfig::default());
        ja.catalog = knotra_ui::i18n::Catalog::for_locale(knotra_ui::i18n::Locale::Ja);
        assert_eq!(
            delete_project_count_text(&ja, 1),
            "1 件のプロジェクトがあります"
        );
        assert_eq!(
            delete_project_count_text(&ja, 3),
            "3 件のプロジェクトがあります"
        );
    }
}

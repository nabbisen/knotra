//! Minimal i18n support for knotra.
//!
//! All user-visible strings are routed through this module so that locale
//! support can be expanded in a later phase without touching every view file.
//!
//! Currently supported locales: `en` (English), `ja` (Japanese).

use std::collections::HashMap;

/// Supported UI locale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
pub enum Locale {
    #[default]
    En,
    Ja,
}

impl std::fmt::Display for Locale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Locale::En => write!(f, "English"),
            Locale::Ja => write!(f, "日本語"),
        }
    }
}

/// A translation key.
pub type Key = &'static str;

/// Catalog holds all translations for the active locale.
pub struct Catalog {
    locale: Locale,
    strings: HashMap<Key, &'static str>,
}

impl Catalog {
    pub fn for_locale(locale: Locale) -> Self {
        let strings = match locale {
            Locale::En => en_strings(),
            Locale::Ja => ja_strings(),
        };
        Catalog { locale, strings }
    }

    /// Look up a string by key, falling back to the key itself.
    ///
    /// RFC-042 D3/R4: a miss is never a panic or an empty string in a
    /// release build — crashing a GUI over a missing string is worse than
    /// showing an identifier. `debug_assert!` catches it in tests and debug
    /// builds instead, including keys built dynamically (`err.i18n_key()`
    /// and friends) that the literal-scanning guards in this module's own
    /// tests cannot see at all — this is what covers those.
    pub fn t(&self, key: Key) -> &'static str {
        let value = self.strings.get(key).copied();
        debug_assert!(value.is_some(), "missing i18n key: {key}");
        value.unwrap_or(key)
    }

    pub fn locale(&self) -> Locale {
        self.locale
    }

    /// RFC-049 D4: whether `key` resolves in this catalog, without `t()`'s
    /// fallback-to-the-key-itself masking a miss. Lets a consumer outside
    /// this module (`knotra-app`'s `shortcuts_overlay.rs`, checking every
    /// `BINDINGS` row's `context_key`/`desc_key` against both locales) build
    /// a full list of what is missing, rather than stopping at the first
    /// `t()` call's `debug_assert!` panic.
    pub fn contains_key(&self, key: Key) -> bool {
        self.strings.contains_key(key)
    }

    /// Task 121 §3: whether some key resolves to exactly `value` — the
    /// other direction from `contains_key`, for a consumer that has a
    /// user-visible string (quoted from a doc page, say) and wants to know
    /// whether it is still a real UI name, not which key produces it.
    pub fn contains_value(&self, value: &str) -> bool {
        self.strings.values().any(|&v| v == value)
    }
}

fn en_strings() -> HashMap<Key, &'static str> {
    let mut m = HashMap::new();
    // Navigation
    m.insert("nav.dashboard", "Dashboard");
    m.insert("nav.history", "History");
    m.insert("nav.settings", "Settings");
    // List formatting (Task 145 §4): the separator a displayed list of
    // items joins with — never a literal written at the call site.
    m.insert("plain.list_separator", ", ");
    // Dashboard header
    m.insert("dashboard.search_placeholder", "Search projects…");
    m.insert("dashboard.no_workspace", "No workspace");
    m.insert("dashboard.grouping", "Group");
    m.insert("dashboard.grouping.attention", "Needs help");
    m.insert("dashboard.grouping.project_group", "Project group");
    m.insert("dashboard.grouping.none", "None");
    m.insert("dashboard.sorting", "Sort");
    m.insert("dashboard.sorting.recommended", "Needs help first");
    m.insert("dashboard.sorting.name", "Name A-Z");
    // RFC-073 D2: Group and Sort move into one "Arrange" menu.
    m.insert("dashboard.arrange", "Arrange");
    m.insert("dashboard.clear_filters", "Clear filters");
    m.insert("dashboard.all_projects", "All projects");
    m.insert("dashboard.work_area_unknown", "Work area unavailable");
    // RFC-073 Amendment A6 §2: a project whose HEAD names a branch with no
    // commits yet — shown as "<branch> · No commits yet", never beside
    // `dashboard.work_area_unknown`, which is reserved for a HEAD that is
    // genuinely unreadable.
    m.insert("dashboard.no_commits_yet", "No commits yet");
    m.insert("dashboard.resolve", "Resolve");
    // RFC-071 Amendment A7: gone — a dashboard preference's failed save now
    // shows `settings.save_error` instead, through the same `persist_config`
    // every setting-changing path uses (`app/misc.rs`).
    m.insert("dashboard.cause.missing_path", "Project folder is missing");
    m.insert("dashboard.cause.conflict", "Needs a choice");
    m.insert("dashboard.cause.ready_to_finish", "Ready to finish");
    m.insert(
        "dashboard.cause.conflict_detection_unavailable",
        "Resolution status is unavailable",
    );
    m.insert(
        "dashboard.cause.read_unavailable",
        "Project status is unavailable",
    );
    m.insert(
        "dashboard.cause.detached_context",
        "Work area is not attached",
    );
    // RFC-073 A8 handoff D21: the Loading group's own row text — not a
    // "cause" (it names no problem), so this key lives beside the tier
    // text, not in the `dashboard.cause.*` family.
    m.insert("dashboard.loading_row", "Status not loaded yet");
    m.insert("dashboard.progress.uncommitted", "Changed files");
    m.insert("dashboard.progress.untracked", "New files");
    m.insert("dashboard.progress.ahead", "Local commits");
    m.insert("dashboard.progress.behind", "Updates available");
    // Add-project dialog
    m.insert("dialog.add_project.name_hint", "My Service");
    m.insert(
        "dialog.add_project.error_empty",
        "Name and path are required.",
    );
    // Status labels
    m.insert("status.unknown", "Unknown");
    m.insert("status.refreshing", "Refreshing…");
    // Filter chip labels
    m.insert("filter.all_set", "All set");
    m.insert("filter.behind", "Updates available");
    m.insert("filter.ahead", "Local commits");
    m.insert("filter.dirty", "Uncommitted changes");
    m.insert("filter.needs_help", "Needs help");
    // Group labels
    m.insert("group.ungrouped", "(Ungrouped)");
    // Actions
    m.insert("action.cancel", "Cancel");
    m.insert("action.close", "Close");
    m.insert("plain.activity.details", "Details");
    // RFC-073 A8 handoff §1 D19: a per-project operation result is always
    // Done/Failed/Skipped, "everywhere it appears" — this activity strip's
    // own words included.
    m.insert("plain.activity.succeeded", "done");
    m.insert("plain.activity.failed", "failed");
    // Task 144 §3: whole `{n} <word>` templates for the activity strip's
    // own count segments — joining the bare words above with a raw `{n}`
    // left the Japanese segment with no counter at all.
    m.insert("plain.activity.succeeded_count", "{n} done");
    m.insert("plain.activity.failed_count", "{n} failed");
    m.insert("plain.activity.skipped_count", "{n} skipped");
    m.insert(
        "plain.activity.retry_failed_fetches",
        "Retry failed update checks",
    );
    m.insert("plain.activity.review_retry", "Review retry");
    m.insert(
        "plain.activity.busy",
        "Wait for the current operation to finish.",
    );
    m.insert(
        "plain.activity.none_available",
        "These projects are no longer available in this workspace.",
    );
    m.insert(
        "plain.activity.retrying_fetch",
        "Retrying failed update checks",
    );
    m.insert(
        "plain.activity.retry_context_again",
        "Open Change work area again.",
    );
    m.insert(
        "plain.activity.retry_freeze_again",
        "Validate the release point again.",
    );
    m.insert(
        "plain.activity.retry_refresh_again",
        "Use Refresh to try again.",
    );
    m.insert(
        "plain.activity.log_save_failed",
        "The result is visible, but History could not be saved.",
    );
    m.insert(
        "plain.activity.excluded_workspace",
        "Not in the active workspace",
    );
    m.insert(
        "plain.activity.excluded_missing",
        "Project folder is missing",
    );
    m.insert(
        "plain.activity.excluded_unsupported",
        "Not a supported repository",
    );
    m.insert("plain.activity.excluded_status", "Status is unavailable");
    m.insert("plain.activity.kind_refresh", "Refresh");
    m.insert("plain.activity.kind_fetch", "Check for updates");
    m.insert("plain.activity.kind_smart_pull", "Get latest");
    m.insert("plain.activity.kind_context_switch", "Change work area");
    m.insert("plain.activity.kind_freeze_rollback", "Undo release point");
    m.insert(
        "plain.activity.retry_preparing",
        "Refreshing project status for retry...",
    );
    m.insert(
        "plain.activity.retry_prepare_failed",
        "Could not refresh project status.",
    );
    // RFC-042 D4/R7: these three never called `t()` at all before this RFC
    // — moved into the catalog under `plain.activity.*` for consistency
    // with the other status-bar completion messages already here, matching
    // `plain.activity.kind_fetch` = "Check for updates" already using plain
    // wording for this same operation rather than "Fetch" (`FORBIDDEN_EN`).
    // A fourth key lived here too, `plain.activity.copy_command_sent` —
    // removed by RFC-045 R5 as orphaned: present in both catalogs with zero
    // code referents, left from a copy-command feature that never landed.
    // (This RFC's own D3 considered shipping one; it chose not to — see the
    // Handoff 064 review request.)
    m.insert("plain.activity.launched", "Launched:");
    // Confirm remove
    m.insert("confirm.remove_no", "Keep");

    // --- Plain-language layer (UX review) -----------------------------------
    // First-level wording for non-technical users. Expert terms (Fetch, Pull,
    // Tag, Conflict, …) remain available inside "Show details" via the keys
    // above, but the primary interface uses goal-oriented language.
    // RFC-073 A8 handoff D21: first in the list, a calm group for a
    // project not yet read — not a problem, so not under "Needs help".
    m.insert("tier.loading", "Loading");
    m.insert("tier.needs_attention", "Needs help");
    m.insert("tier.active", "In progress");
    m.insert("tier.clean", "All set");

    m.insert("plain.check_now", "Refresh");
    m.insert("plain.check_for_updates", "Check for updates");
    m.insert("plain.get_latest", "Get latest safely");
    m.insert("plain.save_release_point", "Save release point");
    m.insert("plain.change_work_area", "Change work area");
    m.insert("plain.show_details", "Show details");
    m.insert("plain.hide_details", "Hide details");
    m.insert("plain.exit_selection", "Exit selection");
    m.insert("plain.selection.enter", "Select");
    m.insert("plain.selection.select_project", "Select project");
    m.insert("plain.select_visible_projects", "Select visible projects");
    m.insert("plain.selection.none", "No projects selected");
    m.insert("plain.selection.selected_suffix", "selected");
    m.insert(
        "plain.selection.no_visible_projects",
        "No projects match this view.",
    );
    m.insert(
        "plain.selection.no_projects_registered",
        "No projects added yet.",
    );
    // RFC-073 D16 W3: shown instead of `no_visible_projects` when projects
    // exist but every one currently sits in a collapsed dashboard section.
    m.insert(
        "plain.selection.all_in_closed_groups",
        "Open a group to choose its projects.",
    );
    m.insert(
        "plain.selection.none_fetchable",
        "None of the selected projects can be checked for updates right now.",
    );
    m.insert(
        "plain.selection.choose_one_work_area",
        "Choose one project to change work area.",
    );
    // RFC-074 Amendment A1 (D6): composed as `{hidden_label}: {n}
    // {hidden_suffix}`, the same `{name}: {count}` shape
    // `plan_summary_line` already uses for the plan's own per-disposition
    // counts — the number itself is never a catalog key.
    m.insert("plain.selection.hidden_label", "Selected but not shown");
    m.insert("plain.selection.hidden_suffix", "(not included)");

    m.insert("plain.status.uncommitted_changes", "Uncommitted changes");
    m.insert("plain.status.checking", "Refreshing…");

    m.insert("plain.disabled.choose_one", "Choose at least one project.");
    m.insert("plain.disabled.no_upstream", "No shared source is set.");
    m.insert(
        "plain.error.path_missing",
        "We cannot find this project folder.",
    );

    // --- Modal flows (Phase 2-4) -------------------------------------------
    m.insert("plain.project", "Project");
    m.insert("plain.what_will_happen", "What will happen");
    m.insert("plain.waiting", "Waiting…");
    m.insert("plain.no_next_step", "No next step needed.");

    // Get latest safely (Smart Pull)
    m.insert("plain.get_latest.preparing", "Preparing a safe plan…");
    m.insert(
        "plain.get_latest.preparing_hint",
        "This usually takes a few seconds.",
    );
    m.insert(
        "plain.get_latest.review_heading",
        "Review the plan before anything changes.",
    );
    m.insert("plain.get_latest.start", "Start getting latest");
    // RFC-074 Stage 1 "Decided": replaces `plain.disabled.choose_one` for
    // this one case — projects were chosen, but every one is skipped.
    m.insert(
        "plain.get_latest.all_skipped",
        "Every project is skipped, so nothing would change.",
    );
    m.insert("plain.get_latest.working", "Getting latest…");
    // Task 144 §4 (guard finding, beyond §2's own enumeration): the fetch
    // step's own progress line joined `working` and `plain.of` — two
    // catalog strings — around two raw numbers with bare spaces. One
    // template; `plain.of` is gone (this was its only call site).
    m.insert(
        "plain.get_latest.fetch_progress",
        "{working} — {done} of {total}",
    );
    m.insert("plain.get_latest.action_get", "Get latest");
    m.insert(
        "plain.get_latest.action_check_then_get",
        "Check, then get anything new",
    );
    m.insert("plain.get_latest.action_check", "Only check for updates");
    m.insert("plain.get_latest.action_get_anyway", "Get latest anyway");
    m.insert("plain.get_latest.action_skip", "Skip");
    m.insert("plain.get_latest.check_only", "Only check for updates");
    m.insert("plain.get_latest.get_anyway", "Get anyway");
    m.insert(
        "plain.get_latest.note_uncommitted",
        "Has uncommitted changes — only checks for updates by default.",
    );
    m.insert(
        "plain.get_latest.note_save_restore",
        "Will save work, get latest, then restore.",
    );
    m.insert(
        "plain.get_latest.note_needs_choice",
        "Needs a choice — skipped until resolved.",
    );
    m.insert(
        "plain.get_latest.note_no_upstream",
        "No shared source is set.",
    );
    m.insert(
        "plain.get_latest.note_not_selected",
        "Not selected for this run.",
    );
    m.insert(
        "plain.get_latest.note_status_missing",
        "Status is not available — skipped.",
    );
    m.insert(
        "plain.get_latest.note_project_not_found",
        "Project was not found — skipped.",
    );
    // RFC-073 A8 handoff Amendment A4 §1: renamed from
    // `plain.get_latest.done_row`/`needs_help_row`/`skipped_row` — a key's
    // own name must not be able to hide its text the way `needs_help_row`
    // did (its value was already "Failed", but `smart_pull.rs`'s result-row
    // arm read `plain.needs_help` instead, showing "Needs help" where D19
    // requires "Failed"). Shared by Get latest's and Save release point's
    // result rows, not `get_latest`-specific.
    m.insert("plain.result.done", "Done");
    m.insert("plain.result.failed", "Failed");
    m.insert("plain.result.skipped", "Skipped");
    // Task 144 §3: whole result-summary templates, one per branch
    // `pull_result_view` already has, in place of `all_done_prefix`/
    // `all_done_suffix`/`done_count`/`needs_help_count`/`skipped_count` —
    // each of those three already ended in its own "." (or ja "。"), so
    // joining them with a format string that appended another one printed
    // a double period ("6 done.. 1 need help.."). "All {n} projects" also
    // needed its own singular form ("All 1 project is...").
    m.insert(
        "plain.get_latest.progress_of_total",
        "{done} of {total} done",
    );
    m.insert(
        "plain.get_latest.summary_all_done_singular",
        "All {n} project is up to date.",
    );
    m.insert(
        "plain.get_latest.summary_all_done_plural",
        "All {n} projects are up to date.",
    );
    m.insert(
        "plain.get_latest.summary_done_skipped",
        "{done} done. {skipped} skipped.",
    );
    // RFC-073 A8 handoff §1 D19: a per-project operation result is always
    // Done/Failed/Skipped — "failed" does not conjugate by count the way
    // "needs help"/"need help" did, so the two keys read identically now;
    // both stay (RFC-065 D2/R3's own singular/plural selection is
    // unaffected, and a future count-sensitive word would need it again).
    m.insert(
        "plain.get_latest.summary_done_failed_skipped_singular",
        "{done} done. {failed} failed. {skipped} skipped.",
    );
    m.insert(
        "plain.get_latest.summary_done_failed_skipped_plural",
        "{done} done. {failed} failed. {skipped} skipped.",
    );
    m.insert(
        "plain.get_latest.review_help_rows",
        "Each project marked Failed says what to do below it.",
    );

    // Save release point (Freezer / Tag)
    m.insert("plain.release.name_label", "Release name");
    m.insert("plain.release.name_hint", "v1.2.3");
    m.insert(
        "plain.release.name_invalid",
        "Use letters, numbers, dots, dashes, or underscores.",
    );
    // RFC-081 D4: the field states the first rule the name breaks —
    // `name_invalid` (above, unchanged) covers an empty name or a
    // disallowed character; these three cover Git's own further rules.
    m.insert(
        "plain.release.name_edges",
        "A name can't start with a dot or a dash, or end with a dot.",
    );
    m.insert(
        "plain.release.name_double_dot",
        "A name can't contain two dots in a row.",
    );
    m.insert(
        "plain.release.name_lock",
        "A name can't end with \".lock\".",
    );
    // Task 143 §4: the disabled "Run the ready check" button's own reason
    // while the name is empty — never a repeat of `name_invalid`'s own
    // field-level text, which already names what is wrong with a
    // non-empty name.
    m.insert("plain.release.name_required", "Enter a release name.");
    // RFC-081 Amendment A3 §3/A4 (Review 386 F3): the same button's own
    // reason once a name has been entered but breaks a rule — distinct
    // from `name_required` above, which is never shown while the field
    // holds text. The field's own error (through `NameProblem::
    // message_key`) already names which rule broke; this is the
    // button's own, shorter prompt to act on it.
    m.insert(
        "plain.release.name_fix",
        "Fix the release name you entered.",
    );
    m.insert("plain.release.note_label", "Note for later (optional)");
    m.insert("plain.release.note_hint", "");
    m.insert("plain.release.check_readiness", "Run the ready check");
    m.insert("plain.release.checking", "Running the ready check…");
    m.insert("plain.release.ready_check", "Ready check");
    m.insert("plain.release.row_ready", "Ready");
    m.insert("plain.release.fix_one", "Fix 1 item before saving.");
    m.insert("plain.release.fix_some", "Fix {n} items before saving.");
    // RFC-044 D3: absent topology data must be stated, never rendered as
    // empty — "not checked" and "checked, found nothing" read as different
    // sentences, not as the presence or absence of a list.
    m.insert(
        "plain.release.impact_unchecked",
        "Dependency impact hasn't been checked yet.",
    );
    m.insert(
        "plain.release.impact_clear",
        "No other registered project depends on the projects in this release point.",
    );
    m.insert("plain.release.impact_title", "Dependency impact");
    m.insert("plain.release.impact_depended_on_by", "Depended on by");
    m.insert("plain.release.saving", "Saving release point…");
    m.insert(
        "plain.release.saving_hint",
        "This saves atomically — either all succeed or none do.",
    );
    m.insert("plain.release.outcome_success", "Release point saved.");
    m.insert(
        "plain.release.outcome_undone",
        "We stopped and undid all changes.",
    );
    m.insert(
        "plain.release.outcome_undone_hint",
        "Nothing was saved. Fix the projects marked Failed, then try again.",
    );
    m.insert(
        "plain.release.outcome_partial",
        "The release point could not be removed from every project.",
    );
    m.insert(
        "plain.release.outcome_partial_hint",
        "Copy the command under each project it could not be removed from, and run it in a \
         terminal.",
    );
    m.insert("plain.release.outcome_nothing", "Nothing to save.");
    m.insert(
        "plain.release.share_offer",
        "Share this release point with the team?",
    );
    m.insert("plain.release.share_action", "Share release point");
    m.insert("plain.release.share_decline", "Not now");
    m.insert("plain.release.sharing", "Sharing release point…");
    // Task 144 §3: one whole template per outcome, in place of
    // `shared_status`/`share_failed_status` joined with `projects_suffix`/
    // `succeeded_suffix`/`failed_suffix` — the old join gave English
    // "project(s)." (never resolved to one or the other) and a doubled
    // space before the failure count in Japanese.
    m.insert(
        "plain.release.shared_count_singular",
        "Release point shared — {n} project.",
    );
    m.insert(
        "plain.release.shared_count_plural",
        "Release point shared — {n} projects.",
    );
    m.insert(
        "plain.release.share_failed_count",
        "Release point sharing: {done} done, {failed} failed.",
    );
    m.insert(
        "plain.release.blocker_name_used",
        "This release name is already in use. Choose another or remove the old one.",
    );
    m.insert(
        "plain.release.blocker_needs_choice",
        "Needs a choice: some files are not settled. Use Resolve on the dashboard.",
    );
    // RFC-073 A8 handoff Amendment A1 §1: the state's name, why it blocks,
    // and where to act — new key, same condition as
    // `state::dashboard::conflict_is_ready_to_finish`.
    m.insert(
        "plain.release.blocker_ready_to_finish",
        "Ready to finish: one step is left. Resolve on the dashboard shows how.",
    );
    // RFC-073 A8 handoff Amendment A1 §2: "uncommitted", not "unsaved" —
    // and Git's own wording, since the release point would not include
    // these changes (Jujutsu's own key, `blocker_uncommitted_jj`, differs:
    // its release point is a bookmark on the working-copy commit, which
    // does include them).
    m.insert(
        "plain.release.blocker_uncommitted",
        "Uncommitted changes: the release point would not include them. Commit them first.",
    );
    m.insert(
        "plain.release.blocker_uncommitted_jj",
        "Uncommitted changes: commit them first.",
    );
    m.insert(
        "plain.release.blocker_unreadable",
        "Couldn't read this project. Make sure its folder still exists.",
    );
    m.insert(
        "plain.release.note_untracked",
        "New files not in this release point:",
    );

    // Change work area (Context Switch)
    m.insert("plain.switch.search_label", "Find work area");
    m.insert("plain.switch.search_hint", "Type to filter");
    m.insert(
        "plain.switch.loading_hint",
        "Choose where this project should go.",
    );
    m.insert("plain.switch.no_project", "Choose one project first.");
    m.insert("plain.switch.no_targets", "No work areas found.");
    m.insert("plain.switch.reason_current", "Already current.");
    m.insert(
        "plain.switch.reason_unavailable",
        "This project cannot be checked right now.",
    );
    m.insert(
        "plain.switch.reason_conflict",
        "Finish resolving before changing work area.",
    );
    m.insert(
        "plain.switch.reason_dirty",
        "Commit or clear uncommitted changes first.",
    );
    m.insert("plain.switch.kind_local", "Local work area");
    m.insert("plain.switch.kind_shared", "From shared source");
    m.insert("plain.switch.kind_saved_name", "Saved name");
    m.insert("plain.switch.kind_change", "Change");
    m.insert(
        "plain.switch.dirty_hint",
        "This project has uncommitted changes. Review them before changing work area.",
    );
    m.insert("plain.switch.working", "Changing work area…");
    m.insert("plain.switch.done_title", "Work area changed.");
    m.insert(
        "plain.switch.failed_title",
        "We could not change the work area.",
    );
    m.insert(
        "plain.switch.failed_hint",
        "Show details for the exact reason and suggested steps.",
    );

    // RFC-081 D1/D2/D5/D9: a failed project's own step, one sentence per
    // `RecoverySituation` variant (`message_key()` names these keys
    // exactly) — the only text ever drawn for a step; `RecoveryHint::
    // situation` (English, developer-written) is for Copy log only and
    // is never drawn on screen (D5's own test: "no `situation` string
    // is drawn").
    m.insert(
        "plain.recovery.work_not_restored",
        "Your saved work could not be restored after getting the latest, because the latest \
         changed the same places. Press Resolve on this project and choose what to keep in each \
         file. Git also keeps a copy of your work, so nothing is lost.",
    );
    m.insert(
        "plain.recovery.choice_needed_after_update",
        "Some files in this project need your choice after getting the latest. Press Resolve on \
         this project and choose in each one.",
    );
    m.insert(
        "plain.recovery.work_not_found",
        "Got the latest, but knotra did not restore your saved work, because it is no longer \
         where knotra saved it. Run the command below to list the copies of work that Git keeps.",
    );
    m.insert(
        "plain.recovery.history_split",
        "This project and the shared source both have new commits, so knotra left the project \
         unchanged. Combine them in your usual Git tool, then try Get latest safely again.",
    );
    m.insert(
        "plain.recovery.get_latest_failed",
        "Could not get the latest for this project. The reason is in the details.",
    );
    m.insert(
        "plain.recovery.release_point_not_saved",
        "Could not save the release point in this project. The reason is in the details.",
    );
    m.insert(
        "plain.recovery.fetch_failed",
        "Could not check the shared source for updates. Check your network connection and your \
         access to the shared source, then try Get latest safely again.",
    );
    m.insert(
        "plain.recovery.switch_blocked_by_changes",
        "The work area was not changed, because this project now has uncommitted changes. \
         Commit or clear them, then try again.",
    );
    m.insert(
        "plain.recovery.switch_failed",
        "Could not change the work area to \"{target}\". The reason is in the details.",
    );
    m.insert(
        "plain.recovery.release_point_not_removed",
        "This release point could not be removed from this project. Run the command below to \
         remove it.",
    );

    // Conflict resolve panel
    m.insert("plain.resolve.title", "Resolve");
    m.insert(
        "plain.resolve.instruction",
        "Open each file, choose the final version, then mark it done.",
    );
    m.insert("plain.resolve.open_editor", "Open in editor");
    m.insert("plain.resolve.open_merge_tool", "Open in comparison tool");
    m.insert("plain.resolve.mark_done", "Mark done");
    m.insert("plain.resolve.jj_finish_hint", "Finish with:");
    m.insert("plain.resolve.stop_attempt", "Stop resolving");
    m.insert(
        "plain.resolve.stop_multiple_in_progress",
        "More than one Git operation is in progress. Stop them in your own Git tool.",
    );
    m.insert(
        "plain.resolve.stop_nothing_in_progress",
        "Nothing is in progress to stop.",
    );
    m.insert(
        "plain.resolve.stop_steps_committed",
        "Some steps are already committed, so knotra cannot undo this safely. Finish or stop it in your own Git tool.",
    );
    m.insert(
        "plain.resolve.finish_or_stop_multiple_in_progress",
        "More than one Git operation is in progress. Finish or stop them in your own Git tool.",
    );
    m.insert(
        "plain.resolve.ready_to_finish",
        "Every file is marked done. To finish, run this in your Git tool:",
    );
    m.insert("plain.resolve.copy_command", "Copy");
    m.insert("plain.resolve.copied", "Copied.");
    m.insert(
        "plain.resolve.stopped.merge",
        "Stopped. The project is back where it was before the merge.",
    );
    m.insert(
        "plain.resolve.stopped.cherry_pick",
        "Stopped. The project is back where it was before the cherry-pick.",
    );
    m.insert(
        "plain.resolve.stopped.revert",
        "Stopped. The project is back where it was before the revert.",
    );
    m.insert(
        "plain.resolve.stopped.rebase",
        "Stopped. The project is back where it was before the rebase.",
    );
    m.insert(
        "plain.resolve.stopped.am",
        "Stopped. The project is back where it was before the patches were applied.",
    );
    m.insert("plain.resolve.stop_confirm_title", "Stop resolving?");
    m.insert(
        "plain.resolve.stop_confirm_body",
        "Your edits to these files will be lost, and the project will go back to how it was before.",
    );
    m.insert("plain.resolve.stop_confirm_keep", "Keep resolving");
    m.insert("plain.resolve.stop_confirm_stop", "Stop and discard edits");
    m.insert("plain.resolve.loading", "Reading files…");
    m.insert("plain.resolve.marking", "Marking file done…");
    m.insert("plain.resolve.stopping", "Stopping…");
    m.insert(
        "plain.resolve.working_hint",
        "This usually takes a few seconds.",
    );
    m.insert("plain.resolve.failed", "We could not finish that action.");
    m.insert("plain.resolve.no_files", "No files need your choice now.");
    m.insert(
        "plain.resolve.unsupported",
        "This action is available for Git projects only.",
    );
    m.insert(
        "plain.resolve.stop_unavailable",
        "This cannot be stopped here.",
    );
    m.insert(
        "plain.resolve.editor_not_configured",
        "Choose an editor in Settings first.",
    );
    m.insert(
        "plain.resolve.merge_tool_not_configured",
        "Choose a comparison tool in Settings first.",
    );
    m.insert(
        "plain.resolve.file_outside_project",
        "This file is outside the project folder.",
    );
    m.insert("plain.resolve.file_missing", "We cannot find this file.");

    // Generate notes (Changelog)
    m.insert("plain.changelog.title", "Generate notes");
    m.insert("plain.changelog.since_label", "Since");
    m.insert("plain.changelog.since_hint", "v1.2.0");
    m.insert("plain.changelog.generate", "Generate notes");
    m.insert(
        "plain.changelog.reason_empty",
        "Enter a starting point (e.g. the previous release name).",
    );
    m.insert("plain.changelog.collecting", "Collecting notes…");
    m.insert("plain.changelog.copy", "Copy to clipboard");
    m.insert("plain.changelog.projects_label", "Projects");
    m.insert("plain.changelog.no_projects", "No projects available.");
    // Task 144 §3: whole `{n} ...` templates — bare nouns joined with a raw
    // count ("3 commits · 1 projects with notes") needed English singular
    // forms the old bare words could not provide, and the first two words
    // on their own ("commits", "projects with notes") are not sentences.
    // No singular form: "commit" (unlike "commits") is first-level
    // developer jargon the catalog's own `first_level_wording_has_no_
    // developer_jargon` test forbids outright, so this segment keeps its
    // pre-existing single invariant form rather than introducing it —
    // choosing different wording here is the owner's call (Review 347 §4
    // decision 2's vocabulary table), not this task's to make.
    m.insert("plain.changelog.summary_commits", "{n} commits");
    m.insert(
        "plain.changelog.summary_with_notes_singular",
        "{n} project with notes",
    );
    m.insert(
        "plain.changelog.summary_with_notes_plural",
        "{n} projects with notes",
    );
    m.insert("plain.changelog.summary_no_changes", "{n} with no changes");
    m.insert("plain.changelog.summary_failed", "{n} could not be checked");
    m.insert("plain.changelog.ready", "Notes are ready.");
    m.insert("plain.changelog.no_changes_found", "No changes found.");
    m.insert(
        "plain.changelog.some_failed",
        "Some projects could not be checked.",
    );
    m.insert(
        "plain.changelog.all_failed",
        "No projects could be checked.",
    );
    m.insert("plain.changelog.no_change_projects", "No changes:");
    m.insert(
        "plain.changelog.project_failed",
        "This project could not be checked.",
    );
    // Task 144 §3: one whole template, with a `{n}` placeholder, in place
    // of `copied_prefix`/`copied_suffix` — the two read as one broken
    // sentence when joined ("Copied notes {n} characters to the
    // clipboard."), missing a word between the count and what it counts.
    m.insert(
        "plain.changelog.copied",
        "Copied {n} characters of notes to the clipboard.",
    );

    // --- Phase 5: guided setup, empty states, undo -------------------------
    m.insert("plain.add_project.title", "Add project folder");
    m.insert("plain.add_project.step1_of2", "Step 1 of 2");
    m.insert("plain.add_project.step2_of2", "Step 2 of 2");
    m.insert(
        "plain.add_project.step1_instruction",
        "Choose the folder that contains your project.",
    );
    m.insert(
        "plain.add_project.step2_instruction",
        "Give this project a name.",
    );
    m.insert("plain.add_project.folder_label", "Project folder");
    m.insert(
        "plain.add_project.folder_hint",
        "/home/user/repos/my-project",
    );
    m.insert("plain.add_project.folder_chosen", "Chosen folder");
    m.insert("plain.add_project.browse", "Choose folder");
    m.insert("plain.add_project.next", "Next");
    m.insert("plain.add_project.back", "Back");
    m.insert("plain.add_project.add", "Add project");
    m.insert("plain.add_project.name_label", "Project name");
    m.insert(
        "plain.add_project.error_no_folder",
        "Choose a project folder first.",
    );
    m.insert(
        "plain.add_project.reason_no_folder",
        "Choose a folder to continue.",
    );
    m.insert(
        "plain.add_project.reason_no_name",
        "Enter a project name to continue.",
    );
    m.insert("plain.add_project.picker_title", "Select project folder");
    // RFC-076 stage 2 — the search, for a chosen folder that is not a
    // project itself. Each `{n}` is replaced with the real count,
    // formatted with a thousands separator where it is large (the
    // search's own folder limit); never typed into the catalog itself.
    m.insert(
        "plain.add_project.search.not_a_project",
        "This folder is not a project. Looking inside it…",
    );
    m.insert("plain.add_project.search.progress", "Projects found: {n}");
    m.insert("plain.add_project.search.stop", "Stop");
    m.insert("plain.add_project.search.title", "Projects in this folder");
    m.insert(
        "plain.add_project.search.reassurance",
        "knotra only records where these folders are. Nothing inside them changes.",
    );
    m.insert("plain.add_project.search.add", "Add projects ({n})");
    m.insert("plain.add_project.search.already_added", "Already added");
    // English singular: "Couldn't read: 1 folder", but "2 folders" — the
    // only one of these texts whose noun follows the number.
    m.insert(
        "plain.add_project.search.unreadable_singular",
        "Couldn't read: {n} folder",
    );
    m.insert(
        "plain.add_project.search.unreadable_plural",
        "Couldn't read: {n} folders",
    );
    m.insert(
        "plain.add_project.search.stopped_user",
        "Stopped. Showing what was found so far.",
    );
    m.insert(
        "plain.add_project.search.stopped_limit",
        "Stopped after {n} folders. Choose a smaller folder to search all of it.",
    );
    m.insert(
        "plain.add_project.search.nothing_found",
        "No projects found in this folder.",
    );
    m.insert(
        "plain.add_project.search.all_added",
        "Every project here is already in this workspace. Choose Back to pick another folder.",
    );
    m.insert("plain.add_project.search.all", "All");
    m.insert(
        "plain.add_project.name.already_in_workspace",
        "This folder is already in this workspace.",
    );
    m.insert("plain.empty.welcome_title", "Welcome to knotra");
    m.insert(
        "plain.empty.welcome_body",
        "Add your first project folder. knotra will read it and show what needs your attention.",
    );
    m.insert("plain.empty.add_first", "Add project folder");
    m.insert(
        "plain.empty.no_match",
        "No projects match the current filter.",
    );
    // Task 144 §3: one whole template with `{name}` — the old prefix,
    // joined with the raw project name and a literal ".", put an ASCII
    // "." after a Japanese name in the ja catalog's own assembly.
    m.insert("plain.undo.removed", "Removed from the list: {name}.");
    m.insert("plain.undo.undo", "Undo");
    m.insert("plain.undo.dismiss", "Dismiss");
    // RFC-076 stage 3 §1: composed via `add_project_modal::compose_count`,
    // exact for 1, 2 and 12 — no English singular split needed here.
    m.insert("plain.undo.added_count", "Projects added: {n}");

    // --- Phase 6: accessibility + pre-existing catalog gaps ----------------
    // Workspace tab toolbar
    m.insert("plain.add_workspace", "New workspace");
    m.insert("workspace.rename.short", "Rename");
    m.insert("workspace.delete.short", "Remove");
    m.insert("workspace.create.title", "Create workspace");
    m.insert("workspace.create.confirm", "Create workspace");
    m.insert("workspace.rename.title", "Rename workspace");
    m.insert("workspace.rename.confirm", "Rename workspace");
    m.insert("workspace.name_label", "Name");
    m.insert("workspace.name_hint", "Work projects");
    m.insert("workspace.delete.title", "Remove workspace?");
    // Task 144 §3: one whole template with `{name}` — the old
    // prefix/suffix pair, joined around a quoted name and a literal
    // ". ", put a stray period right after the closing quote: 'This
    // removes "X". from knotra.'
    m.insert(
        "workspace.delete.body",
        "This removes \"{name}\" from knotra. Project folders on this computer stay where they are.",
    );
    m.insert(
        "workspace.delete.project_count_singular",
        "{n} project in this workspace",
    );
    m.insert(
        "workspace.delete.project_count_plural",
        "{n} projects in this workspace",
    );
    m.insert("workspace.delete.confirm", "Remove workspace");
    m.insert(
        "workspace.delete.disabled_last",
        "Keep at least one workspace.",
    );
    m.insert("workspace.error.empty_name", "Enter a workspace name.");
    m.insert(
        "workspace.error.duplicate_name",
        "That workspace already exists.",
    );
    m.insert(
        "workspace.error.save_failed",
        "We could not save this workspace.",
    );
    m.insert(
        "workspace.error.delete_failed",
        "We could not remove this workspace.",
    );
    // Confirm remove dialog
    m.insert("plain.remove.title", "Remove this project?");
    m.insert(
        "plain.remove.body",
        "This only removes it from knotra. Your project folder stays on this computer.",
    );
    m.insert("plain.remove.confirm", "Remove from list");
    // Command palette
    m.insert("palette.title", "Command palette");
    m.insert(
        "palette.search_placeholder",
        "Search actions, projects, and workspaces",
    );
    m.insert("palette.no_matches", "No matching actions.");
    m.insert("palette.kind.project", "Project");
    m.insert("palette.kind.workspace", "Workspace");
    m.insert("palette.action.check_all", "Check all projects for updates");
    m.insert(
        "palette.action.changelog_selected",
        "Generate notes for selected",
    );
    m.insert("palette.action.add_project", "Add project folder");
    m.insert("palette.action.remove_project", "Remove selected project");
    m.insert("palette.action.workspace_create", "Create new workspace");
    m.insert("palette.action.workspace_next", "Switch to next workspace");
    m.insert("palette.action.clear_selection", "Clear selection");
    m.insert("palette.action.open_settings", "Open settings");
    m.insert("palette.action.open_history", "Open history");
    m.insert("palette.action.refresh", "Refresh all projects");
    m.insert("palette.action.shortcuts", "Show keyboard shortcuts");
    m.insert("palette.disabled.no_workspace", "Open a workspace first.");
    m.insert(
        "palette.disabled.no_fetchable_projects",
        "No projects can be checked for updates right now.",
    );
    m.insert(
        "palette.disabled.only_one_workspace",
        "There is no other workspace to switch to.",
    );
    m.insert(
        "palette.disabled.no_selection_to_clear",
        "There is no selection to clear.",
    );
    m.insert(
        "palette.disabled.choose_one_to_remove",
        "Choose one project to remove.",
    );
    m.insert("palette.disabled.already_open", "Already open.");
    m.insert(
        "palette.disabled.unavailable",
        "That action is not available.",
    );
    // History screen
    m.insert("history.title", "History");
    m.insert("history.search_hint", "Search history…");
    m.insert("history.empty", "No operations recorded yet.");
    m.insert("history.no_match", "No entries match the search.");
    // RFC-047 D2/D3: distinct from both of the above — entries exist and
    // could not be read (a count follows this label), or the directory
    // itself could not be read. Neither implies the user caused it.
    m.insert(
        "history.unreadable_count",
        "History entries that could not be read: {n}",
    );
    m.insert(
        "history.directory_unreadable",
        "The history folder could not be read.",
    );
    m.insert("history.copy_log", "Copy log");
    // Task 103.
    m.insert("history.removed_project", "Removed project");
    m.insert("history.commands_header", "Commands");
    m.insert("history.rollback_note", "Rolled back");
    // Task 144 §3: whole per-outcome sentences for `view_log_detail`'s own
    // body line, in place of `rollback_note` joined with the bare
    // `plain.activity.succeeded`/`failed` words — the join read as two
    // mashed-together predicates ("Rolled back  succeeded"), not a
    // sentence. `rollback_note` above stays: `summarise_status`'s status
    // chip still reuses its short "Rolled back" label, unchanged.
    m.insert("history.rollback_succeeded", "Rollback succeeded.");
    m.insert("history.rollback_failed", "Rollback failed.");
    // RFC-038 Stage 4 §1b: "{n} project(s)" was hardcoded, and "(s)" reads
    // awkwardly in English and is meaningless in Japanese (no plural forms).
    // A "label: count" phrasing sidesteps pluralisation entirely rather
    // than needing a singular/plural key pair — correct at every count in
    // both languages without any count-based branching in the view.
    m.insert("history.project_count_label", "Projects:");
    // History row status labels (RFC-038 Stage 1) — glyph-free; the glyph
    // is composed in view/history.rs, not stored here (see StatusSummary).
    m.insert("history.status_rollback_failed", "Rollback failed");
    m.insert("history.status_success", "Done");
    m.insert("history.status_partial", "Some failed");
    m.insert("history.status_skipped", "Skipped");
    m.insert("history.status_failed", "Failed");
    // Settings screen
    m.insert("settings.title", "Settings");
    m.insert("settings.section.display", "Display");
    m.insert("settings.section.refresh", "Refresh");
    m.insert("settings.section.tools", "External tools");
    // RFC-073 D4: workspace creation/rename/removal move here from the
    // header switcher's menu.
    m.insert("settings.section.workspaces", "Workspaces");
    // RFC-073 D11.
    m.insert("settings.section.advanced", "Advanced");
    m.insert("settings.locale_label", "Language");
    m.insert("settings.theme_label", "Theme");
    m.insert("settings.theme_dark", "Dark");
    m.insert("settings.theme_light", "Light");
    // RFC-070 D5.
    m.insert("settings.theme_high_contrast_light", "High contrast light");
    m.insert("settings.theme_high_contrast_dark", "High contrast dark");
    // RFC-071 D12.
    m.insert("settings.zoom_label", "Zoom");
    m.insert(
        "settings.zoom_help",
        "Makes everything in knotra larger or smaller, text included.",
    );
    // RFC-073 D12: replaces `settings.refresh_interval_label` — a select
    // now ("Off"/"Every 30 seconds"/…, D16), not a typed number with a
    // "(0 = manual)" clarification baked into the label; "Off" says that
    // directly.
    m.insert("settings.refresh_auto_label", "Refresh automatically");
    m.insert("settings.choice.off", "Off");
    m.insert("settings.choice.every_30s", "Every 30 seconds");
    m.insert("settings.choice.every_1m", "Every minute");
    m.insert("settings.choice.every_5m", "Every 5 minutes");
    m.insert("settings.choice.every_15m", "Every 15 minutes");
    m.insert("settings.unit_seconds", "seconds");
    // RFC-073 D12 (D16): "Max concurrent reads" → "Simultaneous reads" —
    // plainer, and no longer paired with the typed-number label it used to
    // explain.
    m.insert("settings.max_concurrent_label", "Simultaneous reads");
    m.insert("settings.editor_label", "External editor path");
    m.insert("settings.editor_hint", "/usr/bin/nvim (optional)");
    m.insert("settings.merge_tool_label", "Comparison tool path");
    m.insert("settings.merge_tool_hint", "/usr/bin/meld (optional)");
    // RFC-073 D12 (D16): "Max operation log entries" → "Operation log
    // size" → "History size" (D20, Amendment A3 §1: "operation log" is not
    // one of D19's/D20's names).
    m.insert("settings.max_logs_label", "History size");
    // RFC-071 Amendment A7: `settings.save`/`settings.saved_ok` are gone —
    // there is no "Save settings" button or success flash any more, every
    // setting is saved when it changes (`app/misc.rs`'s `persist_config`).
    // The failure message stays; it is the one case a save is still shown.
    m.insert("settings.save_error", "Could not save settings:");
    // File-system monitoring, now a plain checkbox under Advanced, with no
    // subheading of its own (RFC-073 handoff Amendment A5 §5; the owner's
    // approved text, Review 274 §4, gathered in Review 283 §3 rows 2–3).
    m.insert(
        "settings.fs_watch_enable_label",
        "Refresh when files change (experimental)",
    );
    m.insert(
        "settings.fs_watch_hint",
        "knotra refreshes a project soon after its files change, instead of waiting for the next automatic refresh.",
    );
    // RFC-038 Stage 3: trimmed "(seconds)" — same reason as the refresh
    // interval label above.
    m.insert(
        "settings.fs_watch_interval_label",
        "Change detection interval",
    );
    // External tool launch (RFC-042 D1/R1) — `tool.*` is a new namespace:
    // these call sites (app/misc.rs's handle_launch) already used this
    // prefix before this RFC, referencing keys that were simply never
    // added. Kept as its own namespace rather than folded into
    // `settings.*` — `handle_launch` is a `LaunchMessage` handler, not a
    // Settings-panel one, and the call sites already named it this way.
    m.insert("tool.not_configured", "Choose a tool in Settings first.");
    m.insert("tool.launch_failed", "Could not launch");
    // RFC-048 D1: the project detail panel — the expert surface RFC-021's
    // plain-language layer defers *to*. `detail.*` is deliberately not a
    // first-level prefix, so `first_level_wording_has_no_developer_jargon`
    // does not apply here. RFC-073 D15 ("the detail panel speaks knotra's
    // words, not Git's") supersedes the original rule this comment once
    // stated (English unchanged, translation only) — D16's table re-words
    // `label_vcs`/`label_remote`/`label_branch`/`label_ahead`/
    // `label_behind`/`label_dirty`/`label_untracked`/`label_conflict` in
    // English too, matching the dashboard's own words.
    m.insert("detail.section_identity", "Identity");
    m.insert("detail.section_status", "Status");
    m.insert("detail.section_recent_operations", "Recent operations");
    m.insert("detail.section_actions", "Actions");
    m.insert("detail.label_vcs", "Kind:");
    m.insert("detail.label_path", "Path:");
    m.insert("detail.label_remote", "Shared source:");
    m.insert("detail.label_branch", "Work area:");
    m.insert("detail.label_ahead", "Local commits:");
    m.insert("detail.label_behind", "Updates available:");
    m.insert("detail.label_dirty", "Changed files:");
    m.insert("detail.label_untracked", "New files:");
    m.insert("detail.label_conflict", "Needs a choice:");
    // RFC-073 A8 handoff §1: a row whose label is the state's name, like
    // every other row — a ready-to-finish project is not a conflict.
    m.insert("detail.label_conflict_ready_to_finish", "Ready to finish:");
    m.insert("detail.conflict_yes", "Yes");
    m.insert("detail.conflict_unknown", "Unknown");
    m.insert("detail.conflict_no", "No");
    m.insert("detail.loading", "Loading…");
    m.insert("detail.none", "None");
    m.insert("detail.refresh", "Refresh");
    m.insert("detail.fetch", "Check for updates");
    m.insert("detail.remove_from_workspace", "Remove from workspace");
    // RFC-039 D3/D5: the "Recent commits" section — three distinct
    // sentences for loading / no-commits-yet / could-not-be-read, none of
    // them an empty section (RFC-044 D3). `commits_error` is a prefix; the
    // VCS layer's own error string is appended at the call site, not
    // discarded (§5).
    m.insert("detail.section_recent_commits", "Recent commits");
    m.insert("detail.commits_loading", "Loading commits…");
    m.insert("detail.commits_empty", "No commits yet.");
    m.insert("detail.commits_error", "Could not read commits:");
    // RFC-066 D7: the keyboard-shortcuts cheat sheet's table became the
    // RFC's own nine rows, each with a "Where" and an "Action" catalog
    // key — `keys` (`Esc`, `Ctrl` …) stays a literal, since those are
    // hardware legends, the same on a Japanese keyboard, and translating
    // them would break the correspondence between the overlay and the key
    // being hunted for. The column header "Context" became "Where" (the
    // RFC's own wording), so the key is renamed with it, not just its
    // value, to avoid a header-key name that no longer matches what it
    // holds.
    m.insert("shortcut.overlay_title", "Keyboard shortcuts");
    // Task 144 §3: the one connector word a `Binding.keys` template may
    // carry (`"/ {or} Ctrl+/"`) — everything else in `keys` is a hardware
    // legend (D1 above `BINDINGS`), but "or" names no key and was hard-coded
    // English even in the Japanese overlay.
    m.insert("shortcut.or", "or");
    m.insert("shortcut.column_keys", "Keys");
    m.insert("shortcut.column_where", "Where");
    m.insert("shortcut.column_action", "Action");
    m.insert("shortcut.where_everywhere", "Everywhere");
    // RFC-075 stage 3 §6: replaces `shortcut.where_window`, unused once the
    // arrow row below moves to it.
    m.insert("shortcut.where_list", "In a list");
    m.insert("shortcut.ctx_dashboard", "Dashboard");
    m.insert("shortcut.where_main_screens", "Main screens");
    m.insert(
        "shortcut.action_focus_move",
        "Move to the next or previous control",
    );
    m.insert("shortcut.action_press", "Press the highlighted control");
    // RFC-075 stage 3 §6: the arrow row's own new action text, owner-
    // approved (Review 301 §4).
    m.insert(
        "shortcut.action_move_in_list",
        "Move to the next or previous item",
    );
    m.insert(
        "shortcut.action_close_or_clear",
        "Close the open window, or clear the selection",
    );
    m.insert(
        "shortcut.action_move_between_projects",
        "Move between projects",
    );
    m.insert("shortcut.action_go_to_search", "Go to the search field");
    m.insert("shortcut.action_check_now", "Refresh");
    m.insert("shortcut.action_change_work_area", "Change work area");
    m.insert("shortcut.action_save_release_point", "Save release point");
    // RFC-071 D12.
    m.insert("shortcut.action_zoom_in", "Zoom in");
    m.insert("shortcut.action_zoom_out", "Zoom out");
    m.insert("shortcut.action_zoom_reset", "Reset zoom");
    // RFC-079 D3: the startup banner's own catalog sentences.
    m.insert(
        "startup.settings_partly_unread",
        "knotra could not use some values in its settings file, so these use their defaults: {names}.",
    );
    m.insert(
        "startup.settings_unreadable",
        "knotra could not read its settings file, so it is using the default settings for now. Your file has not been changed.",
    );
    m.insert(
        "startup.settings_session_only",
        "Settings you change now last until knotra closes.",
    );
    m.insert(
        "startup.settings_kept",
        "Your earlier file was kept as {path}.",
    );
    m.insert("startup.read_again", "Read again");
    m.insert("startup.use_defaults", "Use default settings");
    m.insert("startup.internal_value", "an internal value");
    m.insert(
        "startup.workspace_unreadable",
        "knotra could not read some workspace files ({n}). They are left as they are; see the details.",
    );
    m.insert(
        "startup.folders_unresolved",
        "knotra could not find its usual folders, so it is keeping its data in {path}.",
    );
    m
}

fn ja_strings() -> HashMap<Key, &'static str> {
    let mut m = HashMap::new();
    // Navigation
    m.insert("nav.dashboard", "ダッシュボード");
    m.insert("nav.history", "履歴");
    m.insert("nav.settings", "設定");
    // List formatting (Task 145 §4): the separator a displayed list of
    // items joins with — never a literal written at the call site.
    m.insert("plain.list_separator", "、");
    // Dashboard header
    m.insert("dashboard.search_placeholder", "プロジェクトを検索…");
    m.insert("dashboard.no_workspace", "ワークスペースなし");
    m.insert("dashboard.grouping", "グループ");
    m.insert("dashboard.grouping.attention", "対応状況");
    m.insert("dashboard.grouping.project_group", "プロジェクトグループ");
    m.insert("dashboard.grouping.none", "なし");
    m.insert("dashboard.sorting", "並び順");
    m.insert("dashboard.sorting.recommended", "おすすめ");
    m.insert("dashboard.sorting.name", "名前");
    // RFC-073 D2: Group and Sort move into one "Arrange" menu.
    m.insert("dashboard.arrange", "並べ方");
    m.insert("dashboard.clear_filters", "絞り込みを解除");
    m.insert("dashboard.all_projects", "すべてのプロジェクト");
    m.insert("dashboard.work_area_unknown", "作業エリアを確認できません");
    m.insert("dashboard.no_commits_yet", "まだコミットがありません");
    m.insert("dashboard.resolve", "解決");
    m.insert(
        "dashboard.cause.missing_path",
        "プロジェクトのフォルダーが見つかりません",
    );
    m.insert("dashboard.cause.conflict", "選択が必要");
    m.insert("dashboard.cause.ready_to_finish", "完了待ち");
    m.insert(
        "dashboard.cause.conflict_detection_unavailable",
        "解決状況を確認できません",
    );
    m.insert(
        "dashboard.cause.read_unavailable",
        "プロジェクトの状態を確認できません",
    );
    m.insert(
        "dashboard.cause.detached_context",
        "作業エリアが接続されていません",
    );
    m.insert("dashboard.loading_row", "状態を読み込み中です");
    m.insert("dashboard.progress.uncommitted", "変更したファイル");
    m.insert("dashboard.progress.untracked", "新しいファイル");
    m.insert("dashboard.progress.ahead", "ローカルのコミット");
    m.insert("dashboard.progress.behind", "更新あり");
    // Add-project dialog
    m.insert("dialog.add_project.name_hint", "My Service");
    m.insert("dialog.add_project.error_empty", "名前とパスは必須です。");
    // Status labels
    m.insert("status.unknown", "不明");
    m.insert("status.refreshing", "再読み込み中…");
    // Filter chip labels
    m.insert("filter.all_set", "問題なし");
    m.insert("filter.behind", "更新あり");
    m.insert("filter.ahead", "ローカルのコミット");
    m.insert("filter.dirty", "未コミットの変更");
    m.insert("filter.needs_help", "対応が必要");
    // Group labels
    m.insert("group.ungrouped", "(グループなし)");
    // Actions
    m.insert("action.cancel", "キャンセル");
    m.insert("action.close", "閉じる");
    m.insert("plain.activity.details", "詳細");
    m.insert("plain.activity.succeeded", "完了");
    m.insert("plain.activity.failed", "失敗");
    m.insert("plain.activity.succeeded_count", "{n} 件完了");
    m.insert("plain.activity.failed_count", "{n} 件失敗");
    m.insert("plain.activity.skipped_count", "{n} 件スキップ");
    m.insert(
        "plain.activity.retry_failed_fetches",
        "失敗した更新確認を再試行",
    );
    m.insert("plain.activity.review_retry", "再試行を確認");
    m.insert(
        "plain.activity.busy",
        "現在の操作が完了するまでお待ちください。",
    );
    m.insert(
        "plain.activity.none_available",
        "これらのプロジェクトは現在のワークスペースで利用できません。",
    );
    m.insert(
        "plain.activity.retrying_fetch",
        "失敗した更新確認を再試行中",
    );
    m.insert(
        "plain.activity.retry_context_again",
        "「作業エリアを変更」をもう一度開いてください。",
    );
    m.insert(
        "plain.activity.retry_freeze_again",
        "リリースポイントをもう一度検証してください。",
    );
    m.insert(
        "plain.activity.retry_refresh_again",
        "再読み込みでもう一度お試しください。",
    );
    m.insert(
        "plain.activity.log_save_failed",
        "結果は表示されていますが、履歴を保存できませんでした。",
    );
    m.insert(
        "plain.activity.excluded_workspace",
        "現在のワークスペースにありません",
    );
    m.insert(
        "plain.activity.excluded_missing",
        "プロジェクトフォルダーがありません",
    );
    m.insert(
        "plain.activity.excluded_unsupported",
        "対応しているリポジトリではありません",
    );
    m.insert("plain.activity.excluded_status", "状態を取得できません");
    m.insert("plain.activity.kind_refresh", "再読み込み");
    m.insert("plain.activity.kind_fetch", "更新を確認");
    m.insert("plain.activity.kind_smart_pull", "最新を取得");
    m.insert("plain.activity.kind_context_switch", "作業エリアを変更");
    m.insert(
        "plain.activity.kind_freeze_rollback",
        "リリースポイントを取り消し",
    );
    m.insert(
        "plain.activity.retry_preparing",
        "再試行のためプロジェクト状態を更新中...",
    );
    m.insert(
        "plain.activity.retry_prepare_failed",
        "プロジェクト状態を更新できませんでした。",
    );
    m.insert("plain.activity.launched", "起動しました:");
    // Confirm remove
    m.insert("confirm.remove_no", "キャンセル");

    // --- Plain-language layer (UX review) -----------------------------------
    m.insert("tier.loading", "読み込み中");
    m.insert("tier.needs_attention", "対応が必要");
    m.insert("tier.active", "作業中");
    m.insert("tier.clean", "問題なし");

    m.insert("plain.check_now", "再読み込み");
    m.insert("plain.check_for_updates", "更新を確認");
    m.insert("plain.get_latest", "安全に最新を取得");
    m.insert("plain.save_release_point", "リリースポイントを保存");
    m.insert("plain.change_work_area", "作業エリアを変更");
    m.insert("plain.show_details", "詳細を表示");
    m.insert("plain.hide_details", "詳細を隠す");
    m.insert("plain.exit_selection", "選択を終了");
    m.insert("plain.selection.enter", "選択");
    m.insert("plain.selection.select_project", "プロジェクトを選択");
    m.insert(
        "plain.select_visible_projects",
        "表示中のプロジェクトを選択",
    );
    m.insert("plain.selection.none", "プロジェクトが選択されていません");
    m.insert("plain.selection.selected_suffix", "件選択中");
    m.insert(
        "plain.selection.no_visible_projects",
        "この表示に一致するプロジェクトがありません。",
    );
    m.insert(
        "plain.selection.no_projects_registered",
        "プロジェクトがまだ追加されていません。",
    );
    m.insert(
        "plain.selection.all_in_closed_groups",
        "グループを開いてプロジェクトを選んでください。",
    );
    m.insert(
        "plain.selection.none_fetchable",
        "選択したプロジェクトは今は更新を確認できません。",
    );
    m.insert(
        "plain.selection.choose_one_work_area",
        "作業エリアを変更するプロジェクトを1つ選んでください。",
    );
    m.insert("plain.selection.hidden_label", "選択中で非表示");
    m.insert("plain.selection.hidden_suffix", "件（対象外）");

    m.insert("plain.status.uncommitted_changes", "未コミットの変更");
    m.insert("plain.status.checking", "再読み込み中…");

    m.insert(
        "plain.disabled.choose_one",
        "プロジェクトを1つ以上選んでください。",
    );
    m.insert("plain.disabled.no_upstream", "共有元が設定されていません。");
    m.insert(
        "plain.error.path_missing",
        "プロジェクトフォルダーが見つかりません。",
    );

    // --- Modal flows (Phase 2-4) -------------------------------------------
    m.insert("plain.project", "プロジェクト");
    m.insert("plain.what_will_happen", "内容");
    m.insert("plain.waiting", "待機中…");
    m.insert("plain.no_next_step", "次のステップは不要です。");

    // Get latest safely
    m.insert("plain.get_latest.preparing", "安全なプランを準備中…");
    m.insert("plain.get_latest.preparing_hint", "通常は数秒かかります。");
    m.insert(
        "plain.get_latest.review_heading",
        "変更前に内容を確認してください。",
    );
    m.insert("plain.get_latest.start", "最新を取得する");
    m.insert(
        "plain.get_latest.all_skipped",
        "すべてのプロジェクトがスキップされるため、変更はありません。",
    );
    m.insert("plain.get_latest.working", "最新を取得中…");
    m.insert(
        "plain.get_latest.fetch_progress",
        "{working} — {done} / {total}",
    );
    m.insert("plain.get_latest.action_get", "最新を取得");
    m.insert(
        "plain.get_latest.action_check_then_get",
        "確認して、新しいものがあれば取得",
    );
    m.insert("plain.get_latest.action_check", "更新の確認のみ");
    m.insert("plain.get_latest.action_get_anyway", "そのまま最新を取得");
    m.insert("plain.get_latest.action_skip", "スキップ");
    m.insert("plain.get_latest.check_only", "更新の確認のみ");
    m.insert("plain.get_latest.get_anyway", "そのまま取得");
    m.insert(
        "plain.get_latest.note_uncommitted",
        "未コミットの変更あり — デフォルトでは更新の確認のみ",
    );
    m.insert(
        "plain.get_latest.note_save_restore",
        "作業を保存し、最新を取得後に復元します",
    );
    m.insert(
        "plain.get_latest.note_needs_choice",
        "選択が必要 — 解決後にスキップ解除できます",
    );
    m.insert(
        "plain.get_latest.note_no_upstream",
        "共有元が設定されていません。",
    );
    m.insert(
        "plain.get_latest.note_not_selected",
        "今回は選択されていません。",
    );
    m.insert(
        "plain.get_latest.note_status_missing",
        "状態を確認できないためスキップします。",
    );
    m.insert(
        "plain.get_latest.note_project_not_found",
        "プロジェクトが見つからないためスキップします。",
    );
    m.insert("plain.result.done", "完了");
    m.insert("plain.result.failed", "失敗");
    m.insert("plain.result.skipped", "スキップ");
    m.insert(
        "plain.get_latest.progress_of_total",
        "{total} 件中 {done} 件完了",
    );
    m.insert(
        "plain.get_latest.summary_all_done_singular",
        "すべての {n} 件のプロジェクトが最新です。",
    );
    m.insert(
        "plain.get_latest.summary_all_done_plural",
        "すべての {n} 件のプロジェクトが最新です。",
    );
    m.insert(
        "plain.get_latest.summary_done_skipped",
        "{done} 件完了。{skipped} 件スキップ。",
    );
    m.insert(
        "plain.get_latest.summary_done_failed_skipped_singular",
        "{done} 件完了。{failed} 件失敗。{skipped} 件スキップ。",
    );
    m.insert(
        "plain.get_latest.summary_done_failed_skipped_plural",
        "{done} 件完了。{failed} 件失敗。{skipped} 件スキップ。",
    );
    m.insert(
        "plain.get_latest.review_help_rows",
        "「失敗」と表示された各プロジェクトの下に、対処方法が表示されています。",
    );

    // Save release point
    m.insert("plain.release.name_label", "リリース名");
    m.insert("plain.release.name_hint", "v1.2.3");
    m.insert(
        "plain.release.name_invalid",
        "英数字、ドット、ハイフン、アンダースコアのみ使用できます。",
    );
    m.insert(
        "plain.release.name_edges",
        "名前の先頭にドットやハイフン、末尾にドットは使えません。",
    );
    m.insert(
        "plain.release.name_double_dot",
        "ドットを 2 つ続けて使うことはできません。",
    );
    m.insert(
        "plain.release.name_lock",
        "名前の末尾に「.lock」は使えません。",
    );
    m.insert(
        "plain.release.name_required",
        "リリース名を入力してください。",
    );
    m.insert(
        "plain.release.name_fix",
        "入力したリリース名を修正してください。",
    );
    m.insert("plain.release.note_label", "後のためのメモ（任意）");
    m.insert("plain.release.note_hint", "");
    m.insert("plain.release.check_readiness", "準備確認を実行");
    m.insert("plain.release.checking", "準備確認中…");
    m.insert("plain.release.ready_check", "準備確認");
    m.insert("plain.release.row_ready", "準備完了");
    m.insert("plain.release.fix_one", "保存前に 1 件修正してください。");
    m.insert(
        "plain.release.fix_some",
        "保存前に {n} 件修正してください。",
    );
    m.insert(
        "plain.release.impact_unchecked",
        "依存関係への影響はまだ確認されていません。",
    );
    m.insert(
        "plain.release.impact_clear",
        "この内容に依存している登録プロジェクトはありません。",
    );
    m.insert("plain.release.impact_title", "依存関係への影響");
    m.insert("plain.release.impact_depended_on_by", "依存元");
    m.insert("plain.release.saving", "リリースポイントを保存中…");
    m.insert(
        "plain.release.saving_hint",
        "すべて成功するか、何も保存しないかのどちらかです。",
    );
    m.insert(
        "plain.release.outcome_success",
        "リリースポイントを保存しました。",
    );
    m.insert(
        "plain.release.outcome_undone",
        "処理を停止し、すべての変更を元に戻しました。",
    );
    m.insert(
        "plain.release.outcome_undone_hint",
        "何も保存されていません。「失敗」と表示されたプロジェクトを修正してから、もう一度お試し\
         ください。",
    );
    m.insert(
        "plain.release.outcome_partial",
        "一部のプロジェクトからリリースポイントを削除できませんでした。",
    );
    m.insert(
        "plain.release.outcome_partial_hint",
        "削除できなかった各プロジェクトの下にあるコマンドをコピーし、ターミナルで実行してください。",
    );
    m.insert(
        "plain.release.outcome_nothing",
        "保存するものがありません。",
    );
    m.insert(
        "plain.release.share_offer",
        "このリリースポイントをチームと共有しますか？",
    );
    m.insert("plain.release.share_action", "リリースポイントを共有");
    m.insert("plain.release.share_decline", "今はしない");
    m.insert("plain.release.sharing", "リリースポイントを共有しています…");
    m.insert(
        "plain.release.shared_count_singular",
        "リリースポイントを共有しました — {n} 件。",
    );
    m.insert(
        "plain.release.shared_count_plural",
        "リリースポイントを共有しました — {n} 件。",
    );
    m.insert(
        "plain.release.share_failed_count",
        "リリースポイントの共有：{done} 件完了、{failed} 件失敗。",
    );
    m.insert(
        "plain.release.blocker_name_used",
        "このリリース名はすでに使用されています。別の名前を選ぶか古いものを削除してください。",
    );
    m.insert(
        "plain.release.blocker_needs_choice",
        "選択が必要：未解決のファイルがあります。ダッシュボードの「解決」で選んでください。",
    );
    m.insert(
        "plain.release.blocker_ready_to_finish",
        "完了待ち：最後の手順が残っています。ダッシュボードの「解決」で確認できます。",
    );
    m.insert(
        "plain.release.blocker_uncommitted",
        "未コミットの変更があります。このままではリリースポイントに含まれません。先にコミットしてください。",
    );
    m.insert(
        "plain.release.blocker_uncommitted_jj",
        "未コミットの変更があります。先にコミットしてください。",
    );
    m.insert(
        "plain.release.blocker_unreadable",
        "このプロジェクトを読み取れませんでした。フォルダーがあるか確認してください。",
    );
    m.insert(
        "plain.release.note_untracked",
        "このリリースポイントに含まれない新しいファイル:",
    );

    // Change work area
    m.insert("plain.switch.search_label", "作業エリアを検索");
    m.insert("plain.switch.search_hint", "入力して絞り込み");
    m.insert(
        "plain.switch.loading_hint",
        "このプロジェクトの切り替え先を選んでください。",
    );
    m.insert(
        "plain.switch.no_project",
        "先にプロジェクトを1つ選んでください。",
    );
    m.insert("plain.switch.no_targets", "作業エリアが見つかりません。");
    m.insert("plain.switch.reason_current", "現在の作業エリアです。");
    m.insert(
        "plain.switch.reason_unavailable",
        "このプロジェクトは今は確認できません。",
    );
    m.insert(
        "plain.switch.reason_conflict",
        "解決を終えてから作業エリアを変更してください。",
    );
    m.insert(
        "plain.switch.reason_dirty",
        "先に未コミットの変更をコミットするか、片付けてください。",
    );
    m.insert("plain.switch.kind_local", "ローカル作業エリア");
    m.insert("plain.switch.kind_shared", "共有元から");
    m.insert("plain.switch.kind_saved_name", "保存済みの名前");
    m.insert("plain.switch.kind_change", "変更");
    m.insert(
        "plain.switch.dirty_hint",
        "このプロジェクトには未コミットの変更があります。作業エリアを変更する前に内容を確認してください。",
    );
    m.insert("plain.switch.working", "作業エリアを変更中…");
    m.insert("plain.switch.done_title", "作業エリアを変更しました。");
    m.insert(
        "plain.switch.failed_title",
        "作業エリアを変更できませんでした。",
    );
    m.insert(
        "plain.switch.failed_hint",
        "詳細を表示して原因と対処法を確認してください。",
    );

    // RFC-081 D1/D2/D5/D9: a failed project's own step — see the
    // English block's own comment.
    m.insert(
        "plain.recovery.work_not_restored",
        "最新を取得した後、保存した作業を復元できませんでした。最新の変更と同じ箇所が変更されていた\
         ためです。このプロジェクトの「解決」を押し、各ファイルで残す内容を選んでください。作業の\
         コピーも Git に残っているため、失われることはありません。",
    );
    m.insert(
        "plain.recovery.choice_needed_after_update",
        "最新を取得した後、このプロジェクトには選択が必要なファイルがあります。このプロジェクトの\
         「解決」を押し、各ファイルで選んでください。",
    );
    m.insert(
        "plain.recovery.work_not_found",
        "最新を取得しましたが、保存した作業は復元しませんでした。knotra が保存した場所に見つから\
         なかったためです。下のコマンドを実行すると、Git が保持している作業のコピーを一覧できます。",
    );
    m.insert(
        "plain.recovery.history_split",
        "このプロジェクトと共有元の両方に新しいコミットがあるため、knotra はプロジェクトを変更しません\
         でした。普段お使いの Git ツールで両方をまとめてから、もう一度「安全に最新を取得」をお試し\
         ください。",
    );
    m.insert(
        "plain.recovery.get_latest_failed",
        "このプロジェクトの最新を取得できませんでした。理由は詳細に表示されます。",
    );
    m.insert(
        "plain.recovery.release_point_not_saved",
        "このプロジェクトにリリースポイントを保存できませんでした。理由は詳細に表示されます。",
    );
    m.insert(
        "plain.recovery.fetch_failed",
        "共有元の更新を確認できませんでした。ネットワーク接続と共有元へのアクセス権を確認してから、\
         もう一度「安全に最新を取得」をお試しください。",
    );
    m.insert(
        "plain.recovery.switch_blocked_by_changes",
        "このプロジェクトに未コミットの変更があるため、作業エリアは変更されませんでした。変更を\
         コミットするか片付けてから、もう一度お試しください。",
    );
    m.insert(
        "plain.recovery.switch_failed",
        "作業エリアを「{target}」に変更できませんでした。理由は詳細に表示されます。",
    );
    m.insert(
        "plain.recovery.release_point_not_removed",
        "このプロジェクトからリリースポイントを削除できませんでした。下のコマンドを実行して削除\
         してください。",
    );

    // Conflict resolve panel
    m.insert("plain.resolve.title", "解決");
    m.insert(
        "plain.resolve.instruction",
        "各ファイルを開いて最終バージョンを選び、完了としてマークしてください。",
    );
    m.insert("plain.resolve.open_editor", "エディタで開く");
    m.insert("plain.resolve.open_merge_tool", "比較ツールで開く");
    m.insert("plain.resolve.mark_done", "完了としてマーク");
    m.insert("plain.resolve.jj_finish_hint", "次のコマンドで完了:");
    m.insert("plain.resolve.stop_attempt", "解決を中断");
    m.insert(
        "plain.resolve.stop_multiple_in_progress",
        "複数の Git 操作が進行中です。お使いの Git ツールで止めてください。",
    );
    m.insert(
        "plain.resolve.stop_nothing_in_progress",
        "止める操作はありません。",
    );
    m.insert(
        "plain.resolve.stop_steps_committed",
        "一部の手順はすでにコミット済みのため、knotra では安全に取り消せません。お使いの Git ツールで完了させるか、止めてください。",
    );
    m.insert(
        "plain.resolve.finish_or_stop_multiple_in_progress",
        "複数の Git 操作が進行中です。お使いの Git ツールで完了させるか止めてください。",
    );
    m.insert(
        "plain.resolve.ready_to_finish",
        "すべてのファイルを完了にしました。操作を完了させるには、お使いの Git ツールで次を実行してください:",
    );
    m.insert("plain.resolve.copy_command", "コピー");
    m.insert("plain.resolve.copied", "コピーしました。");
    m.insert(
        "plain.resolve.stopped.merge",
        "中断しました。マージを始める前の状態に戻りました。",
    );
    m.insert(
        "plain.resolve.stopped.cherry_pick",
        "中断しました。チェリーピックを始める前の状態に戻りました。",
    );
    m.insert(
        "plain.resolve.stopped.revert",
        "中断しました。リバートを始める前の状態に戻りました。",
    );
    m.insert(
        "plain.resolve.stopped.rebase",
        "中断しました。リベースを始める前の状態に戻りました。",
    );
    m.insert(
        "plain.resolve.stopped.am",
        "中断しました。パッチを適用する前の状態に戻りました。",
    );
    m.insert("plain.resolve.stop_confirm_title", "解決を中断しますか？");
    m.insert(
        "plain.resolve.stop_confirm_body",
        "これらのファイルに加えた編集は失われ、プロジェクトは元の状態に戻ります。",
    );
    m.insert("plain.resolve.stop_confirm_keep", "解決を続ける");
    m.insert("plain.resolve.stop_confirm_stop", "中断して編集を破棄");
    m.insert("plain.resolve.loading", "ファイルを読み込み中…");
    m.insert("plain.resolve.marking", "ファイルを完了としてマーク中…");
    m.insert("plain.resolve.stopping", "中断中…");
    m.insert("plain.resolve.working_hint", "通常は数秒かかります。");
    m.insert("plain.resolve.failed", "この操作を完了できませんでした。");
    m.insert(
        "plain.resolve.no_files",
        "対応が必要なファイルはありません。",
    );
    m.insert(
        "plain.resolve.unsupported",
        "この操作は Git プロジェクトでのみ利用できます。",
    );
    m.insert("plain.resolve.stop_unavailable", "ここでは中断できません。");
    m.insert(
        "plain.resolve.editor_not_configured",
        "先に設定でエディタを選んでください。",
    );
    m.insert(
        "plain.resolve.merge_tool_not_configured",
        "先に設定で比較ツールを選んでください。",
    );
    m.insert(
        "plain.resolve.file_outside_project",
        "このファイルはプロジェクトフォルダーの外にあります。",
    );
    m.insert(
        "plain.resolve.file_missing",
        "このファイルが見つかりません。",
    );

    // Generate notes
    m.insert("plain.changelog.title", "ノートを生成");
    m.insert("plain.changelog.since_label", "開始地点");
    m.insert("plain.changelog.since_hint", "v1.2.0");
    m.insert("plain.changelog.generate", "ノートを生成");
    m.insert(
        "plain.changelog.reason_empty",
        "開始地点を入力してください（例：前回のリリース名）。",
    );
    m.insert("plain.changelog.collecting", "収集中…");
    m.insert("plain.changelog.copy", "クリップボードにコピー");
    m.insert("plain.changelog.projects_label", "プロジェクト");
    m.insert(
        "plain.changelog.no_projects",
        "利用できるプロジェクトがありません。",
    );
    m.insert("plain.changelog.summary_commits", "{n} 件のコミット");
    m.insert(
        "plain.changelog.summary_with_notes_singular",
        "{n} 件にノートあり",
    );
    m.insert(
        "plain.changelog.summary_with_notes_plural",
        "{n} 件にノートあり",
    );
    m.insert("plain.changelog.summary_no_changes", "{n} 件は変更なし");
    m.insert(
        "plain.changelog.summary_failed",
        "{n} 件は確認できませんでした",
    );
    m.insert("plain.changelog.ready", "ノートの準備ができました。");
    m.insert(
        "plain.changelog.no_changes_found",
        "変更は見つかりませんでした。",
    );
    m.insert(
        "plain.changelog.some_failed",
        "一部のプロジェクトを確認できませんでした。",
    );
    m.insert(
        "plain.changelog.all_failed",
        "プロジェクトを確認できませんでした。",
    );
    m.insert("plain.changelog.no_change_projects", "変更なし:");
    m.insert(
        "plain.changelog.project_failed",
        "このプロジェクトを確認できませんでした。",
    );
    m.insert(
        "plain.changelog.copied",
        "ノート{n}文字をクリップボードにコピーしました。",
    );

    // --- Phase 5 (ja) ------------------------------------------------------
    m.insert("plain.add_project.title", "プロジェクトフォルダーを追加");
    m.insert("plain.add_project.step1_of2", "ステップ 1 / 2");
    m.insert("plain.add_project.step2_of2", "ステップ 2 / 2");
    m.insert(
        "plain.add_project.step1_instruction",
        "プロジェクトが入っているフォルダーを選んでください。",
    );
    m.insert(
        "plain.add_project.step2_instruction",
        "このプロジェクトに名前をつけてください。",
    );
    m.insert("plain.add_project.folder_label", "プロジェクトフォルダー");
    m.insert(
        "plain.add_project.folder_hint",
        "/home/user/repos/my-project",
    );
    m.insert("plain.add_project.folder_chosen", "選択したフォルダー");
    m.insert("plain.add_project.browse", "フォルダーを選択");
    m.insert("plain.add_project.next", "次へ");
    m.insert("plain.add_project.back", "戻る");
    m.insert("plain.add_project.add", "プロジェクトを追加");
    m.insert("plain.add_project.name_label", "プロジェクト名");
    m.insert(
        "plain.add_project.error_no_folder",
        "先にプロジェクトフォルダーを選んでください。",
    );
    m.insert(
        "plain.add_project.reason_no_folder",
        "続けるにはフォルダーを選んでください。",
    );
    m.insert(
        "plain.add_project.reason_no_name",
        "続けるにはプロジェクト名を入力してください。",
    );
    m.insert(
        "plain.add_project.picker_title",
        "プロジェクトフォルダーを選択",
    );
    m.insert(
        "plain.add_project.search.not_a_project",
        "このフォルダーはプロジェクトではありません。中を探しています…",
    );
    m.insert(
        "plain.add_project.search.progress",
        "見つかったプロジェクト: {n} 件",
    );
    m.insert("plain.add_project.search.stop", "中止");
    m.insert(
        "plain.add_project.search.title",
        "このフォルダー内のプロジェクト",
    );
    m.insert(
        "plain.add_project.search.reassurance",
        "knotra はフォルダーの場所を記録するだけです。フォルダーの中身は変わりません。",
    );
    m.insert(
        "plain.add_project.search.add",
        "プロジェクトを追加（{n} 件）",
    );
    m.insert("plain.add_project.search.already_added", "追加済み");
    m.insert(
        "plain.add_project.search.unreadable_singular",
        "読み取れなかったフォルダー: {n} 件",
    );
    m.insert(
        "plain.add_project.search.unreadable_plural",
        "読み取れなかったフォルダー: {n} 件",
    );
    m.insert(
        "plain.add_project.search.stopped_user",
        "中止しました。それまでに見つかったものを表示しています。",
    );
    m.insert(
        "plain.add_project.search.stopped_limit",
        "{n} フォルダーで検索を止めました。すべてを探すには、より小さいフォルダーを選んでください。",
    );
    m.insert(
        "plain.add_project.search.nothing_found",
        "このフォルダーにプロジェクトは見つかりませんでした。",
    );
    m.insert(
        "plain.add_project.search.all_added",
        "ここにあるプロジェクトはすべて、このワークスペースに追加済みです。別のフォルダーを選ぶ\
         には「戻る」を押してください。",
    );
    m.insert("plain.add_project.search.all", "すべて");
    m.insert(
        "plain.add_project.name.already_in_workspace",
        "このフォルダーはすでにこのワークスペースにあります。",
    );
    m.insert("plain.empty.welcome_title", "knotra へようこそ");
    m.insert("plain.empty.welcome_body",    "最初のプロジェクトフォルダーを追加してください。knotra が確認し、対応が必要なものをお伝えします。");
    m.insert("plain.empty.add_first", "プロジェクトフォルダーを追加");
    m.insert(
        "plain.empty.no_match",
        "現在のフィルターに一致するプロジェクトはありません。",
    );
    m.insert("plain.undo.removed", "一覧から削除しました：{name}。");
    m.insert("plain.undo.undo", "元に戻す");
    m.insert("plain.undo.dismiss", "閉じる");
    m.insert("plain.undo.added_count", "追加したプロジェクト: {n} 件");

    // --- Phase 6 (ja) ------------------------------------------------------
    m.insert("plain.add_workspace", "新しいワークスペース");
    m.insert("workspace.rename.short", "名前を変更");
    m.insert("workspace.delete.short", "削除");
    m.insert("workspace.create.title", "ワークスペースを作成");
    m.insert("workspace.create.confirm", "ワークスペースを作成");
    m.insert("workspace.rename.title", "ワークスペース名を変更");
    m.insert("workspace.rename.confirm", "名前を変更");
    m.insert("workspace.name_label", "名前");
    m.insert("workspace.name_hint", "仕事用プロジェクト");
    m.insert("workspace.delete.title", "ワークスペースを削除しますか？");
    m.insert(
        "workspace.delete.body",
        "削除対象：「{name}」。knotra の一覧から削除します。プロジェクトフォルダーはこのまま残ります。",
    );
    m.insert(
        "workspace.delete.project_count_singular",
        "{n} 件のプロジェクトがあります",
    );
    m.insert(
        "workspace.delete.project_count_plural",
        "{n} 件のプロジェクトがあります",
    );
    m.insert("workspace.delete.confirm", "ワークスペースを削除");
    m.insert(
        "workspace.delete.disabled_last",
        "少なくとも 1 つのワークスペースを残してください。",
    );
    m.insert(
        "workspace.error.empty_name",
        "ワークスペース名を入力してください。",
    );
    m.insert(
        "workspace.error.duplicate_name",
        "同じ名前のワークスペースがすでにあります。",
    );
    m.insert(
        "workspace.error.save_failed",
        "このワークスペースを保存できませんでした。",
    );
    m.insert(
        "workspace.error.delete_failed",
        "このワークスペースを削除できませんでした。",
    );
    m.insert("plain.remove.title", "このプロジェクトを削除しますか？");
    m.insert(
        "plain.remove.body",
        "knotra の一覧から削除するだけです。プロジェクトフォルダーはこのコンピューターに残ります。",
    );
    m.insert("plain.remove.confirm", "一覧から削除");
    // Command palette
    m.insert("palette.title", "コマンドパレット");
    m.insert(
        "palette.search_placeholder",
        "操作、プロジェクト、ワークスペースを検索",
    );
    m.insert("palette.no_matches", "一致する操作はありません。");
    m.insert("palette.kind.project", "プロジェクト");
    m.insert("palette.kind.workspace", "ワークスペース");
    m.insert(
        "palette.action.check_all",
        "すべてのプロジェクトの更新を確認",
    );
    m.insert(
        "palette.action.changelog_selected",
        "選択項目のノートを生成",
    );
    m.insert("palette.action.add_project", "プロジェクトフォルダーを追加");
    m.insert(
        "palette.action.remove_project",
        "選択したプロジェクトを削除",
    );
    m.insert(
        "palette.action.workspace_create",
        "新しいワークスペースを作成",
    );
    m.insert(
        "palette.action.workspace_next",
        "次のワークスペースへ切り替え",
    );
    m.insert("palette.action.clear_selection", "選択を解除");
    m.insert("palette.action.open_settings", "設定を開く");
    m.insert("palette.action.open_history", "履歴を開く");
    m.insert("palette.action.refresh", "すべてのプロジェクトを再読み込み");
    m.insert("palette.action.shortcuts", "キーボードショートカットを表示");
    m.insert(
        "palette.disabled.no_workspace",
        "先にワークスペースを開いてください。",
    );
    m.insert(
        "palette.disabled.no_fetchable_projects",
        "今は更新を確認できるプロジェクトがありません。",
    );
    m.insert(
        "palette.disabled.only_one_workspace",
        "切り替え先のワークスペースがありません。",
    );
    m.insert(
        "palette.disabled.no_selection_to_clear",
        "解除する選択がありません。",
    );
    m.insert(
        "palette.disabled.choose_one_to_remove",
        "削除するプロジェクトを1つ選んでください。",
    );
    m.insert("palette.disabled.already_open", "すでに開いています。");
    m.insert("palette.disabled.unavailable", "この操作は利用できません。");
    m.insert("history.title", "履歴");
    m.insert("history.search_hint", "履歴を検索…");
    m.insert("history.empty", "まだ操作が記録されていません。");
    m.insert("history.no_match", "検索に一致する項目はありません。");
    m.insert("history.unreadable_count", "読み込めなかった履歴：{n} 件");
    m.insert(
        "history.directory_unreadable",
        "履歴フォルダーを読み込めませんでした。",
    );
    m.insert("history.copy_log", "ログをコピー");
    // Task 103.
    m.insert("history.removed_project", "削除済みのプロジェクト");
    m.insert("history.commands_header", "コマンド");
    m.insert("history.rollback_note", "ロールバック済み");
    m.insert("history.rollback_succeeded", "ロールバックは成功しました。");
    m.insert("history.rollback_failed", "ロールバックは失敗しました。");
    m.insert("history.project_count_label", "プロジェクト:");
    m.insert("history.status_rollback_failed", "ロールバック失敗");
    m.insert("history.status_success", "完了");
    m.insert("history.status_partial", "一部失敗");
    m.insert("history.status_skipped", "スキップ");
    m.insert("history.status_failed", "失敗");
    m.insert("settings.title", "設定");
    m.insert("settings.section.display", "表示");
    m.insert("settings.section.refresh", "再読み込み");
    m.insert("settings.section.tools", "外部ツール");
    // RFC-073 D4: workspace creation/rename/removal move here from the
    // header switcher's menu.
    m.insert("settings.section.workspaces", "ワークスペース");
    m.insert("settings.section.advanced", "詳細設定");
    m.insert("settings.locale_label", "言語");
    m.insert("settings.theme_label", "テーマ");
    m.insert("settings.theme_dark", "ダーク");
    m.insert("settings.theme_light", "ライト");
    // RFC-070 D5.
    m.insert(
        "settings.theme_high_contrast_light",
        "ハイコントラスト（ライト）",
    );
    m.insert(
        "settings.theme_high_contrast_dark",
        "ハイコントラスト（ダーク）",
    );
    // RFC-071 D12.
    m.insert("settings.zoom_label", "表示倍率");
    m.insert(
        "settings.zoom_help",
        "文字を含め、knotraの表示全体を拡大・縮小します。",
    );
    m.insert("settings.refresh_auto_label", "自動で再読み込み");
    m.insert("settings.choice.off", "オフ");
    m.insert("settings.choice.every_30s", "30秒ごと");
    m.insert("settings.choice.every_1m", "1分ごと");
    m.insert("settings.choice.every_5m", "5分ごと");
    m.insert("settings.choice.every_15m", "15分ごと");
    m.insert("settings.unit_seconds", "秒");
    m.insert("settings.max_concurrent_label", "同時に読み込む数");
    m.insert("settings.editor_label", "外部エディタのパス");
    m.insert("settings.editor_hint", "/usr/bin/nvim （任意）");
    m.insert("settings.merge_tool_label", "比較ツールのパス");
    m.insert("settings.merge_tool_hint", "/usr/bin/meld （任意）");
    m.insert("settings.max_logs_label", "履歴の保存件数");
    m.insert("settings.save_error", "設定を保存できませんでした:");
    m.insert(
        "settings.fs_watch_enable_label",
        "ファイルが変わったら再読み込み（実験的機能）",
    );
    m.insert(
        "settings.fs_watch_hint",
        "次の自動再読み込みを待たずに、ファイルが変わったプロジェクトを再読み込みします。",
    );
    m.insert("settings.fs_watch_interval_label", "変更検出の間隔");
    m.insert("tool.not_configured", "先に設定でツールを選んでください。");
    m.insert("tool.launch_failed", "起動できませんでした");
    m.insert("detail.section_identity", "識別情報");
    m.insert("detail.section_status", "ステータス");
    m.insert("detail.section_recent_operations", "最近の操作");
    m.insert("detail.section_actions", "アクション");
    m.insert("detail.label_vcs", "種類:");
    m.insert("detail.label_path", "パス:");
    m.insert("detail.label_remote", "共有元:");
    m.insert("detail.label_branch", "作業エリア:");
    m.insert("detail.label_ahead", "ローカルのコミット:");
    m.insert("detail.label_behind", "更新あり:");
    m.insert("detail.label_dirty", "変更したファイル:");
    m.insert("detail.label_untracked", "新しいファイル:");
    m.insert("detail.label_conflict", "選択が必要:");
    m.insert("detail.label_conflict_ready_to_finish", "完了待ち:");
    m.insert("detail.conflict_yes", "はい");
    m.insert("detail.conflict_unknown", "不明");
    m.insert("detail.conflict_no", "いいえ");
    m.insert("detail.loading", "読み込み中…");
    m.insert("detail.none", "なし");
    m.insert("detail.refresh", "再読み込み");
    m.insert("detail.fetch", "更新を確認");
    m.insert("detail.remove_from_workspace", "ワークスペースから削除");
    m.insert("detail.section_recent_commits", "最近のコミット");
    m.insert("detail.commits_loading", "コミットを読み込み中…");
    m.insert("detail.commits_empty", "コミットはまだありません。");
    m.insert("detail.commits_error", "コミットを読み込めませんでした:");
    m.insert("shortcut.overlay_title", "キーボードショートカット");
    m.insert("shortcut.column_keys", "キー");
    m.insert("shortcut.column_where", "場所");
    m.insert("shortcut.column_action", "アクション");
    m.insert("shortcut.where_everywhere", "どこでも");
    // RFC-075 stage 3 §6: replaces `shortcut.where_window`, unused once
    // the arrow row below moves to it.
    m.insert("shortcut.where_list", "一覧の中");
    m.insert("shortcut.ctx_dashboard", "ダッシュボード");
    m.insert("shortcut.where_main_screens", "メイン画面");
    m.insert("shortcut.action_focus_move", "次または前の項目へ移動");
    m.insert("shortcut.action_press", "強調表示中の項目を押す");
    // RFC-075 stage 3 §6: owner-approved (Review 301 §4).
    m.insert("shortcut.action_move_in_list", "次または前の項目へ移動");
    m.insert(
        "shortcut.action_close_or_clear",
        "開いている画面を閉じる、または選択を解除",
    );
    m.insert(
        "shortcut.action_move_between_projects",
        "プロジェクト間を移動",
    );
    m.insert("shortcut.action_go_to_search", "検索欄へ移動");
    m.insert("shortcut.action_check_now", "再読み込み");
    m.insert("shortcut.action_change_work_area", "作業エリアを変更");
    m.insert(
        "shortcut.action_save_release_point",
        "リリースポイントを保存",
    );
    // RFC-071 D12.
    m.insert("shortcut.action_zoom_in", "拡大");
    m.insert("shortcut.action_zoom_out", "縮小");
    m.insert("shortcut.action_zoom_reset", "倍率を元に戻す");
    m.insert("shortcut.or", "または");
    // RFC-079 D3: the startup banner's own catalog sentences.
    m.insert(
        "startup.settings_partly_unread",
        "設定ファイルの一部の値を使えなかったため、次の項目はデフォルト値になっています：{names}",
    );
    m.insert(
        "startup.settings_unreadable",
        "設定ファイルを読み込めなかったため、いまはデフォルト設定を使っています。ファイルは変更していません。",
    );
    m.insert(
        "startup.settings_session_only",
        "いま変更した設定は、knotra を閉じるまで有効です。",
    );
    m.insert(
        "startup.settings_kept",
        "元のファイルは {path} として残してあります。",
    );
    m.insert("startup.read_again", "もう一度読み込む");
    m.insert("startup.use_defaults", "デフォルト設定を使う");
    m.insert("startup.internal_value", "内部の値");
    m.insert(
        "startup.workspace_unreadable",
        "{n} 件のワークスペースファイルを読み込めませんでした。ファイルはそのまま残っています。詳細を確認してください。",
    );
    m.insert(
        "startup.folders_unresolved",
        "通常のフォルダーが見つからないため、データを {path} に保存しています。",
    );
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// First-level (plain-language) keys must not leak developer jargon.
    /// Expert terms remain available behind "Show details" via the technical
    /// keys (status.*, card.*, action.*), but the plain.* and tier.* layers
    /// are what non-technical users read first.
    const FIRST_LEVEL_PREFIXES: &[&str] =
        &["plain.", "tier.", "workspace.", "dashboard.", "filter."];

    /// Words that must never appear in first-level English wording.
    ///
    /// RFC-073 A8 handoff Amendment A1 §2: "uncommitted" (and "commit",
    /// the verb it names) are first-level vocabulary now — "Uncommitted
    /// changes" replaces "Unsaved work" precisely because it says, in
    /// plain words, what the user needs to do next. The exemption this
    /// list once needed for "commit" (`filter.ahead`/
    /// `dashboard.progress.ahead`, below) is gone with it, not merely
    /// emptied.
    const FORBIDDEN_EN: &[&str] = &[
        "fetch", "pull", "tag", "branch", "conflict", "detached", "upstream", "rollback",
        "execute", "cli", "stash", "merge", "repo",
    ];

    #[test]
    fn first_level_wording_has_no_developer_jargon() {
        let en = en_strings();
        // Collect every violation across every key before asserting, and
        // sort by key, so the failure output does not depend on
        // `HashMap`'s non-deterministic iteration order and never hides a
        // second violation behind the first one `assert!` would have hit.
        let mut violations: Vec<(Key, &'static str)> = Vec::new();
        for (key, value) in en.iter() {
            if !FIRST_LEVEL_PREFIXES.iter().any(|p| key.starts_with(p)) {
                continue;
            }
            let lower = value.to_lowercase();
            for bad in FORBIDDEN_EN {
                // RFC-077 D4: the Stopped sentence for a merge names the
                // operation it undid, by the RFC's own verbatim table —
                // the same "which action" naming "cherry-pick"/"revert"/
                // "rebase" already do in their own sibling keys, none of
                // which `FORBIDDEN_EN` lists.
                if *bad == "merge" && *key == "plain.resolve.stopped.merge" {
                    continue;
                }
                if lower
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| w == *bad)
                {
                    violations.push((*key, *bad));
                }
            }
        }
        violations.sort_unstable();
        assert!(
            violations.is_empty(),
            "first-level keys contain forbidden developer terms (move \
             expert wording behind \"Show details\"): {}",
            violations
                .iter()
                .map(|(key, bad)| format!("`{key}` contains `{bad}` ({:?})", en[key]))
                .collect::<Vec<_>>()
                .join("; ")
        );
    }

    /// RFC-073 A8 handoff Amendment A1 §2: "unsaved"/「未保存」 is not used
    /// for a project's state anywhere, under any key — not only the
    /// first-level ones `first_level_wording_has_no_developer_jargon`
    /// above already scopes to. **Seen failing first**, before the §2
    /// rename, against `plain.status.unsaved_work`, `filter.dirty`,
    /// `plain.get_latest.note_unsaved`, `plain.release.blocker_unsaved`,
    /// `plain.switch.reason_dirty`/`dirty_hint`, and their Japanese
    /// counterparts.
    #[test]
    fn no_catalog_value_says_unsaved_anywhere() {
        for (locale_name, strings) in [("en", en_strings()), ("ja", ja_strings())] {
            for (key, value) in strings.iter() {
                let lower = value.to_lowercase();
                assert!(
                    !lower.contains("unsaved") && !value.contains("未保存"),
                    "{locale_name} key `{key}` = {value:?} still says \"unsaved\"/「未保存」 — \
                     a project's state is \"uncommitted changes\" everywhere now"
                );
            }
        }
    }

    /// RFC-073 A8 handoff §1 W9, written for real by Amendment A3 (Review
    /// 372 R1: the original handoff round claimed this done but never
    /// wrote it — `plain.release.fix_one`'s 「保存前に1件修正してください。」
    /// still had no space before 件, undetected). A Japanese count is
    /// "the number, one space, then 件" everywhere — a digit or a `}`
    /// (an unexpanded `{n}` placeholder) sitting directly before 件 means
    /// either a literal count was typed into the catalog instead of being
    /// formatted in, or a placeholder lost its own trailing space.
    ///
    /// This only scans the catalog's own stored values; the *composed*
    /// `✓ {n} {suffix}` and `{label}: {n} {suffix}` strings `selection_bar`
    /// builds at render time are checked separately, by
    /// `selection_bar::tests::selected_count_line_is_exact_in_both_languages`
    /// and `hidden_count_line_is_exact_in_both_languages` — this crate has
    /// no `AppState` to render them against.
    ///
    /// **Seen failing first**, against `plain.release.fix_one`'s
    /// unspaced 「1件」.
    #[test]
    fn no_japanese_count_sits_directly_against_ken() {
        let ja = ja_strings();
        for (key, value) in ja.iter() {
            for (i, _) in value.match_indices('件') {
                if i == 0 {
                    continue;
                }
                let before = value[..i].chars().next_back().unwrap();
                assert!(
                    !before.is_ascii_digit() && before != '}',
                    "ja key `{key}` = {value:?} has `{before}` directly before 件 — \
                     a count must read \"the number, one space, then 件\""
                );
            }
        }
    }

    /// RFC-073 A8 handoff §1 D19, written for real by Amendment A3 §1
    /// (Review 372 R2: the original round renamed most result words but
    /// missed `history.status_success`'s own 「成功」 and
    /// `plain.activity.skipped_count`'s own 「対象外」, both visible live in
    /// `setting-a-after/04-history.png` and the plan dialog). Every key
    /// that shows one project's or one run's whole result, in Japanese, is
    /// one of exactly six words. 「対象外」 keeps its own, different,
    /// correct meaning in `plain.selection.hidden_suffix` ("not included",
    /// a selection fact, never an operation's result) — not in this list,
    /// and not touched by this test.
    ///
    /// **Seen failing first**, against `history.status_success` = 「成功」
    /// (not one of the six).
    #[test]
    fn japanese_result_words_are_only_the_six_the_handoff_names() {
        const RESULT_WORD_KEYS: &[&str] = &[
            "plain.activity.succeeded",
            "plain.activity.failed",
            "plain.result.done",
            "plain.result.failed",
            "plain.result.skipped",
            "history.status_success",
            "history.status_partial",
            "history.status_skipped",
            "history.status_failed",
            "history.status_rollback_failed",
            "history.rollback_note",
        ];
        const ALLOWED: &[&str] = &[
            "完了",
            "失敗",
            "スキップ",
            "一部失敗",
            "ロールバック済み",
            "ロールバック失敗",
        ];
        let ja = ja_strings();
        for key in RESULT_WORD_KEYS {
            let value = ja
                .get(key)
                .unwrap_or_else(|| panic!("missing ja key `{key}`"));
            assert!(
                ALLOWED.contains(value),
                "ja key `{key}` = {value:?} is not one of the six result words D19 names: \
                 {ALLOWED:?}"
            );
        }
    }

    /// Every key defined in either catalog must also exist in the other —
    /// **every** key, not only first-level ones (RFC-038 Stage 1, §3b).
    ///
    /// Before this stage the check was scoped to `FIRST_LEVEL_PREFIXES`
    /// because `settings.*`/`history.*` (and everything else outside that
    /// list) had stayed symmetric by discipline alone, with nothing
    /// enforcing it. Measured before widening the check: 381 English keys,
    /// 381 Japanese, zero gaps in either direction — so this widening finds
    /// nothing new today; it exists to catch the *next* omission, including
    /// the ~16 `settings.*`/`history.*` keys this stage is about to add to
    /// namespaces `FIRST_LEVEL_PREFIXES` never covered.
    #[test]
    fn all_keys_are_localised_in_both_catalogs() {
        let en = en_strings();
        let ja = ja_strings();
        for key in en.keys() {
            assert!(
                ja.contains_key(key),
                "key `{key}` is missing from the Japanese catalog"
            );
        }
        for key in ja.keys() {
            assert!(
                en.contains_key(key),
                "key `{key}` is missing from the English catalog"
            );
        }
    }

    /// Task 144 §3's own catalog test: a template's `{name}` placeholders
    /// are a contract with its call site, so both locales must offer
    /// exactly the same set — a template that gains `{failed}` in English
    /// but not Japanese would silently print the literal `{failed}` in
    /// the Japanese UI instead of failing anywhere else.
    ///
    /// `{n} and {n}` would collect as `{"n"}` (a `HashSet`, not a count),
    /// matching `placeholders::fill`'s own `replacen(..., 1)` limit: a
    /// template never repeats one placeholder name twice, so this check
    /// does not need to either.
    fn placeholder_names(value: &str) -> std::collections::HashSet<&str> {
        let mut names = std::collections::HashSet::new();
        let mut rest = value;
        while let Some(open) = rest.find('{') {
            let Some(close) = rest[open..].find('}') else {
                break;
            };
            names.insert(&rest[open + 1..open + close]);
            rest = &rest[open + close + 1..];
        }
        names
    }

    #[test]
    fn every_templates_placeholders_match_across_both_locales() {
        let en = en_strings();
        let ja = ja_strings();
        for (key, en_value) in en.iter() {
            let Some(ja_value) = ja.get(key) else {
                continue; // `all_keys_are_localised_in_both_catalogs` reports this.
            };
            let en_names = placeholder_names(en_value);
            let ja_names = placeholder_names(ja_value);
            assert_eq!(
                en_names, ja_names,
                "key `{key}` has placeholders {en_names:?} in English but \
                 {ja_names:?} in Japanese -- both locales must name the same set"
            );
        }
    }

    /// RFC-073 D16/Stage 4 item 2: "Check" means only "check for updates" —
    /// every English value that uses the standalone word "Check"/"check"
    /// (not "checking"/"checked"/"checks", read literally as a different
    /// word) must belong to the one meaning D16's three phrases name:
    /// "Check for updates", "Only check for updates", "Ready check". A
    /// value qualifies by containing `"for updates"` or `"ready check"`
    /// (case-insensitive, either substring, anywhere in the value) — not
    /// by exact phrase match alone, since D16's own new text wraps the
    /// phrase ("**Check all projects for updates**" —
    /// `palette.action.check_all`) rather than always repeating it
    /// verbatim.
    ///
    /// Amendment A7 §2 reworded the four values Stage 4 had found and
    /// exempted here (`plain.get_latest.note_uncommitted`,
    /// `plain.empty.welcome_body`, `plain.release.blocker_unreadable`,
    /// `plain.switch.dirty_hint`) — the owner-approved texts no longer use
    /// "check" at all (`note_uncommitted`'s own "only checks for updates" is
    /// the plural/gerund form this test's own word-boundary match
    /// deliberately does not catch, same as "Checking…" elsewhere), so the
    /// exemption list these once needed is gone with them, not merely
    /// emptied.
    ///
    /// RFC-074 Amendment A2 D7 adds a fourth allowed phrase,
    /// `"then get anything new"`: `plain.get_latest.action_check_then_get`
    /// ("Check, then get anything new") is still D16's one meaning — a
    /// `Pull` entry is checked for updates first, and gets anything new
    /// the check finds — just worded by the owner as its own two-clause
    /// sentence rather than wrapping "for updates".
    #[test]
    fn check_means_only_checking_for_updates() {
        let en = en_strings();
        let mut violations = Vec::new();
        for (key, value) in en.iter() {
            let lower = value.to_lowercase();
            let has_check_word = lower
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| w == "check");
            if !has_check_word {
                continue;
            }
            let in_allowed_context = lower.contains("for updates")
                || lower.contains("ready check")
                || lower.contains("then get anything new");
            if !in_allowed_context {
                violations.push(format!("{key} = {value:?}"));
            }
        }
        assert!(
            violations.is_empty(),
            "{} English value(s) use \"Check\"/\"check\" outside \"Check for \
             updates\", \"Only check for updates\" or \"Ready check\":\n{}",
            violations.len(),
            violations.join("\n")
        );
    }

    // -------------------------------------------------------------------
    // RFC-042: catalog integrity guards. Both scan `crates/` source text —
    // regexes over Rust source, not a real parser — which the RFC itself
    // names as a known hazard ("two of my own measurements... came back
    // wrong from regexes over Rust source"). R3: each was proven to fail
    // on a planted violation before being trusted; see the review request
    // for the exact failure message observed.
    // -------------------------------------------------------------------

    /// Recursively collect every `.rs` file under `dir`. No
    /// filesystem-walking dependency exists in this crate, and `crates/` is
    /// under 100 files — small enough that a hand-rolled walk is simpler
    /// than adding one for two tests.
    fn rust_files_under(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut files = Vec::new();
        let Ok(entries) = std::fs::read_dir(dir) else {
            return files;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                files.extend(rust_files_under(&path));
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                files.push(path);
            }
        }
        files
    }

    /// `crates/`, resolved from this crate's own manifest directory —
    /// `knotra-ui` lives at `crates/knotra-ui`, so one `..` reaches it.
    fn crates_dir() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    /// `rust_files_under(crates_dir())` includes this file's own source —
    /// both guards below scan `crates/` for the literal text patterns they
    /// themselves are implemented with (`.t("` and `"...` in their own
    /// doc comments and string literals), so scanning this file finds
    /// those patterns describing themselves, not real call sites. `i18n.rs`
    /// is the catalog's own implementation, never a *consumer* calling
    /// `.t(...)` on itself, so excluding it costs no real coverage.
    /// Confirmed by observing the exact false positives this produced
    /// before the exclusion was added (see the review request).
    fn is_scan_target(path: &std::path::Path) -> bool {
        // Task 144 §4: `catalog_sentence_guard.rs` is the same kind of
        // self-describing exception `i18n.rs` already is above -- its own
        // source contains the literal text `.t("` inside a string literal
        // (`call.contains(".t(")`), which this raw text scan cannot tell
        // apart from a real call site.
        !path.ends_with("i18n.rs") && !path.ends_with("catalog_sentence_guard.rs")
    }

    /// Extract every key named in a literal `.t("key")` call — the form
    /// `state.t("...")`/`self.t("...")` — from `source`. Cannot and does
    /// not try to see dynamically built keys (`err.i18n_key()` and
    /// friends) — RFC-042 D2 accepts that gap explicitly; D3 (the
    /// `debug_assert!` in `Catalog::t`) covers those instead.
    fn literal_t_call_keys(source: &str) -> Vec<&str> {
        let mut keys = Vec::new();
        let mut rest = source;
        while let Some(pos) = rest.find(".t(\"") {
            let after = &rest[pos + 4..];
            let Some(end) = after.find('"') else { break };
            keys.push(&after[..end]);
            rest = &after[end + 1..];
        }
        keys
    }

    #[test]
    fn every_literal_t_call_names_an_existing_key() {
        let en = en_strings();
        let files = rust_files_under(&crates_dir());
        assert!(
            files.len() > 50,
            "found only {} .rs files under crates/ -- path resolution is \
             broken (expected 90+), not that nothing needed checking",
            files.len()
        );

        let mut missing = Vec::new();
        for file in files.iter().filter(|f| is_scan_target(f)) {
            let Ok(source) = std::fs::read_to_string(file) else {
                continue;
            };
            for key in literal_t_call_keys(&source) {
                if !en.contains_key(key) {
                    missing.push(format!("{key} (in {})", file.display()));
                }
            }
        }
        assert!(
            missing.is_empty(),
            "these literal .t(\"...\") calls name a key absent from \
             en_strings(): {missing:?}"
        );
    }

    /// Extract the RHS of every `field = ...;` assignment to `field` from
    /// `source`, bounded by the first depth-0 `;` — not a parser, so
    /// nesting is tracked by counting all of `([{`/`)]}` together rather
    /// than matching bracket types, which is sufficient to find the true
    /// top-level statement terminator without needing to distinguish them.
    fn assignment_rhs<'a>(source: &'a str, field: &str) -> Vec<&'a str> {
        let marker = format!("{field} = ");
        let mut found = Vec::new();
        let mut rest = source;
        while let Some(pos) = rest.find(&marker) {
            let body = &rest[pos + marker.len()..];
            let mut depth = 0i32;
            let mut end = None;
            for (i, c) in body.char_indices() {
                match c {
                    '(' | '{' | '[' => depth += 1,
                    ')' | '}' | ']' => depth -= 1,
                    ';' if depth == 0 => {
                        end = Some(i);
                        break;
                    }
                    _ => {}
                }
            }
            let Some(end) = end else { break };
            found.push(&body[..end]);
            rest = &body[end..];
        }
        found
    }

    #[test]
    fn status_bar_and_settings_save_msg_always_route_through_t() {
        let files = rust_files_under(&crates_dir());
        assert!(
            files.len() > 50,
            "found only {} .rs files under crates/ -- path resolution is \
             broken (expected 90+), not that nothing needed checking",
            files.len()
        );

        let mut violations = Vec::new();
        for file in files.iter().filter(|f| is_scan_target(f)) {
            let Ok(source) = std::fs::read_to_string(file) else {
                continue;
            };
            for field in ["status_bar", "settings_save_msg"] {
                for rhs in assignment_rhs(&source, field) {
                    let has_string_literal = rhs.contains('"');
                    let has_t_call = rhs.contains(".t(");
                    if has_string_literal && !has_t_call {
                        violations.push(format!("{field} in {}: {rhs}", file.display()));
                    }
                }
            }
        }
        assert!(
            violations.is_empty(),
            "these assignments contain a string literal with no `.t(...)` \
             call anywhere in the expression: {violations:?}"
        );
    }

    /// The struct-literal sibling of `assignment_rhs`: extracts the RHS of
    /// every `field: ...,` struct-literal assignment to `field` from
    /// `source`, bounded by the first depth-0 `,` rather than `;`. Needed
    /// because most `skip_reason` writers use struct-literal syntax
    /// (`ProjectOperationResult { skip_reason: ..., .. }`), the form
    /// `assignment_rhs` was not built to bound. Also matches a field
    /// *declaration* (`pub skip_reason: Option<String>,`) — harmless, since
    /// a type has no `.t(` in it and the check below only flags that
    /// substring's presence.
    fn struct_literal_rhs<'a>(source: &'a str, field: &str) -> Vec<&'a str> {
        let marker = format!("{field}: ");
        let mut found = Vec::new();
        let mut rest = source;
        while let Some(pos) = rest.find(&marker) {
            let body = &rest[pos + marker.len()..];
            let mut depth = 0i32;
            let mut end = None;
            for (i, c) in body.char_indices() {
                match c {
                    '(' | '{' | '[' => depth += 1,
                    ')' | '}' | ']' => depth -= 1,
                    ',' if depth == 0 => {
                        end = Some(i);
                        break;
                    }
                    _ => {}
                }
            }
            let Some(end) = end else { break };
            found.push(&body[..end]);
            rest = &body[end..];
        }
        found
    }

    /// RFC-046 D5: the mirror of `status_bar_and_settings_save_msg_always_route_through_t`,
    /// opposite polarity — that test asserts certain fields **must** route
    /// through `t()`; this one asserts `skip_reason` **never** does.
    /// `skip_reason` is a stable `RetryExclusionReason` code (D1), persisted
    /// to disk and reloaded at startup — a `t()` call baked into it would
    /// permanently freeze whatever locale was active at write time into a
    /// user's history (RFC-046's Problem section). Scans both assignment
    /// shapes seen in this codebase: `field = ...;` (`app/sync.rs:49`) and
    /// `field: ...,` (every other writer). No test-file exclusion is
    /// needed — once `tests.rs`'s one prose fixture becomes a code (RFC-046
    /// R8), no test assigns `skip_reason` through `t()` either, so scanning
    /// everything `is_scan_target` already allows is simpler and stricter
    /// than carving out an exception.
    #[test]
    fn skip_reason_never_routes_through_t() {
        let files = rust_files_under(&crates_dir());
        assert!(
            files.len() > 50,
            "found only {} .rs files under crates/ -- path resolution is \
             broken (expected 90+), not that nothing needed checking",
            files.len()
        );

        let mut violations = Vec::new();
        for file in files.iter().filter(|f| is_scan_target(f)) {
            let Ok(source) = std::fs::read_to_string(file) else {
                continue;
            };
            let mut rhs_values = assignment_rhs(&source, "skip_reason");
            rhs_values.extend(struct_literal_rhs(&source, "skip_reason"));
            for rhs in rhs_values {
                if rhs.contains(".t(") {
                    violations.push(format!("skip_reason in {}: {rhs}", file.display()));
                }
            }
        }
        assert!(
            violations.is_empty(),
            "RFC-046 D1: skip_reason must hold a stable RetryExclusionReason \
             code, never rendered text -- these assignments route through \
             `.t(...)`: {violations:?}"
        );
    }

    #[test]
    fn japanese_dashboard_filters_do_not_retain_english_direction_labels() {
        let ja = ja_strings();
        for key in ["filter.behind", "filter.ahead"] {
            let value = ja.get(key).expect("Japanese filter translation");
            assert!(!value.contains("Behind"), "{key} retained English Behind");
            assert!(!value.contains("Ahead"), "{key} retained English Ahead");
        }
    }

    /// `en_strings`/`ja_strings` build their catalog with repeated `m.insert`
    /// calls into a `HashMap`, so a re-inserted key silently overwrites the
    /// earlier value instead of failing to compile or panicking at runtime.
    /// The resolved-map assertions above can't see this class of defect
    /// (they only ever observe the map's, i.e. the *last* insert's, value),
    /// so this test scans the source text directly for a key inserted twice
    /// within the same catalog function. Each function's body is bounded by
    /// its own closing brace (`\n}`), not by the next `fn`, because
    /// `ja_strings` is the last top-level function in the file — bounding on
    /// `\nfn ` would run to end-of-file and misattribute duplicates found
    /// inside this test module to `ja_strings`.
    #[test]
    fn catalog_functions_insert_each_key_only_once() {
        let source = include_str!("i18n.rs");
        for fn_name in ["en_strings", "ja_strings"] {
            let marker = format!("fn {fn_name}(");
            let start = source
                .find(&marker)
                .unwrap_or_else(|| panic!("could not locate fn {fn_name}"));
            let body = &source[start..];
            let body = &body[..body.find("\n}").unwrap_or(body.len())];
            if fn_name == "ja_strings" {
                assert!(
                    !body.contains("mod tests"),
                    "ja_strings body escaped its function"
                );
            }

            let mut seen = std::collections::HashSet::new();
            let mut duplicates = Vec::new();
            let mut rest = body;
            while let Some(pos) = rest.find("m.insert(") {
                rest = &rest[pos + "m.insert(".len()..];
                if let Some(key) = rest
                    .trim_start()
                    .strip_prefix('"')
                    .and_then(|after_quote| after_quote.find('"').map(|end| &after_quote[..end]))
                    && !seen.insert(key)
                {
                    duplicates.push(key.to_owned());
                }
            }

            assert!(
                duplicates.is_empty(),
                "{fn_name} inserts these keys more than once: {duplicates:?}"
            );
        }
    }
}

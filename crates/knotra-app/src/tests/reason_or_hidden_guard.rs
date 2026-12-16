//! RFC-033 Amendment A1 handoff §2 R1: "Every unavailable control says why,
//! or is hidden." A guard in the shape of `danger_control_ids_guard.rs`: a
//! scan of every disabled-capable call site under `src/view/`, now checked
//! **individually** (RFC-033 Amendment A2/A3, H2/H3) rather than only by a
//! hand-reviewed total count — Review 360 H3's own finding: a count can go
//! on being right by coincidence (one site lost, a different one gained)
//! long after the review behind it has gone stale, and nothing short of
//! rereading the whole module doc by eye would ever catch that.
//!
//! **The scan**, run over every `.rs` file under `src/view/` with each
//! file's own `mod tests` (and everything after it) cut off first — the
//! same convention every file in this tree follows, so the one real
//! `#[cfg(test)]` module always sits at the end — for a construction site
//! of any of: `on_press_maybe(`, `on_submit_maybe(`, `secondary_control_
//! maybe(`, `primary_control_maybe(`, `danger_control_maybe(`,
//! `ghost_control_maybe(`, `reasoned_control_maybe(`.
//!
//! Every site is checked one of two ways:
//! - **On `reasoned_control_maybe` itself** — reasoned by construction
//!   (Review 355's own R1 ask is satisfied by the function's own shape),
//!   needs nothing further. Six real sites today: `detail_panel.rs`
//!   (`fetch_btn`), `shell.rs` (the switcher's active-workspace row),
//!   `dashboard/toolbar.rs` (`toolbar_get_latest`), `conflict.rs` (editor,
//!   merge tool), `freezer.rs` (`share_action`).
//! - **Everything else** — one of the six bare `_maybe` builders, each
//!   needing a reason that lives somewhere other than its own call —
//!   must appear in [`ALLOW_LIST`] below, named by file and identity, with
//!   a category this module's own
//!   [`tests::every_disableable_call_site_is_reasoned_or_allow_listed`]
//!   checks is one it actually recognizes. A new, unlisted site fails
//!   loudly there, naming the exact file and identity the scan found — not
//!   a count drifting by one with no further clue which site moved.
//!
//! **Categories**, and why each one is not a R1 violation:
//! - `"reasoned-via-dialog-footer"` — the bare button's own `reason`
//!   parameter is always `None` (an `R3:` comment at the call site says
//!   so); the real reason goes to `dialog_footer`'s single `reason` slot
//!   instead, so a reasoned button is never alone taller than its
//!   siblings (RFC-033 Amendment A1's own fix for this). Structurally
//!   reasoned, just not through `reasoned_control_maybe` itself:
//!   `workspace_manager.rs` (`confirm`, `confirm_delete`), `add_project_
//!   modal.rs` (`next`, `add`, `search_add`), `changelog.rs` (`generate`),
//!   `context_switch.rs` (`confirm`), `conflict.rs` (`stop_this_fix`,
//!   `done_close`), `freezer.rs` (`check_readiness`, `save`), `smart_
//!   pull.rs` (`review_retry`, `start`). This module's own prior text
//!   called two of these ("`confirm_shows_reason`", "`start_btn`")
//!   hand-rolled; rereading each one's own `R3:` comment directly (not
//!   trusting that prose) found the same dialog_footer-routed shape as
//!   every sibling in this bucket, so both are recategorized here.
//! - `"hand-rolled"` — the same `column![control, text(reason)]` shape
//!   `reasoned_control_maybe` itself builds, kept local to its own call
//!   site instead: `settings.rs` (`remove_btn`), `selection_bar.rs` (all
//!   four — one shared contextual line per cause, not four repeated
//!   ones), `context_switch.rs` (`candidate_btn`), `command_palette.rs`
//!   (`result_item`'s own row button), `activity_strip.rs` (`retry` — its
//!   reason is collected and rendered on its own line below the row,
//!   never pushed into the row itself, Task 142/b/19), `dashboard/
//!   toolbar.rs` (`select_mode_button`, reproducing `reasoned`'s own
//!   composition by its own doc comment). The last two were not named in
//!   this module's prior text at all — found only by rereading every real
//!   site rather than trusting the existing prose, the exact thing H3
//!   exists to make automatic.
//!
//!   RFC-033 Amendment A6, K1: `shell.rs`'s `switcher::delete` was listed
//!   here by Amendment A4/J2, reasoning a disabled state the switcher can
//!   never actually reach (the switcher only exists with two or more
//!   workspaces, and that is `can_delete`'s own condition). It is a plain
//!   `danger_control` now, not a `danger_control_maybe`, so it is no
//!   longer a disableable call site at all and needs no entry here.
//! - `"exempt-unreachable"` — never actually reachable with `None` today,
//!   read at the call site, not assumed from the function's own generic
//!   `_maybe` signature: `settings.rs` (`rename_btn`, `add_workspace`),
//!   `shell.rs` (`icon_control_with_tooltip`, `header_icon_control` — both
//!   generic builders; every real caller in the header bar passes a bare
//!   `Message`, never a conditional, so these are named by their own
//!   function, not a caller-supplied `Id` that differs per call and is
//!   not the relevant fact here).
//! - `"exempt-not-visible"` — not a drawn, visibly-disabled control at
//!   all: `command_palette.rs`'s own `on_submit_maybe` on the query field
//!   (submits whatever is highlighted; nothing to explain when nothing
//!   is — Enter is simply a no-op).
//! - `"exempt-self-evident"` — the control's own already-selected or
//!   already-explained look *is* the reason, the same as a pressed radio
//!   button never explaining itself in text: `smart_pull.rs`'s disposition
//!   toggle (`pick_disposition_btn`), `changelog.rs`'s project-toggle rows
//!   (disabled only while `Collecting`, the same read-only-during-submit
//!   convention no field anywhere else narrates either), `freezer.rs`'s
//!   `done_close` (disabled exactly while `push_is_running`, the same
//!   condition that already puts "Sharing…" on screen in the same
//!   breath).
//! - `"exempt-prior-decision"` — a prior, deliberate decision this
//!   amendment does not reopen: `dashboard/row.rs`'s per-row action
//!   (RFC-035 R13/Handoff 030 §6.2) — many rows on screen at once would
//!   each repeat the same "Busy" text, so none of them say it.
//!
//! **RFC-033 Amendment A2/A3's H3 only counted sites; it never checked
//! them (Review 362 J1).** A `reasoned_control_maybe` site's own reason
//! could be deleted (set to the literal `None`) and every guard still
//! passed, since the count was unchanged — the same class of gap H3
//! itself replaced a bare total with a per-site check to close. Amendment
//! A4 §1 closes the other half:
//! - **every real `reasoned_control_maybe(` site's own fourth argument**
//!   (its `reason`) must not be the literal text `None` — found by
//!   parsing the call's own argument list (bracket-depth-aware, skipping
//!   string-literal contents, so a reason string's own punctuation is
//!   never mistaken for Rust syntax), not by trusting that a reason is
//!   there because the function signature accepts one. A site whose
//!   argument list cannot be parsed this way fails loudly, naming the
//!   file and line, rather than silently passing;
//! - **every `"reasoned-via-dialog-footer"` entry's own control** must
//!   sit inside, or be passed by name shortly after, a real
//!   `dialog_footer(` call whose own fifth argument (its `reason`) is
//!   likewise not the literal `None`. Two real shapes exist today: the
//!   control built inline as `dialog_footer`'s own third/fourth argument
//!   (`conflict.rs`'s `done_close`, `smart_pull.rs`'s `review_retry`), and
//!   the control built as a local a few lines before its own
//!   `dialog_footer(...)` call (every other entry in this category) —
//!   both confirmed directly against every one of the 13 real sites
//!   before this check was written, not assumed from one example.
//!
//! Text-scanning, not a real parser — the same tradeoff
//! `danger_control_ids_guard.rs` and `dialog_footer_order_guard.rs`
//! already accept. `#[cfg(test)]`-only.

#[cfg(test)]
mod tests;

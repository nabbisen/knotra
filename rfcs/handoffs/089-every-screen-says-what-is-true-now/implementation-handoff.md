# RFC-089 — implementation handoff

Implements [RFC-089](../../accepted/089-every-screen-says-what-is-true-now.md), D1 to D9. Issued
2026-12-30. **Immutable.** For 0.39.0.

**Order:** first RFC-084's `every-screen-drawn-on-demand` Amendment A1, then this. The pictures at the
end of this work need the corrected catalogue.

**Three commits, one report:** words and state (§1), signs and layout (§2), the Jujutsu command (§3).
§3 has a condition of its own and must not hold back §1 and §2.

The RFC holds every text. Copy the texts from it exactly, in both languages. If one does not fit or is
not true in some state, stop and report. Do not write another.

## 1. Words and state

- **D1, a stopped search.** `SearchOutcome`'s `is_empty()` looks only at the projects, so
  `add_project_modal.rs` takes the empty branch and loses `stopped` and `unreadable`. In that branch,
  choose the sentence by `stopped`, and list the unreadable folders with the same code as the branch
  that found something. `stopped_user` and `stopped_limit` stay for a search that found something.
- **D2, "current".** A new key for the workspace menu (`shell.rs`, `switcher_menu`). It stops sharing
  `plain.switch.reason_current`. Correct the comment there that explains the sharing. In both lists the
  reason starts at the name's left edge.
- **D3, Change work area** (`context_switch.rs`).
  - Confirmation: `{target}` is the name shown on the line above it.
  - Failure: when the result has a recovery sentence, the sign stands beside that sentence, and the
    title and the target's line are gone. With no recovery sentence, the title and `failed_hint` stay.
  - `plain.no_next_step` has other users. Remove the key only if none is left.
- **D4, instructions.** Delete `plain.switch.loading_hint` if nothing uses it. In `conflict.rs`, show
  `plain.resolve.instruction` only while the sheet lists files. Today's condition names the states that
  hide it; name the state that shows it, so a new state does not show it by accident.
- **D5, undoing.** The four `history.*` keys, `plain.release.saving_hint` and
  `plain.activity.retry_freeze_again`. Keys keep their names.
  - **Copy log does not change.** It has its own `label_en`. Pin that with a test.
  - `retry_freeze_again` is shown for a release point and for its undoing. Check that the sentence is
    true for both.
- **D8, Settings.** `settings_button_el` looks current on Settings, at all three header widths. Use the
  same style as `nav_control_el`. `icon_control_with_tooltip` has no such state; give it one, and leave
  its other callers as they are.
- **D9, a project's details.** `state.screen` is set in three places: `Message::Navigate`, the result
  strip's Show details (`app/activity.rs`), and search focus (`app/focus_ops.rs`). The second leaves the
  dashboard without `Navigate`, so it also skips what `Navigate` closes. **Give screen changes one
  function,** and close the details, the Arrange list and Settings' lists there. The palette's project
  entry goes to the dashboard and opens the details. Focus follows today's rules: into the details when
  they open, and never left on something that is gone.

## 2. Signs and layout

- **D6, signs.** Use `checkbox_control`, `status_badge` and the icons in `widget/icon.rs`. The typed
  signs in view code today:

  | Where | Sign |
  |---|---|
  | `command_palette.rs` 135-137 | `⚡` `⎇` `⊞` |
  | `selection_bar.rs` 55 | `✓` |
  | `overlays/smart_pull.rs` 449 | `○` |
  | `overlays/freezer.rs` 683 | `⚠` |
  | `overlays/changelog.rs` 269 | `☑` `☐` |

  - The palette needs one icon for a project and one for a workspace. An action has none, and its name
    starts where the others start.
  - Generate notes: the checkbox keeps its id, its Tab order, and Space and Enter as today.
  - `selected_count_line` returns the words only. The sign is drawn beside them.
- **D7, indents.** `history.rs` 457, 534, 593, 632; `smart_pull.rs` 736; `context_switch.rs` 402. Use
  padding on the line's container, so a wrapped line keeps its indent. History's commands lose `$`.
- **D7, the release window.** `continuation_line` takes the full width under the project's name.
- **Leave alone:** History's Copy log text (`history.rs` 725-744, and the `glyph` field it reads). It is
  text for other tools.
- **The guard.** One test reads the view code of `knotra-app` and `knotra-ui`. It fails on a typed sign,
  and on a string literal that starts with two or more spaces. It ignores comments and tests. Copy log
  is its only exception, by function name. "·", "…", "—" and "→" are text, not signs. Show the guard
  failing on one planted case of each kind.

## 3. The Jujutsu command

RFC-080 requires that a command knotra shows runs where it is pasted, from any folder. Today's
`` `jj resolve <path>` `` runs only inside the project, and does not quote the path.

- Build it with `jj_command_line`, in `knotra-vcs`: `jj -R <folder> resolve <file>`, with the file's
  full path. Show it with `command_copy_row`, under "Finish with:", with an id for each row.
- **Prove it with a real `jj`,** in a throwaway repository with its own `HOME` and `JJ_CONFIG`: run the
  built command from another folder, for a file with an ordinary name, one with a space, and one with
  parentheses. Jujutsu reads this argument as an expression, so a quoted name can still be misread.
- **If you have no `jj`, or a name fails: stop this commit only,** and report what you saw. Do not
  install `jj` on the owner's machine. §1 and §2 are filed without it.
- `docs/src/guide/resolve_conflicts.md`, "Jujutsu's difference", then shows the new command and Copy.

## 4. Documents, in the commit that makes them false

- `docs/src/guide/save_release_point.md`: the two result rows, and "automatic rollback".
- `docs/src/reference/glossary.md`: the two rows, in both languages.
- `docs/src/contributing/ui-ux-handoff.md`: the state words, and the other retired words.
- `docs/src/guide/change_work_area.md`: the confirmation says what will change.
- Search `README.md` and `docs/` for each retired word. Open each match before you change it: a sentence
  about how knotra works may keep "atomically".
- `CHANGELOG.md`, Unreleased: short entries for what a user sees. Not one for each D.

## 5. Tests

As the RFC lists them. Also:

- D9: leave the dashboard by each way there is, including the strip's Show details, and see the details
  closed.
- D3 and D4: test every phase by the sentences shown **and** not shown.
- Drive each named case. Reading the diff is not a test.

The existing guards (small windows, zoom, sentences, jargon, danger ids, squeeze) stay as strict as they
are. If one must change, say so in the report.

## 6. Checks and report

- Local: format, then clippy and tests of the changed crates only. CI runs the full matrix. Name the run
  once it has finished, and the jobs that ran.
- Draw both settings again with RFC-084's command into a new folder beside the earlier ones. The
  pictures are not committed.
- **Read every changed screen once in both languages, at 100 % and 150 %.** In the report, list each
  picture beside the D it proves. Say what is on the picture, not what should be.
- Inspect each picture for paths, names and times before you file it.
- The checkout is shared: no `git stash` in any worktree, no `git reset`, no file moves. A baseline comes
  from a scratch worktree with its own target folder. Commit only your own paths. Messages cite
  "RFC-089". No AI attribution.

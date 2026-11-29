# RFC-076 handoff — Stage 2: the dialog

RFC: `rfcs/accepted/076-add-a-folder-of-projects.md` (D1, D3, D4, D5, D7). Read it first, and
Review 332. Stage 1 (`af8c433`) gave `knotra_vcs::scan`: `project_kind_at`, `scan_for_projects`,
`same_folder`.

**Start now.** Baseline: `origin/main`. **Two commits** (§0, then the rest), one review request.
No version change, no release preparation. **No CHANGELOG entry and no guide change yet:** stage 3
writes both, with Undo. 0.37.0 is not prepared between stages 2 and 3.

**This handoff is immutable.**

## 0. Commit 1 — stage 1's Windows test, and a guard that sees every platform

Review 332 §1: `scan.rs`'s Windows-only junction test calls `std::process::Command::new`, which
`clippy.toml` forbids outside `knotra_vcs::process::host_command`. Clippy runs only on Linux, so
code under `#[cfg(windows)]` is never linted, and the call went unseen.

- **Make the junction with `crate::process::host_command("cmd", None)`.** No `#[allow]`.
- **Add a guard that does not depend on the platform:** a text-scanning test, like the
  suppressions guard, over every `.rs` file in the workspace (`src/` and `tests/`, all crates,
  any `cfg`). It fails if `Command::new` appears in any file other than:
  - `knotra-vcs/src/process.rs` (the one sanctioned call);
  - files carrying a file-level `#![allow(clippy::disallowed_methods)]` that the suppressions
    guard already tracks (today: `knotra-vcs/tests/git_integration.rs`).

  Ignore comments and doc comments. Show it **failing first**, on stage 1's code, before the fix.
- The suppression map stays at 6.

## 1. One entry, two outcomes (D1)

- After a folder is chosen, whether by **Choose folder** or by typing the path and **Next**:
  - **a project** (`project_kind_at`) → today's name step;
  - **not a project** → the search, with the line "This folder is not a project. Looking inside
    it…".
- **The single add refuses a duplicate (D4):** if `same_folder` matches a project already in the
  workspace, the name step shows "This folder is already in this workspace." and offers no
  **Add project**.
- **`AddProjectConfirmed` checks again** before adding, so no other path can add a duplicate.

## 2. The search, off the interface thread (D2, D3)

- Run `scan_for_projects` on a blocking thread, with `ScanLimits::default()`, and a cancellation
  flag that the dialog owns.
- **Progress:** "Projects found: n". Send it no more often than the screen can use, throttled, so a
  fast search cannot flood the update loop. Say how you throttle it.
- **Stop** sets the flag. The list then shows what was found, with "Stopped. Showing what was found
  so far."
- **Closing the dialog** (Cancel, ×, Escape) during a search sets the flag too, and adds nothing.
  A search result that arrives after the dialog has closed, or after a new search began, is
  **dropped**. Tag each search, and test it.

## 3. The list (D3, D4, D5)

As the RFC says:

- **title:** "Projects in this folder";
- **the reassurance line**;
- **one row per project found:**
  - a tick, on by default;
  - the name (§4);
  - the folder, **relative to the chosen one**;
  - Git or Jujutsu, using the existing words for each;
- **projects already in the workspace** (`same_folder`): shown, with no tick, marked "Already
  added";
- **unreadable folders:** "Couldn't read: n folders", with each folder listed **relative to the
  chosen one**;
- **stopped early:** the user's line, or "Stopped after 100,000 folders. Choose a smaller folder to
  search all of it." for either limit;
- **nothing found:** "No projects found in this folder.", with **Back** to choose another;
- **"All":** ticks or unticks every project that can be added;
- **the button:** "Add projects (n)", n being the ticked count. With n = 0 it is unavailable, with
  "Choose at least one project." (`plain.disabled.choose_one`);
- **a long list scrolls inside the dialog.** The title, the reassurance line and the buttons stay
  in view.

**Two notes from Review 332, decided:**

- On the project-limit line: the RFC gives one line for "stopped by D2's limit". Use it for both
  limits. It names the folder count, and "Choose a smaller folder" is the right advice for either.
- If the search returns only projects that are already added, it is not "nothing found": show the
  list, with every row "Already added" and the button unavailable.

## 4. Names (D5)

- A name is the folder's name.
- If it matches another project being added, **or** a project already in the workspace, it gains
  its parent folder in brackets: "api (team-a)". If two still match, the bracket holds as many
  parent folders as it takes to tell them apart: "api (x/team-a)". **Names already in the
  workspace never change.**
- One function computes all the names, and is tested on its own.

## 5. Adding

- Adding the ticked projects saves the workspace **once** and refreshes **once** (D6's first half;
  Undo is stage 3).
- The dialog closes. `last_project_parent` is remembered as the chosen folder itself, since the user
  will most likely look there again.
- Each project's path is stored as found (the chosen folder joined with its relative path), not
  canonicalised. The user sees the paths they chose.

## 6. The keyboard (D7, RFC-075)

- **Ids in `view/ids.rs`, under `add_project`:** Stop; All; Add projects; Back; and each project's
  tick, built from its relative path.
- **Focus:**
  - when the list appears, focus goes to "All" (its first control);
  - while searching, to **Stop**;
  - on close, it returns to the control that opened the dialog, as today.
- **Escape:** closes, stopping any search (§2).
- Every new control is reachable by Tab, in reading order. Disabled controls join the page's
  `reserved` list while drawn.

## 7. The texts

The thirteen accepted texts below, exactly, in both catalogs. The fourteenth, D6's notice, is
stage 3's.

- "This folder is not a project. Looking inside it…"
- "Projects found: 12"
- "Stop"
- "Projects in this folder"
- the reassurance line
- "Add projects (3)"
- "Already added"
- "Couldn't read: 2 folders"
- "Stopped. Showing what was found so far."
- "Stopped after 100,000 folders. Choose a smaller folder to search all of it."
- "No projects found in this folder."
- "All"
- "This folder is already in this workspace."

Rules:

- **English singular:** "Couldn't read: 1 folder", but "2 folders". This is the only text whose
  noun follows the number. Add a singular key for it; Japanese has one form. The others put the
  number after a colon or in brackets, so they need none.
- **Numbers are composed**, never part of a key. Test the rendered text exactly, for 1, 2 and 12,
  in both languages, as Task 130 did. The limit's "100,000" comes from `ScanLimits::default()`,
  formatted with a thousands separator in both languages, never typed into the catalog.
- **Guards:** add "Stop", "All" and "Add projects (n)" to the label guard. Add the reassurance line
  and the two stop lines to Task 122's description guard, if they can wrap.

## 8. Tests

Through the real message path, with fixture folders under an absolute temporary root (stage 1's
`assert_safe_root` rule):

| Case | Expect |
|---|---|
| Choose a project folder | the name step, as today |
| Choose it again when it is already in the workspace; also via `./` | "This folder is already in this workspace.", no **Add project** |
| Choose a folder holding three projects, one already added, one unreadable (Unix) | searching line, then the list: two ticked, one "Already added", "Couldn't read: 1 folder", "Add projects (2)" |
| Untick all | button unavailable, with its reason |
| Add | two projects added, one save, one refresh, names per §4 |
| Name collisions, within the list and with the workspace | §4's names; existing names unchanged |
| Stop during a search | the user's stopped line, with partial results |
| Close during a search, then the result arrives | dropped; nothing added |
| A second search while the first is still running | only the second's result is shown |
| Nothing found | its line, and **Back** |
| Keyboard: Tab order, entry focus, Escape during a search, return focus | as §6 |

## 9. Captures

By the owner's GUI rules: Task 108's session with a settle delay; the same script before
(`origin/main`) and after; every XDG folder isolated; every path, name and time read; PNG chunks
audited.

| # | Question | Worst case | Baseline |
|---|---|---|---|
| C1 | Is it clear what was found, what is already there, and what will be added? | Japanese, 150 %, Light: a folder with four projects, one already added, one unreadable | `origin/main` with the same folder typed in: it goes to the name step for the folder itself |
| C2 | The same, in English | English, 100 %, Light | — |

**The fixture folder appears on screen** (the chosen folder, and the relative paths). Build it under
`/tmp` with neutral names (e.g. `/tmp/knotra-demo-src/team-a/api`). **Read every path shown:** no
home folder, no user name. Type the path into the field: the system's folder picker cannot be
driven in the session.

## 10. Report

- §0: the guard's failing output, then passing.
- §2: how progress is throttled, and how a stale result is dropped.
- §4: the naming function and its tests.
- The texts as rendered (EN/JA, 1/2/12).
- The tests; the captures, with the privacy inspection.
- Gates on `+1.95`, with each crate's counts and their sum, **pasted**.
- **CI's result once the run has finished, with its run id.**
- knotra's status, reflog (pasted) and `git worktree list`.

# RFC-076 - Add a folder of projects in one step

| Field | Value |
|---|---|
| Status | Implemented (main: af8c433, 08acc55, 8ac6098, 37286dd, ca64e0d, aacb6d1, 22dd022, 9c2aded, 01c6234), with Amendment A1 |
| Priority | High - adding twenty projects takes twenty trips through the same dialog (issue #4) |
| Effort | Medium - one search function with its limits, one list in the existing dialog, one undo |
| Target | 0.37.0 |
| Related files | `crates/knotra-vcs/src/vcs/adapter.rs` (`detect_vcs_kind`, `repo_exists`), new `crates/knotra-vcs/src/scan.rs`, `crates/knotra-app/src/app/workspace.rs` (`AddProject*`, `BrowsePath*`), `crates/knotra-app/src/state.rs` (`AddProjectDialog`, `AddProjectStep`), the add-project view, `crates/knotra-ui/src/i18n.rs`, `docs/src/guide/dashboard.md`, `docs/src/quickstart.md`, `README.md` |
| Related | Issue #4 ("dashboard: scan recursively"); Review 258 (its safety condition); Review 315 §3; Review 327 §3; RFC-074 (one step, for updating); RFC-075 (keyboard); RFC-073 (calm) |

## Summary

Today a project is added one at a time: choose a folder, name it, add it. Someone with twenty
projects under `~/src` does that twenty times.

With this RFC, choosing a folder that is **not** itself a project makes knotra look inside it,
**show what it found, and add nothing until the user says so.** It is the same "Add project
folder", with no second command to tell apart.

Two gaps in today's flow are closed on the way: the same folder can be added twice, and a folder
that is not a project can be added at all.

## Problem

- **P1. One at a time.** `AddProjectConfirmed` adds exactly one folder. There is no way to add the
  projects under a folder together.
- **P2. Duplicates.** `Workspace::add_project` pushes without checking. Choosing the same folder
  twice adds it twice: two rows, both refreshed, both acted on by "Get latest safely".
- **P3. Not a project.** A folder with neither `.git` nor `.jj` is added like any other. It then
  shows as a project knotra cannot read.

## Design

### D1. One entry, two outcomes

"Add project folder" stays the only command for adding: the dashboard's, the welcome screen's and
the command palette's. After a folder is chosen:

- **If it is a project** (D2's test), the flow is today's: name it, add it.
- **If it is not**, knotra says so and looks inside it (D2), then shows what it found (D3).

The user never chooses between "add" and "scan". The folder decides, and the screen says which
happened.

### D2. Looking inside a folder: what counts, and the limits

**A project** is a folder that has `.git` (a folder or a file, so linked worktrees count) or a
`.jj` folder. That is the test knotra already uses (`detect_vcs_kind`, `repo_exists`). It becomes
**one function in `knotra-vcs`**, used by both the search and the single add, so they cannot
disagree.

**The search:**

- **does not look inside a project.** Submodules and clones nested inside a project are not listed
  on their own; their parent project is;
- **never enters a link:** no symbolic link or Windows junction is followed, so it cannot leave the
  chosen folder or go round a loop;
- **skips hidden folders:** names starting with `.`, and on Windows, folders marked hidden. This
  keeps caches such as `~/.cargo` out;
- **goes at most 5 folders deep** below the chosen one, enough for
  `~/go/src/github.com/org/project`;
- **keeps going past a folder it cannot read.** It counts such folders and lists them (D3);
- **stops by itself after 100,000 folders or 1,000 projects found,** and says so (D3). Choosing a
  whole disk cannot hang knotra;
- **runs off the interface thread, and can be stopped.** "Stop" keeps what was found so far;
- **reads the file system only.** No process is started, and nothing is written.

These are fixed rules, not settings (RFC-073's calm). Each has a test.

### D3. What it found, before anything is added

The list shows:

- **every project found,** each with:
  - a tick, on by default;
  - its name (D5);
  - its folder, relative to the chosen one;
  - Git or Jujutsu;
- **projects the workspace already has:** shown, with no tick, marked "Already added" (D4);
- **folders it could not read:** a count, with their folders listed;
- **if the search stopped early,** by the user or by D2's limit: a line saying so.

Also:

- One line says that **adding only records where the folders are; nothing inside them changes.**
- The button adds the ticked projects and carries their count. With none ticked it is unavailable,
  with the existing reason "Choose at least one project."
- If nothing was found: a plain line saying so, and the way back to choose another folder.
- A long list scrolls inside the dialog. One "All" tick ticks or unticks every project that can be
  added.

### D4. A folder is added only once

- Before adding, knotra compares each folder with the workspace's, **as the file system resolves
  them** (canonical paths), so `~/src/a` and `/home/me/src/./a` are one folder.
- **In the single add:** a folder already in the workspace says so, and offers no "Add".
- **In the list:** it is shown as "Already added", with no tick (D3).
- If a path cannot be resolved (for example, the folder is gone), it is compared as written.

### D5. Names

- A project's name is its folder's name, as in today's single add.
- **When two projects would share a name,** in the list or with the workspace, each such name
  gains its parent folder in brackets, e.g. "api (team-a)" and "api (team-b)". Two dashboard rows
  never read the same.
- The single add keeps its name field.

### D6. One step to undo

Adding from the list saves the workspace once and refreshes once. A notice then says how many were
added, with **"Undo"**, which removes exactly those projects. It works like the existing undo for
removing a project, so it needs no new kind of control.

### D7. The keyboard (RFC-075)

- Every new control has an id in `view/ids.rs`. Each project's tick is built from its path.
- When the list appears, focus goes to its first control. When the dialog closes, focus returns
  to the control that opened it, as today.
- **Escape** closes the dialog. If a search is running, it is stopped and nothing is added.
- "Stop" is reachable from the keyboard while the search runs.

### D8. The guide

Per the rule set after 0.36.0 (Review 327 §2), this RFC's last stage updates the pages it makes
false:

- `docs/src/guide/dashboard.md` (adding projects);
- `docs/src/quickstart.md`;
- `README.md`.

Each changed sentence is checked against the code.

## Texts for the owner

All new. Proposed below; **the owner's wording is final.** Numbers are composed in the catalog's
usual way: the number is never part of a key.

| Where | English | Japanese |
|---|---|---|
| D1, a non-project folder | This folder is not a project. Looking inside it… | このフォルダーはプロジェクトではありません。中を探しています… |
| D2, progress | Projects found: 12 | 見つかったプロジェクト: 12 件 |
| D2, the stop button | Stop | 中止 |
| D3, the list's title | Projects in this folder | このフォルダー内のプロジェクト |
| D3, the reassurance | knotra only records where these folders are. Nothing inside them changes. | knotra はフォルダーの場所を記録するだけです。フォルダーの中身は変わりません。 |
| D3, the add button | Add projects (3) | プロジェクトを追加（3 件） |
| D3/D4, already in the workspace | Already added | 追加済み |
| D3, unreadable folders | Couldn't read: 2 folders | 読み取れなかったフォルダー: 2 件 |
| D3, stopped by the user | Stopped. Showing what was found so far. | 中止しました。それまでに見つかったものを表示しています。 |
| D3, stopped by D2's limit | Stopped after 100,000 folders. Choose a smaller folder to search all of it. | 100,000 フォルダーで検索を止めました。すべてを探すには、より小さいフォルダーを選んでください。 |
| D3, nothing found | No projects found in this folder. | このフォルダーにプロジェクトは見つかりませんでした。 |
| D3, the "All" tick | All | すべて |
| D4, the single add | This folder is already in this workspace. | このフォルダーはすでにこのワークスペースにあります。 |
| D6, the notice | Projects added: 12 | 追加したプロジェクト: 12 件 |

Reused, unchanged: "Choose at least one project." (`plain.disabled.choose_one`), "Undo"
(`plain.undo.undo`), "Back", "Cancel", "Choose folder".

## Requirements

- R1. D2's rules, each tested on real folders built under an absolute temporary root:
  - nested project, submodule (`.git` file), linked worktree, `.jj`;
  - a symbolic-link loop; on Windows CI, a junction;
  - a hidden folder;
  - depth 5 found and depth 6 not;
  - an unreadable folder (Unix permissions);
  - both stop limits;
  - Stop keeping partial results.
- R2. D1: a project folder goes to the name step; a non-project folder goes to the search.
- R3. D3: the list's contents; ticks; the count on the button; the unavailable reason; nothing
  found; already added.
- R4. D4: duplicates refused in both paths, by canonical path, with a test for `./` and for a
  symbolic link to a folder already in the workspace.
- R5. D5's names: no two rows share a name after adding.
- R6. D6: one save, one refresh; Undo removes exactly the added projects.
- R7. D7: ids, entry and return, Escape during a search, through the real key path.
- R8. The texts exactly as approved, in both catalogs; the label guard and the description guard
  cover them.
- R9. D8: the guide.

## Acceptance

- Choosing `~/src` with twenty projects shows twenty, ticked. One press adds them all. One press
  of "Undo" takes them all back.
- Nothing is added that the user did not see in the list.
- The same folder can never be in a workspace twice.

## Stages

1. **The search, in `knotra-vcs`** (D2, and D4's comparison), with R1 and R4's tests. No interface.
2. **The dialog** (D1, D3, D4, D5, D7), with captures by the owner's GUI rules: the list with an
   "Already added" row and an unreadable folder, in English and Japanese, worst case Japanese 150 %.
3. **Undo and the guide** (D6, D8).

Each stage has its own handoff and review.

## Out of scope

- Watching a folder for new projects later. Adding stays something the user does.
- Searching more than one folder at a time.
- Renaming projects.
- Removing several projects at once.

## Decided

**Accepted by the owner, 2026-11-29,** as written, with every text in "Texts for the owner" as
proposed.

## Amendment A1 (2026-11-30): a folder is shown only when it tells something

Found in stage 3's captures (Review 334 §2), and decided by the owner's standard ("for users not
to be confused").

- **The problem:** D3 shows each project's name and its folder side by side. Usually they are the
  same text, so the list reads `alpha  alpha  Git`, as if something were repeated by mistake.
- **The change:** a row shows its folder **only when the folder's text differs from the row's
  name**: a nested folder, a name widened by D5, or an already-added project with its own name.
  When shown, the folder is secondary text. No new words.

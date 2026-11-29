# RFC-076 handoff — Stage 3: stage 2's evidence, Undo, and the guide

RFC: `rfcs/accepted/076-add-a-folder-of-projects.md` (D6, D8). Read it first, and Review 333.

**Start now.** Baseline: `origin/main` (`ca64e0d` or later). **Three commits** (§0, §1-§2,
§3-§4), one review request. No version change, no release preparation.

**This handoff is immutable.**

## 0. Commit 1 — what stage 2 left: its keyboard tests and its captures

Stage 2's handoff required both. Review 333 §2 explains why neither can be skipped.

**Tests, through `keyboard_acceptance.rs`'s real key path** (a disk fixture under an absolute
temporary root, `assert_safe_root`):

- **Tab order in a populated list:** forward and backward, wrapping, in reading order. Every
  tick, "All", "Add projects (n)", Back and Cancel are each reached once. An "Already added" row
  has no tick, so Tab does not stop on it.
- **Return focus:** closing the dialog (Cancel, ×, Escape), after the list has been shown, returns
  focus to the control that opened it.
- **Disabled "Add projects (0)":** it stays in Tab order or joins `reserved`, whichever RFC-075's
  rule for a disabled control with a reason says. Say which, and why.

**Captures C1 and C2** (stage 2 §9, unchanged), and **C3**:

| # | Question | Worst case | Baseline |
|---|---|---|---|
| C1 | Is it clear what was found, what is already there, and what will be added? | Japanese, 150 %, Light: four projects, one already added, one unreadable | `origin/main` before `8ac6098`, the same folder typed in |
| C2 | The same, in English | English, 100 %, Light | — |
| C3 | Did `surface()`'s new body width change any other dialog? | English, 100 %, Light: **every dialog drawn through `surface()`**, enumerated by grep, each in its usual state | the same dialogs at `08acc55` (before `ca64e0d`) |

**Method:**

- **The live session first** (Task 108's `gui-session.sh`): settle delay, every XDG folder
  isolated, one instance. Load was high on 2026-11-29. Check `uptime` and report it, and try when
  the 1-minute load is under 2.
- **If the live session still fails** after three clean attempts, use **the headless level**
  (Task 108 A1, `headless.rs`): render the real view through `Simulator` and write the PNG
  (`snapshot(..).matches_image(..)`, as `headless_probe.rs` does). Use the same fonts as CI, at the
  same logical size and zoom. **Say which level each image is.** A headless image is real
  rendering of the real view. It cannot show the window manager or the system's own folder
  picker, and neither matters here.
- **C3's comparison:** for each dialog, compare before and after **by two methods** (a pixel diff,
  and viewing both), and list each that differs, with the difference. A difference is not a
  failure by itself: the content now spans the dialog's width, as the header always has. But each
  one must be seen and judged, not assumed away.

**Privacy, every image:** chunks `IHDR`, `IDAT` and `IEND` only, with nothing after `IEND`. Read
every path, name and time on screen. C1 and C2's fixture lives under `/tmp`, with neutral names.

## 1. Commit 2 — one undo, for removing and for adding (D6)

Today, `state.recent_removal` holds one removed project, and the activity strip offers Undo for it.

- **Make it one slot for either change:** e.g. `recent_change: Option<UndoableChange>`, with
  `Removed(UndoableRemoval)` and `Added { ids, count }`.
  - Only one Undo is ever offered, and it undoes the latest change.
  - A new change replaces the slot, as a new addition already clears a pending removal today.
- **After adding from the list,** the strip reads "Projects added: 12" (the fourteenth accepted
  text, composed as stage 2 composes), with the existing **Undo** and **Dismiss**.
- **Undo of an addition removes exactly those projects that are still in the workspace.** It then:
  - saves once;
  - drops their statuses;
  - prunes the selection through `prune_selection_to_existing_projects`, ending selection mode if
    nothing is left, as removal does;
  - prunes the file poller and `fetching_projects`;
  - rescans the topology, once.
- **The single add** sets no add-undo, because that flow does not ask for it (D6 is the list's).
  It clears the slot, as it clears a pending removal today.
- The strip's existing ids (`activity_strip::undo`, `::dismiss`) serve both kinds.

## 2. Same commit — an undo never crosses workspaces

**Found in this review (Review 333 §3):** `recent_removal` is cleared only by a new single add or
by Dismiss. Remove a project in workspace A, switch to workspace B, press Undo, and the project
from A is added to **B**.

- **Clear the slot whenever the open workspace changes:** switching, creating and deleting a
  workspace.
- **Test each,** for both kinds of change: after the switch, no Undo is offered, and pressing the
  old message (dispatched directly) changes nothing.

## 3. Commit 3 — the guide (D8)

Each sentence checked against the code; bold UI names on one line; `mdbook build docs` clean.

- `docs/src/quickstart.md:17-19`: adding a project, and now a folder of projects.
- `docs/src/guide/dashboard.md`: a short "Adding projects" section:
  - one command, **Add project folder**;
  - a project folder goes to naming;
  - any other folder is searched, and nothing is added before you choose;
  - what the search skips (projects inside projects, links, hidden folders), and that a hidden
    project such as `~/.dotfiles` is added by choosing it directly;
  - a folder is never added twice;
  - Undo.
- `README.md:60`: the same, in one line.

## 4. Same commit — CHANGELOG

In `[Unreleased]`, exactly:

```markdown
### Added — add a folder of projects in one step

Choosing a folder that is not itself a project now looks inside it and lists the projects it
finds. Nothing is added until you choose: untick any you do not want, then add the rest at once.
Projects already in the workspace are marked, and **Undo** takes back the whole addition.

### Fixed — the same folder can no longer be added twice

Adding a folder that is already in the workspace now says so, instead of adding a second copy.
A folder that is not a project is no longer added as one.

### Fixed — Undo never puts a removed project into another workspace

After removing a project, switching workspaces now ends the chance to undo it. Before, pressing
**Undo** in the other workspace added the project there.
```

## 5. Tests

| Case | Expect |
|---|---|
| Add three from the list, then Undo | all three gone; one save; selection pruned |
| Add three, remove one of them, then Undo | Undo offers the removal (the latest change) and brings that one back; the other two stay |
| Add three, Dismiss | no Undo; all three stay |
| Remove a project, then add from the list | the slot holds the addition; Undo removes only it |
| Undo with the strip's rendered text | "Projects added: 1 / 2 / 12" exact in both languages |
| Each workspace change after a removal, and after an addition | no Undo offered; the stale message changes nothing |

## 6. Report

- §0: the tests; C1-C3, the level of each, and C3's per-dialog verdicts; the privacy inspection.
- §1-§2: the slot's shape, and the tests.
- §3: each guide sentence, before and after, with its proof.
- Gates on `+1.95`, with each crate's counts and their sum, **pasted**, and `mdbook build docs`.
- **CI's result once the run has finished, with its run id.**
- knotra's status, reflog (pasted) and `git worktree list`.

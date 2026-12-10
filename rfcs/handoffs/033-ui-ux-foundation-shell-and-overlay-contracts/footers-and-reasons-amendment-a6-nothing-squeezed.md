# Amendment A6 to the footers-and-reasons handoff: nothing squeezed, nothing unreachable

To: `rfcs/handoffs/033-ui-ux-foundation-shell-and-overlay-contracts/footers-and-reasons.md`
(after Amendments A1 to A5). Read Review 364 (`.git-exclude/reviewed/364-rfc-033-a4-a5-review.md`)
first. **Immutable.**

**Start now.** Baseline: `origin/main` (`f3d1d10` or later). **One commit**, titled by what it
changes. Then the evidence, then one review request. The checkout rules hold:
- no `git stash`, `git reset`, `commit --amend` or file moves in the shared checkout;
- a pushed commit is never rewritten;
- every gate in the handoff's §6 passes before the push, `cargo deny` with **all four** checks.

## 1. The switcher's Delete is a plain control (K1)

- The switcher exists only with two or more workspaces, and inside it Delete is always enabled.
- **Change:**
  - build Delete with the plain control, not a `*_maybe`;
  - remove the reason line A4 added, and its allow-list entry.
- **Test:**
  - with one workspace, the header renders the workspace name as plain text and no switcher
    control exists;
  - with two, the switcher's Delete is enabled.

  Look first for an existing test of the one-workspace header. Name it if there is one; extend it
  rather than duplicate it.
- No screenshot is needed: nothing a user can see changes. Delete
  `.git-exclude/evidence/rfc-033-a4/captures/switcher-*.png`. They show a state the app cannot
  reach.
- **Rule for every future probe:** a headless state is built only through `app::update` from a
  reachable start. A state set field by field is not evidence.

## 2. Nothing is squeezed (K2)

**The rule:** a control is never drawn smaller than its natural size. When room runs out, the
scrollable area gives way: the project list, a dialog's body. Controls never shrink.

- **Find the cause** on the dashboard and say what it is, with the instrument that showed it. In
  `no-eligible-b-ja-150-dark-*.png`, the stacked selection bar, its reasons and the strip at the
  bottom take height from the toolbar above.
- **Fix it where the dashboard's column is laid out, once.** The toolbar and the bottom bars keep
  their natural heights, and the list between them takes what is left, down to zero, scrolling.
- **A guard for the class**, in `label_overflow_guard.rs` or a new `squeeze_guard.rs`:
  - **Natural size:** render the scene in a window tall and wide enough that nothing is
    constrained, and record every focusable control's bounds by id.
  - **Compare:** render the same scene at 1280 × 720 and 800 × 600, each at 100 % and 150 %, in
    both languages. Every control that is still present must have:
    - its natural width and height, within 0.5 px;
    - its bounds wholly inside the window.
  - **Scenes, each reached through `app::update` from a reachable start:**
    - the dashboard in selection mode with every selection-bar reason showing, after a failed
      check whose retry is unavailable;
    - the dashboard with a filter applied and no matches;
    - the RFC-079 banner in case b, with details open;
    - every dialog case `dialog_footer_guard` already builds.
  - **Show it failing on `f3d1d10`**: the dashboard scene at 150 %, Japanese, 1280 × 720. Paste
    the output.

## 3. Evidence

In `.git-exclude/evidence/rfc-033-a6/`, with an `INDEX.md`. **Live, through
`gui-session.sh` only.**

- **The scene:** the dashboard scene of §2, reproduced as in request 230 (remote broken and `.git`
  renamed, both in the session's fixture copy).
- **Builds:** before = `f3d1d10`, after = this commit.
- **Settings:** A (English, 100 %, Light) and B (Japanese, 150 %, Dark), at 1280 × 720, checked
  by script.
- **Measured copies:** one per setting, after only. Outline the search field, Select, Clear
  filters and each selection-bar button, from their bounds by id. Look at it before writing any
  number.
- **Privacy:**
  - the strict chunk check, by a script, pasted;
  - per image, every path, name and time on screen.

## 4. Report

- **The commit:** each new test failing on `f3d1d10` and passing after.
- **§2:** the cause; the scenes and their control counts.
- **The evidence**, with its index.
- **Gates**, all of them, pasted, with each crate's counts and their sum (baseline 782).
- **CI's result** once the run has finished, with its id.
- **knotra's state:** status, reflog (pasted) and `git worktree list`.

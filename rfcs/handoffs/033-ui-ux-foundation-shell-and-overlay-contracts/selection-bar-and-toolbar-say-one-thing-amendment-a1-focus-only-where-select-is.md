# Amendment A1 to the selection-bar handoff: focus goes to Select only where Select is

**Amends:** `selection-bar-and-toolbar-say-one-thing.md` (RFC-033 Amendment A2). Baseline:
`origin/main` at `35665f0` or later. **One commit, then one review request.** Commit messages name
"RFC-033 A2". RFC-083 D1 applies: file as soon as the work is pushed, with the run id.

**This handoff is immutable.** A correction comes as a further amendment.

## 1. Leaving selection mode never wipes focus (D4)

**The defect:**
- `focus_ops::settle_selection_mode_focus` focuses `ids::toolbar::select_mode()` whenever
  selection mode ends.
- iced 0.14's `focus` operation unfocuses every control whose id is not the target. When Select
  is not drawn afterwards, nothing is focused.
- It also runs after `settle_layer_focus`, so it overrides a window's own focus rule.

**The rule (D4, made exact):** when selection mode ends, focus moves to Select **only if Select is
drawn after the change**:
- the Dashboard is the page showing;
- no window is open on top (`layer::top_layer(state)` is `None`);
- `select_button_visible(state)` holds.

Otherwise the function returns `Task::none()`, and the page's own focus rules apply. Use the same
predicates the view uses, so the two cannot disagree.

**Tests, through `app::update`, each failing on `35665f0` first.** In every case below:
- after the message, **some control is focused**;
- where Select is drawn, it is Select.

The cases:
- in selection mode, create a workspace: the new one is empty;
- in selection mode, switch to an empty workspace;
- in selection mode, with one project left, remove it;
- in selection mode, set a filter that matches nothing, then press Exit selection;
- the same, but press `Esc` instead;
- in selection mode, with a filter that matches projects, press Exit selection: focus is on Select
  (today's behaviour, kept).

Use the focus-reading helpers the keyboard acceptance tests already use. **If a case cannot be
reached, or the page's rules leave nothing focused where a control is on screen, stop and report
it.** Do not choose a new destination yourself.

## 2. The hidden-count first line at the minimum window (D1)

Add the D1 state to the selection bar's matrix test: one project ticked, then filtered out, so
the first line is the hidden-count line. Check it in both languages, at 800 × 600 and 1280 × 720,
at 100 % and 150 %:
- Exit selection lies wholly inside the window;
- the hidden-count line does not overlap it.

If a case fails, stop and report it with the measured boxes. It is a design question, not one to
fix by clamping.

## 3. The height question

**No change.** The case that is taller than before is accepted. The reasons stay under their
actions, and the page scrolls at that size. Do not measure it again.

## 4. How to get a baseline

- **Never change a tracked file in the shared checkout to see a test fail.** That means no copying
  an old file over a working one, and no temporary revert, even one restored afterwards.
- **Run the new test against the old code in a scratch worktree** at the baseline commit
  (`git worktree add <path outside the repo> 35665f0`), with its own `CARGO_TARGET_DIR` outside
  that worktree. Remove the worktree after.
- **The knotra binary never runs outside `gui-session.sh`,** with any arguments, for any reason.
  knotra ignores arguments today, so `knotra --version` starts the application against the real
  configuration.

## 5. Evidence

No new captures; the change is focus-only and is tested headlessly. In the report, paste each new
test's failure on the baseline and its pass after.

## 6. Report

- **§1:** the cases, their failures on `35665f0`, and their passes.
- **§2:** the measured boxes for the eight D1 cases.
- **The tests changed,** counted from the diff, not from memory.
- **Every way selection mode ends,** found by instrument, with the command and its output, and
  which §1 case covers each one.
- **CI's run id.**

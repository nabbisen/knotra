# RFC-033 handoff: one footer, and every reason in its place

**Where this file lives, decided in writing:** it is ordinary work, defects against accepted rules
and their tests, so it lives under `rfcs/handoffs/`, not `.git-exclude/tasks/`. Its home is RFC-033,
whose footer contract it enforces (Amendment A1). The reason rules come from RFC-026 and RFC-027
("disabled with a plain-language reason, or hidden"), which RFC-075 D4 b relies on.

Read, in this order:
1. RFC-033 D3 item 3 and Amendment A1 (`rfcs/done/033-ui-ux-foundation-shell-and-overlay-contracts.md`);
2. Review 347 W6;
3. Review 355 §3 (W3, W4, W5, W7, W10);
4. Review 356 F1 and F2;
5. Review 354 F2.

**Start now.** Baseline: `origin/main` (`13b732c` or later). **Four commits** (§1–§4), one review
request. No version change. No CHANGELOG entry: I word it at release preparation.

**The checkout rules hold:**
- no `git stash`, `git reset`, `commit --amend` or file moves in the shared checkout;
- a pushed commit is never rewritten;
- each commit passes all the gates in §6 before it is pushed.

**This handoff is immutable.**

## 1. Commit 1: one footer order, one Cancel

Every dialog footer is laid out as:

```
[other actions …]                                    [Cancel] [Primary]
```

- **`[Cancel] [Primary]` sit together on the right**, in this order, in both languages.
- **A danger action is that dialog's primary:** `[Cancel] [Remove workspace]`.
- **Any other action** (Show details, Copy, Back) sits on the left.
- **A Cancel by another name is Cancel:** "Keep fixing" in Stop a fix attempt, and Close beside a
  primary, as in `[Close] [Review retry]`.
- **A dialog that only reports has `[Close]` alone on the right.**
- **Cancel and Close are plain text (ghost)** everywhere, as the owner decided (A1).
- **Focus never opens on a danger control** (RFC-077 D3). `no_dialog_ever_opens_with_focus_on_a_danger_control`
  keeps passing unchanged.
- **Do it once, where the footer is built.** Prefer one footer builder in `knotra-ui` that every
  dialog calls, over editing each dialog's own `row!`. Say which you chose.

**Enumerate every footer** by instrument: every caller of `overlay::surface`, plus any dialog that
does not use it. Paste the command and its output. Give a table: dialog, its footer before, its
footer after.

**Test:** a guard over every reachable dialog state (`dialog_footer_guard.rs`'s cases, extended to
each dialog the table lists). It checks three things:
- Primary's left edge lies right of Cancel's right edge;
- both lie in the right half of the footer;
- Cancel's style is ghost.

Show it failing on the baseline.

**Guide pages:** search `docs/` and `README.md` for any sentence that names a button's position
("on the left", "the button beside", a figure). Name each page you checked, and fix any that is
now false, in this commit.

## 2. Commit 2: every reason in its place

Three rules:

- **R1. Every unavailable control says why, or is hidden.**
  - Enumerate every `*_maybe(` call whose message can be `None`, and every other way a control
    is disabled. Paste the command and its output.
  - For each one, give: the control, whether it shows a reason today, and what it does after.
  - Known now:
    - "Select" with nothing to select (`task-142/a/02`);
    - "Review retry" in `RetryPreparationFailed` (`smart_pull.rs:135`).
  - **Hide** a control that cannot apply to this view at all. **Give a reason** when the user can
    do something about it.
  - **A guard** in the shape of `danger_control_ids_guard`: a scan of every disabled-capable call
    site. A site with no reason and no entry in a reasoned allow-list fails.
- **R2. One reason, said once.** The empty-name error appears under the field and again under the
  disabled Create (`task-142/a/19`). Keep the one under the field. A control whose reason is
  already shown beside the field that causes it shows no second copy.
- **R3. A reason never moves or hides a neighbour.**
  - Today a reason under a footer button lowers Cancel by 20–30 px (`task-142/a/06`–`a/09`,
    `task-145/b/02`).
  - A wide reason pushed Close out of the footer (`rfc-077/b/06`).
  - The activity strip's reason pushed 詳細 past the window's edge (`task-142/b/19`).
  - Fix this once per place:
    - in a footer, the reason goes on its own line **under the whole footer row**, not under the
      button;
    - in the activity strip, the reason text takes the remaining width and wraps.
  - **Tests**, at both 100 % and 150 %, in both languages, at the 800 × 600 minimum (533 × 400
    logical at 150 %):
    - every footer control and every strip control lies wholly inside the window;
    - in each footer, Cancel and the primary share their top edge to within 1 px.
  - Show the strip case failing on the baseline in Japanese at 150 %.

**`overlay.rs`'s ceiling** (`max_body_height`) reserves room for one reason line under a
one-line title. If R3 moves the reason, keep the reservation correct, and **test the longest real
Japanese title and the longest real reason** at 533 × 400. If either wraps, the ceiling must count
it.

## 3. Commit 3: the tests that measure the wrong thing

- **Review 356 F2:**
  - `a_short_body_does_not_stretch_the_dialog_to_the_window` measures the footer's position.
    Measure the card's own bounds instead (an id on the `sized` container, for example), at 400
    and 1200.
  - **Show it failing** with `.height(Length::Fixed(size.window_height - OUTER_MARGIN))` put back
    on the column and the body left as it is. Today that mutation passes.
- **Review 354 F2:** in both `enter_on_the_*_tab_leaves_focus_on_it` tests, after the second
  Enter:
  - assert that `republished` is exactly `[Message::Navigate(<current>)]`, using `matches!` on the
    slice (`Message` has no `PartialEq`);
  - assert `!state.is_refreshing`.

## 4. Commit 4: two guards made exact

- **The danger guard** (`danger_control_ids_guard.rs`): `danger_ids()` and
  `EXPECTED_DANGER_ID_EXPRESSIONS` are two lists tied only by their length.
  - Make them **one list**, a `macro_rules!` that yields both the ids and their `stringify!`
    text.
  - A danger-styled site whose id the scan cannot resolve **fails**, rather than being skipped.
  - Show both failing: a seventh danger site with no entry; an entry renamed so it no longer
    resolves.
- **`chip.rs:119`'s `with_focus_ring` call is dead** (RFC-078 D4: one ring, snora's). Remove it and
  its import. If `with_focus_ring` then has no caller outside the arrow highlights
  (`command_palette.rs:161`, `context_switch.rs:167`), say so.

## 5. Evidence

A same-script before/after pair (`gui-session.sh`), settings A (English, 100 %, Light) and B
(Japanese, 150 %, Dark), at **1280 × 720**, in `.git-exclude/evidence/rfc-033-a1/`, with an index.
Before is the baseline. Each build is in a scratch worktree with its own target folder.

- **Footers:** Remove a workspace; Create workspace (empty, then with a name); Get latest safely's
  plan; Save a release point.
- **Reasons:** a disabled action with its reason in a footer; the activity strip with a
  retry-unavailable reason.
- **The missing Task 142 set, after only:**
  - B's Undo strip: shown, after Undo, and kept;
  - B's `no_matches`.
- **Every state live.** Headless only after three clean live attempts, each described.

**Measurement (Review 356 F1):**
- Every number you write comes from a box you drew: a 1 px outline on a copy of the image, saved
  beside it as `<name>-measured.png`, and looked at before the number is written down.
- Measure the dialog's own surface colour, not "not the backdrop".

**Privacy:** the strict chunk check, by a script, pasted. Then, **per image**, every path, name
and time on screen, including the detail panel if it is open. A summary is not enough.

**Review 356 F4:** first, explain "Release teamRelease team" and "Billing teamBilling team" from
Task 145's session logs. If the script typed twice, say so. If you cannot tell, test it in this
task's session:
- type a name once;
- capture the field;
- create;
- capture the list.

## 6. Gates, on Rust 1.95, before each push

```
cargo +1.95 fmt --all --check
cargo +1.95 clippy --workspace --all-targets -- -D warnings
cargo +1.95 test -p knotra
cargo +1.95 test -p knotra-ui --features test-support
cargo +1.95 test -p knotra-vcs
git diff --check
cargo +1.95 clippy -p knotra --bin knotra -- --force-warn dead_code     # must print no "never used"
cargo +1.95 deny --manifest-path Cargo.toml check
mdbook build docs
```

**Run each line as written.** Today's total is 742 (570 + 67 + 105). Paste every `test result`
line, and add them up.

## 7. Report

- Each commit: its enumeration (command and output), its tests failing on the baseline and then
  passing, and the guide pages checked.
- The footer table (§1) and the reasons table (§2).
- The evidence, with its index and the measured copies.
- Gates, pasted, with each crate's counts and their sum.
- **CI's result for each commit once its run has finished, with the ids.**
- knotra's status, reflog (pasted) and `git worktree list`.

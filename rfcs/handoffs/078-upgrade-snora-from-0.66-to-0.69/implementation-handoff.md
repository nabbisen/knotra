# RFC-078 handoff — knotra takes snora 0.69.0

RFC: `rfcs/accepted/078-upgrade-snora-from-0.66-to-0.69.md`. Read it first, then Review 351 §2.

**This handoff replaces Developer Task 141** (snora 0.67), which has not landed. Do not start
Task 141. Everything it asked for is in §2 below.

**Start now.** Baseline: `origin/main` (`a0b1641` or later). **Two commits,** one review request.
No version change. No CHANGELOG or README change: I word both at release preparation.

**The checkout rules hold:** no `git stash`, `git reset`, `commit --amend`, file moves, or a tool
that runs `git checkout` itself, in the shared checkout; a pushed commit is never rewritten; every
commit passes all the gates in §6 before it is pushed.

- **Task 145** also changes `Cargo.lock` (`pin-project-lite`). Whichever lands second re-runs its
  own `cargo +1.95 update -p …` on top. Never hand-merge the lockfile.

**This handoff is immutable.**

## 1. Read first

snora's guides, in order: 0.66 → 0.67, 0.67 → 0.68, 0.68 → 0.69
(`https://nabbisen.github.io/snora/guides/migrations.html`). My reading of what touches knotra is
in RFC-078's Problem section and Review 351 §2. Report anything in the guides that touches
knotra and that §3 does not name.

## 2. Commit 1 — the version, and the spike's two changes

**Start from the spike,** `spike/snora-0.67` (`d47890c`, "not for main"). It holds the wildcard arm
in `crates/knotra-ui/src/widget/icon.rs` and `crates/knotra-app/src/icon_variant_guard.rs`. Bring
both onto your branch by hand, in a scratch worktree if you need to read them side by side. Do not
use the spike's commit or its message.

**a. The version.** `Cargo.toml` `"0.66"` → `"0.69"`, and `Cargo.lock` by
`cargo +1.95 update -p snora`. Show that the lockfile diff touches only the snora packages and what
they need. Name every other package it moves, and why. If snora 0.69 states a `rust-version` or an
iced version, quote it.

**b. `colored_icon_element`** (`Icon` is `#[non_exhaustive]` since 0.67): a `_ => text("?")` arm.
The doc comment says exactly this, no more:

- the match draws `Text` and `Lucide`, the only variants knotra builds;
- `Icon` is `#[non_exhaustive]`, so the match needs the wildcard, which draws `"?"`: a visible
  mark, not a blank, and no guessed meaning;
- **what guards it:** `icon_variant_guard` fails if knotra's code **spells** a variant this match
  has no arm for. That is the only way to build `Svg`, which has no `From` impl;
- **what does not:** a variant that snora adds together with a `From` impl would arrive through
  `.into()`, unseen by the guard. Reading each snora minor's guide, `Icon`'s `From` impls included,
  covers that.

**c. `icon_variant_guard`** (from the spike): read the "handled" set from `colored_icon_element`'s
body only, not the whole of `icon.rs`. Its module doc says the same as b in its own words: the rule,
not the story.

**d. Show the guard working**, in a scratch worktree with its own target folder:

| Change | Expect |
|---|---|
| A `#[cfg(any())]` `let _ = snora::Icon::Bogus;` in a `knotra-app` file | Fails, naming the file and `Icon::Bogus` |
| A `#[cfg(any())]` function in `icon.rs`, outside `colored_icon_element`, that returns `snora::Icon::Svg(…)` | **Fails**, naming `Icon::Svg`. Show the spike's guard passing it: that is the defect c fixes |

**e. The spike, cleared** once this commit is on `main`: `git worktree remove
.git-exclude/tmp/spike-snora-0.67`, then `git branch -D spike/snora-0.67`. Report its SHA first.
Touch no other branch: `rfc-072/stage-1` stays.

## 3. Commit 2 — what 0.68 and 0.69 change for knotra

**a. The keyboard test harness.** `knotra-ui/src/test_support.rs:197-217` takes apart the task that
`snora::keyboard::traverse` returns. In 0.69 that task has two actions: the focus operation, then a
redraw. Say what the harness does with the second. If it relies on the order, assert the order, so
a future change fails loudly instead of being skipped.

**b. Two focus rings.** Since 0.68, snora draws its ring with `FocusTokens::ring_offset`
(4 px, 5 in high contrast) off the control. knotra draws some rings itself, as a flush border
(`buttons.rs:225`, `with_focus_ring`; `chip.rs`).

- **Enumerate by grep** every control whose ring knotra draws, and every kind whose ring snora
  draws. Paste both lists.
- **Capture** one of each, focused, side by side on one screen, in settings A (English, 100 %, Light)
  and C (English, 100 %, High contrast dark). The question: **does knotra show one focus ring, or
  two kinds?** Measure the ring's offset and width in each, in pixels.
- **Change nothing in the rings.** If there are two kinds, the fix is a separate decision
  (RFC-078 D4), taken from your measurements.

**c. The view switch.** In 0.69, a tab that switches the view keeps focus after the switch. Find
how knotra's Dashboard and History tabs switch the view, and where knotra sends focus afterwards.
Say whether knotra's own code agrees with snora's, works against it, or now does the same work
twice. A keyboard test: Tab to History, press Enter, and assert where focus is.

**d. Wider marks.** The tick, chevron and × now come from snora's own font, about 3 px wider. Run
`label_overflow_guard` and the dialog tests, and list any that changed. Capture the dashboard's
filter chips and the Arrange menu in settings B (Japanese, 150 %, Dark).

**e. High contrast draws no shadow** under a raised card or tooltip. Capture one tooltip and the
Resolve sheet in setting C, and say whether each still reads apart from the page.

**f. Fix only what fails.** If a test fails, or a capture shows a defect, fix it in this commit
and say why. Anything larger, report it.

## 4. Evidence

Same-script before/after pairs (`gui-session.sh`): before is `a0b1641`, after is this task's tip,
each built in a scratch worktree with its own target folder. The three settings above, as named.
Put the images in `.git-exclude/evidence/task-148/`, with an index that names, for each image, the
question it answers. The privacy rules of Task 142 §5 apply: the strict chunk check, and every
path, name and time on screen, listed per image.

## 5. What to report back

Nothing to snora: their letter needs no reply from knotra. If §1 or §3 finds a snora defect, report
it to me with its evidence. I decide whether it goes upstream.

## 6. Gates, on Rust 1.95, before every push

```
cargo +1.95 fmt --all --check
cargo +1.95 clippy --workspace --all-targets -- -D warnings
cargo +1.95 test -p knotra
cargo +1.95 test -p knotra-ui --features test-support
cargo +1.95 test -p knotra-vcs
git diff --check
cargo +1.95 clippy -p knotra --bin knotra -- --force-warn dead_code     # must print no "never used"
cargo +1.95 deny --manifest-path Cargo.toml check
```

**Today's total is 732** (562 + 65 + 105). Paste every `test result` line, and add them up from
those lines.

## 7. Report

- Each commit: the lockfile diff, both doc comments as written, §2d's failures, §2e's SHA.
- §3's answers a–e, with the grep lists and measurements.
- The evidence, with its index.
- Gates, pasted, with each crate's counts and their sum.
- **CI's result for each pushed commit, once each run has finished, with its id.**
- Every claim in the request checked against the code before filing.
- knotra's status, reflog (pasted), `git worktree list` and `git branch -vv`.

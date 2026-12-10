# RFC-079 handoff, Amendment A2: one banner

To: `rfcs/handoffs/079-a-file-knotra-cannot-read-is-kept-and-explained/implementation-handoff.md`
(after Amendment A1). Read Review 358 (`.git-exclude/reviewed/358-rfc-079-a1-review.md`) first.
**Immutable.**

**Start now.** Baseline: `origin/main` (`e6ba4e2` or later). **One commit**, then the evidence, then
one review request. The checkout rules hold:
- no `git stash`, `git reset`, `commit --amend` or file moves in the shared checkout;
- a pushed commit is never rewritten;
- the commit passes every gate in the handoff's §5 before it is pushed. Paste **all** of them,
  including `git diff --check` and the dead-code line.

## 1. One look, whatever the banner holds (G2)

A notice looks the same with one sentence or many, with actions or without:

- **Mark:** the boxed path draws the same mark as snora's `Notice` for that tone. Remove
  `knotra_ui::warning()` if nothing else needs it.
- **×:** at the top right of the box, in the first line's row, drawn and sized exactly as
  `Notice` draws it. Never among the actions, and never on a line of its own.
- **Test:** render one tone with one sentence (the `Notice` path), then with two sentences and an
  action (the boxed path). Compare:
  - the × bounds: same size, same inset from the box's right and top edges;
  - the mark's pixels: identical.

  Show the test failing on the baseline.
- `overlays/conflict.rs`'s notice stays pixel-identical to before. Keep A1's comparison.

## 2. No control is ever squeezed (G1)

- With × out of the actions row (§1), the actions row **wraps** to the next line when it does not
  fit. It never shrinks a button.
- **Test** at 800 × 600 and 150 % (533 × 400 logical), Japanese, case b with details closed:
  - find **every** control by **id**: Show details, Read again, Use default settings, ×;
  - each is at least as wide as its label plus padding, and lies wholly inside the box and the
    window.

  Show it failing on the baseline: × has width 0 there.
- Fix `at_150_percent_in_800x600_japanese_the_heading_clears_the_banner` the same way:
  - find the controls by id, not by text;
  - measure the heading against the box's bottom edge.

## 3. A kept copy is always reported (G3)

- Whenever `config_kept_copy_path` is set, the banner shows `startup.settings_kept`, whatever
  `config_read` holds. Move it out of the `PartlyFellBack` arm.
- After Use default settings succeeds, the banner holds that one sentence and ×.
- **Test:**
  - case b, then `UseDefaultSettingsRequested` through `app::update`;
  - the banner exists and contains the kept path;
  - the file at that path holds the broken text, byte for byte.

  Show it failing on the baseline.
- If keeping the copy fails, nothing changes from today: no write, and the session-only sentence.

## 4. Evidence

In `.git-exclude/evidence/rfc-079/a2/`, with its own index. Settings A (English, 100 %, Light)
and B (Japanese, 150 %, Dark), at 1280 × 720. **Case b exists only at the defaults**, so case b
states are taken once, labelled so.

- **Live:**
  - case a at A and at B;
  - case b once;
  - D4 at A and at B.
- **Headless** (`-headless`, through `app::update`, in a `TempDir`):
  - case b with details open;
  - case b after Use default settings;
  - case a after the first save, at A and at B.
- **The 533 × 400 Japanese scene:** a copy with a 1 px outline on each of the four controls' own
  bounds (by id), saved as `-measured.png`. **Look at it** before writing numbers: each outline
  must sit on the button's drawn edge.

**Privacy:** the strict chunk check, by a script, pasted. Then, per image, every path, name and
time on screen.

## 5. Report

- The commit, with each new test failing on the baseline, then passing.
- The evidence, with its index.
- Gates, all of them, pasted, with each crate's counts and their sum (baseline 772).
- CI's result once the run has finished, with its id.
- knotra's status, reflog (pasted) and `git worktree list`.

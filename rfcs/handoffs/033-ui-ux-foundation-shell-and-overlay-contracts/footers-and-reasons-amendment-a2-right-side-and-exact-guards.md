# Amendment A2 to the footers-and-reasons handoff: the right side, and guards that check

To: `rfcs/handoffs/033-ui-ux-foundation-shell-and-overlay-contracts/footers-and-reasons.md`
(after Amendment A1). Read Review 360 (`.git-exclude/reviewed/360-rfc-033-a1-footers-and-reasons-review.md`)
first. **Immutable.**

**Start now.** Baseline: `origin/main` (`1bcf41b` or later). **One commit**, then the evidence, then
one review request. The checkout rules hold:
- no `git stash`, `git reset`, `commit --amend` or file moves in the shared checkout;
- a pushed commit is never rewritten;
- the commit passes every gate in the handoff's §6 before it is pushed. Paste all of them.

## 1. `[Cancel] [Primary]` on the right, in every real dialog (H1)

- **Find the cause first** and say what it is, with the instrument that showed it. Every real
  dialog puts Cancel at the footer's left edge (Review 360's table), while the synthetic surface
  in `knotra-ui` puts it on the right.
- **Fix it in `dialog_footer` or `surface`, once.** Not per dialog.
- **Guard, in `knotra-app`, over the real dialogs**:
  - the cases are `dialog_footer_guard::cases()` plus a case for **every** `dialog_footer(` call
    site and state that §1 of the handoff enumerated. Each state not reachable headless is named,
    with why;
  - at 100 % and 150 %, in both languages, at 800 × 600 and 1280 × 720;
  - **with and without a reason line.**

  It checks:
  - Primary's left edge lies right of Cancel's right edge;
  - Cancel's right edge and Primary's left edge lie in the right half of the **card**, measured
    by `CARD_ID`;
  - Primary's right edge sits within 1 px of the card's inner right edge (the card's right minus
    its padding);
  - any leading action lies left of Cancel.

  Show it failing on the baseline (`1bcf41b`), with the output pasted.
- `knotra-ui`'s synthetic test may stay. It is not the guard.

## 2. The danger guard fails on what it cannot resolve (H2)

- A danger site whose `ids::` expression the scan cannot find **fails** the test, naming the file
  and line. No `continue`, no silent drop.
- The macro takes **one** expression per entry and derives its text with `stringify!`. Normalise
  the whitespace on both sides if needed.
- **Show both failing:**
  - a new `danger_control` whose `Id` is built in a local (Review 360's mutation);
  - a real site's id expression changed, so it no longer matches its entry.

## 3. The reason guard checks each site (H3)

Replace the count with a per-site rule. Every disabled-capable call site under `view/` (the same
names the guard scans) must be one of:

- **Reasoned:**
  - a `reasoned_control_maybe` whose reason argument is not the literal `None`;
  - or a control in a `dialog_footer` whose `reason` argument is not the literal `None`.
- **Listed:** an allow-list entry naming the file and the control's id expression (or its label
  key where there is no id), with the category from the request's doc comment:
  - hand-rolled reason;
  - never `None` today;
  - self-evident;
  - prior decision.

A site that is neither fails, naming the file and line. An allow-list entry that matches no site
also fails.

**Show it failing** on:
- freezer Share's reason argument set to `None` (Review 360's mutation);
- a new bare `secondary_control_maybe` with no entry;
- an entry whose site was deleted.

## 4. The two missing tests (H4)

- **The activity strip:**
  - at 533 × 400 logical, in Japanese, with a retry-unavailable reason, every strip control (the
    Retry or its reason, and 詳細) lies wholly inside the window;
  - show it failing at `79db391` (before Commit 2), in a scratch worktree, pasted.
- **The overlay ceiling:**
  - at 533 × 400, take the longest real Japanese dialog title and the longest real footer reason,
    each found by instrument from the catalog (paste the command and the two strings);
  - the body ceiling still leaves the footer and the reason wholly inside the card, and the card
    inside the window;
  - if either string wraps, `max_body_height` must count the extra line.

## 5. Evidence

In `.git-exclude/evidence/rfc-033-a2/`, **with an `INDEX.md`**:

- **Builds:**
  - **before** = `1bcf41b`, after = this commit;
  - each built in its own scratch worktree with its own target folder;
  - no binaries kept under `.git-exclude/evidence/`.
- **One script for both builds.** Settings A (English, 100 %, Light) and B (Japanese, 150 %,
  Dark), at 1280 × 720.
- **Footers, at A and B, before and after:**
  - Remove a workspace;
  - Create workspace (empty, then with a name);
  - Get latest safely's plan;
  - Save a release point.

  Label each file by the dialog it shows.
- **Measured copies:** one footer per setting, with outlines on the card, Cancel and Primary, and
  a guide line at the card's inner right edge. Saved as `-measured.png`, and looked at before any
  number is written.
- **The strip's retry-unavailable reason, after only:**
  - three live attempts, each described;
  - only then headless, built through `app::update`, labelled `-headless`.
- **Privacy:**
  - the strict chunk check, by a script, pasted;
  - per image, every path, name and time on screen.
- Delete `.git-exclude/evidence/rfc-033-a1/knotra-before` and `knotra-after`.

## 6. Report

- **The commit:** what it changes, everything in it described, each new test failing on its
  baseline and then passing.
- **§1:** the cause, and the enumeration of `dialog_footer(` states (command, output, the table).
- **§3:** the allow-list, as committed.
- **§4:** the two strings and the command.
- **The guide pages:** search `docs/` and `README.md` for button positions ("on the left", "the
  button beside", figures), name each page checked, and fix any now false.
- **The evidence**, with its index.
- **Gates**, all of them, pasted, with each crate's counts and their sum (baseline 753).
- **CI's result** once the run has finished, with its id.
- **knotra's state:** status, reflog (pasted) and `git worktree list`.

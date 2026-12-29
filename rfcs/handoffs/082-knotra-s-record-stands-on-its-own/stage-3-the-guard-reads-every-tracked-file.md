# RFC-082 handoff — Stage 3: the guard reads every tracked file

RFC: `rfcs/accepted/082-knotra-s-record-stands-on-its-own.md` (D3, D5, Order step 4, Amendment A4).
Read A4 first. Issued 2026-12-29. **Immutable.**

**Start now,** from `origin/main`. Two commits, one report. No user-visible change, and no
CHANGELOG entry.

**Why:** `rfcs/`, `ROADMAP.md` and every other tracked file are clean today. Nothing yet stops the
next private citation from entering them.

## 1. Commit 1 — the three comments left in code

Each cites a private document. State the reason in words, or name the RFC, as in stage 1:

- `crates/knotra-app/src/view/dashboard.rs:94`, above `BODY_SPACING`;
- `crates/knotra-ui/src/i18n/tests.rs:88`, on the Japanese count rule;
- `crates/knotra-vcs/src/vcs/jj.rs:379`, on the check against a real `jj`.

Keep what each comment explains. Only the citation goes.

## 2. Commit 2 — the guard

In `crates/knotra-app/src/tests/record_reference_guard/`:

- **The file list is Git's:** `git ls-files -z`, run at the repository root through the project's
  own process helper (`clippy.toml` forbids a bare `Command`).
  - It replaces the folder walk, for the citation check and the label check both.
  - If Git fails, or the list is empty, **the test fails**. It never passes on nothing.
  - The list must hold at least one file under each of `crates/`, `.github/`, `rfcs/` and `docs/`,
    and `ROADMAP.md`, `CHANGELOG.md` and `README.md`.
  - A tracked file missing from the working tree is skipped: someone may be deleting it.
- **A file that is not UTF-8 text** is skipped only when its extension is a known image type
  (today, only `.png`). Any other unreadable file fails the test and is named. Today
  `violations_in_file` returns "no violations" for it.
- **Citations across a line end:** a keyword that ends one line, with its number starting the next.
  - Ignore what begins the next line: spaces, `///`, `//!`, `//`, `#`, `>`, `*`, a backtick.
  - Report the line of the keyword.
  - The exempt block and the exempt `.gitignore` line stay exempt.
  - The numbered shapes only. The private folder's path is never split.
- **"Request" plus three digits** joins the keywords, on one line and across two.
- **The label rule keeps its file types:** comments in `.rs`, `.toml` and `.yaml`/`.yml`. If the
  wider list brings in a configuration file with an unanchored label, fix the comment.
- **No file is exempted by name.** If the guard fails on a line you believe is right, stop and
  report the line. Do not loosen a pattern.
- Update the module's doc comment and the scope comment. They describe the old scope.

**What to expect:** I ran the current patterns over all 623 tracked text files, and they find
nothing. So a failure comes from the two new shapes, or from a file added since.

## 3. Show it failing

As planted tests that stay, built from parts like the present ones:

- a keyword at the end of a line and its number on the next, in a `///` comment, a `#` comment,
  a Markdown paragraph and a Markdown quote (`>`);
- "Request" plus a number, on one line;
- **and passing:** a keyword at a line's end followed by an ordinary word, and by a number of one
  or two digits.

As one-time proofs in a scratch worktree, first failure line pasted for each:

- a citation planted in `ROADMAP.md`, in a file under `rfcs/`, in one under `docs/`, and in one
  under `packaging/`;
- one planted in `rfcs/README.md` outside the index block fails, and inside it passes;
- commit 2 without commit 1 fails on exactly the three comments of §1;
- a Git command that fails makes the test fail.

## 4. Checks

- Local: format, then clippy and tests of the three crates, since commit 1 touches each. Use the
  project's heat guard.
- CI: the full matrix runs, because code changes. **Windows matters here:** Git prints `/` in its
  paths there, and the checkout may use CRLF line ends.
- The Docs job runs the whole suite, so from now on a documentation-only change meets this guard
  too. Nothing to change in the workflow.

## The checkout

- It is shared. No `git stash`, `git reset`, file moves, or reverting tracked files for a baseline.
  Use a scratch worktree with its own target folder, and remove it afterwards.
- Commit only your own paths. Messages cite "RFC-082 stage 3", never a private document. No AI
  attribution.

## Report

One report, filed and numbered as usual, without waiting for CI: the commits, the proofs of §3,
the CI run's id, and any line you stopped on.

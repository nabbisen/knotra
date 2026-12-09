# RFC-079 handoff: a file knotra cannot read is kept, and explained

**Where this file lives, decided in writing:** it implements an accepted RFC, so it lives under
`rfcs/handoffs/`, in RFC-079's own folder.

Read RFC-079 first (`rfcs/accepted/079-a-file-knotra-cannot-read-is-kept-and-explained.md`), all of
it. The texts are the owner's, as accepted: use them exactly.

**Start now.** Baseline: `origin/main` (the commit that accepts RFC-079, or later). **Four
commits** (§1–§4), one review request. No version change. No CHANGELOG entry: I word it at release
preparation.

**This may run alongside** `rfcs/handoffs/033-ui-ux-foundation-shell-and-overlay-contracts/footers-and-reasons.md`.
Both add catalog keys, and the two may take turns committing on `main`. Each commit passes all
the gates in §5 before it is pushed. **The banner's controls follow that handoff's rules:**
- every control is available or says why;
- a reason never moves or hides a neighbour.

**The checkout rules hold:** no `git stash`, `git reset`, `commit --amend` or file moves in the
shared checkout; a pushed commit is never rewritten.

**This handoff is immutable.**

## 1. Commit 1: read each value on its own (D1)

- `load_config` reads the file into a `toml::Table` (as it does today). Then **each key is
  converted on its own**. A key whose value fails falls back to `AppConfig::default()`'s value for
  that key alone, and its name is recorded.
- **Keep one path, not two.** `resolve_theme_key` (RFC-070 D1) is today's special case of this
  rule; fold it in, so that `theme` is not handled twice. Its compatibility mapping from
  `dark_theme` stays.
- The snaps that follow (`nearest_zoom_step`, RFC-073 D12's selects) run after, unchanged.
- **The result says what happened.** For example, a `ConfigRead` with three cases: all read; some
  keys fell back (their names); the syntax failed (the parser's message). Not a formatted string:
  the banner (§3) builds its own sentence from it.
- **Tests:**
  - **every key, by instrument:** serialize `AppConfig::default()` to a table, and for each of its
    keys write a value of the wrong kind. Then assert three things:
    - that key is at its default;
    - every other key keeps a non-default value you set;
    - the key is named in the result.

    A new field in `AppConfig` must be covered without editing the test;
  - broken syntax: every value is the default, and the result carries the parser's message;
  - `theme` keeps its RFC-070 tests, all passing.

## 2. Commit 2: never lose the file, never write it behind the user's back (D2)

- **One gate for every write.** Today `save_config` is reached from two `persist_config`
  functions (`app/workspace.rs:36`, `app/misc.rs:465`) and 17 calls. Make one function the only
  way knotra writes `config.toml`, and put D2's rule there:
  - **D2 a (some keys fell back):** before the first write in a session, keep the file as
    `config.toml.unreadable` (`-2`, `-3`, … if taken), byte for byte. Then write. Afterwards,
    write normally.
  - **D2 b (broken syntax):** do not write. Changes apply in memory for this session.
  - **The copy fails:** do not write; the session-only sentence shows (§3).
- **Read again** (D2 b): reads the file again and applies what it reads, as a fresh start would.
  - If it now reads fully, the banner goes.
  - If some keys fall back, it becomes case a.
  - If the syntax still fails, the banner stays, with the new parser message under Show details.
  - A setting that "takes effect after restart" (RFC-073 D13) is stored but not applied, as when
    it is changed in Settings.
- **Use default settings** (D2 b): keep the copy as in a, then write the current settings. From
  then on, normal.
- **Tests:** all of RFC-079's D2 tests, written against the real gate, in a `tempfile::TempDir`.
  Each test asserts on **bytes**: the original file's bytes, unchanged or in the copy.

## 3. Commit 3: the banner (D3), and the guide

- **Where:** at the top of the dashboard, above the chips, with the warning mark (RFC-073 D9). It
  is a row in the layout and pushes the list down. It never draws over anything.
- **The startup warnings leave `status_bar`.** Today they are joined into it as text (`app.rs:63`).
  They become state the banner reads. `status_bar` keeps its other uses.
- **Texts:** RFC-079 D3's table, exactly, in both languages, as whole catalog templates
  (Task 144's rule).
  - `{names}` is the settings' own Settings labels, joined with `plain.list_separator` through
    `placeholders::join_list`.
  - A key with no Settings label is `startup.internal_value`. Give the table of key → label you
    used.
- **Show details:** the parser's own text, unchanged, in a selectable block. Nothing raw appears
  outside it.
- **×** closes the banner for this run.
- **The guide:**
  - `docs/src/reference/config.md:25` says "A corrupt or missing config causes knotra to start
    with safe defaults and display an error in the status bar". That is now false. Rewrite it:
    - what happens when one value is wrong;
    - what happens when the file cannot be read;
    - where the kept copy goes;
    - what Read again and Use default settings do.
  - A missing file is not an error, and the page should say so.
  - Check `docs/src/reference/faq.md`, `docs/src/guide/settings.md` and `README.md` for any
    sentence this makes false. Name each page you checked.
- **Tests:**
  - both languages: the banner's text is the catalog sentence;
  - no parser text appears before Show details;
  - × hides the banner.
  - **Measured, at 150 % in an 800 × 600 window** (533 × 400 logical), in Japanese: the list's
    first heading lies wholly below the banner, and the banner's controls lie wholly inside the
    window.

## 4. Commit 4: unreadable workspace files are reported (D4)

- `load_workspaces` already returns its errors, which only reach `tracing::warn!` (`app.rs`). The
  banner reports them: `startup.workspace_unreadable` with the count. Each file's path and error go
  under Show details.
- The files are never written. Say how you confirmed it: a test that compares bytes.
- If every file is unreadable, "My Workspace" is still made, and the banner explains why.
- **Tests:** RFC-079's D4 tests.

## 5. Gates, on Rust 1.95, before each push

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

**Run each line as written.** The total was 742 (570 + 67 + 105) before either handoff. State the
baseline count you start from. Paste every `test result` line, and add them up.

## 6. Evidence

Live, with `gui-session.sh`, at 1280 × 720, settings A (English, 100 %, Light) and B (Japanese,
150 %, Dark), in `.git-exclude/evidence/rfc-079/`, with an index. These are new screens, so
"after" only, plus one "before" of the broken-syntax start, from the baseline in a scratch
worktree with its own target folder.

- **The bad file goes into the session's own isolated `XDG_CONFIG_HOME`, nowhere else.** The script
  that writes it:
  - takes an absolute `/tmp` root;
  - checks its working directory before each write;
  - runs no `git` command.

  Report knotra's `git status` and reflog after it.
- **The states:**
  1. one wrong value: the banner naming it;
  2. broken syntax: the banner;
  3. 2 with Show details open;
  4. 2 after the file is fixed and Read again is pressed;
  5. 2 after Use default settings, showing the kept path;
  6. one unreadable workspace file: the banner.
- **Measurement (Review 356 F1):** each number comes from a 1 px outline drawn on a copy saved as
  `<name>-measured.png`, and looked at before the number is written down.
- **Privacy:**
  - the strict chunk check, by a script, pasted;
  - then, **per image**, every path, name and time on screen.
  - These images will show a path: **say whose folder it is.** It must be the session's own
    `/tmp` folder.

## 7. Report

- Each commit, with its tests failing on the baseline where a behaviour changes, then passing.
- The key → label table; the guide pages checked.
- The evidence, with its index and the measured copies.
- Gates, pasted, with each crate's counts and their sum.
- **CI's result for each commit once its run has finished, with the ids.**
- knotra's status, reflog (pasted) and `git worktree list`.

# RFC-079 handoff, Amendment A1: loose ends from Review 357

To: `rfcs/handoffs/079-a-file-knotra-cannot-read-is-kept-and-explained/implementation-handoff.md`.
Read Review 357 (`.git-exclude/reviewed/357-rfc-079-review.md`) first. **Immutable.**

**Start now.** Baseline: `origin/main` (`6024fe7` or later). **One commit**, then the evidence, then
one review request. The checkout rules hold:
- no `git stash`, `git reset`, `commit --amend` or file moves in the shared checkout;
- a pushed commit is never rewritten;
- the commit passes every gate in the handoff's §5 before it is pushed.

## 1. One way to apply a loaded config (F1)

- One function applies a loaded `AppConfig` to `AppState`: the config, the theme, the catalog, and
  `settings_edit` (`SettingsEdit::from_config`). Add anything else you find that is built from the
  config once.
- **Enumerate by instrument:** list every `AppState` field initialised from `config` in
  `new_with_paths` and `app::init`, with the command and its output.
- Start-up and Read again both call this function. No other place applies a whole config.
- **Test:**
  - start with `external_editor = "/tmp/a"`;
  - change the file to `"/tmp/b"`;
  - Read again;
  - `settings_edit.external_editor` is `"/tmp/b"`.

  Show it failing on the baseline.

## 2. A broken file always says its changes are for this session (F2)

- In case b (`ConfigRead::Unreadable`), the banner always includes `startup.settings_session_only`.
- Keep it, as now, for a failed copy in case a.
- Test both languages. Show the case b test failing on the baseline.

## 3. One sentence per line (F3)

- The banner draws each sentence as its own line. Remove `sentences.join(" ")`.
- **Guard:** extend `catalog_sentence_guard`'s join scan so that a non-test `.join(" ")` over
  displayed text fails, unless it is allow-listed with a reason. Enumerate today's `.join(" ")`
  sites, give a verdict on each, and show the guard failing with the banner's join restored.

## 4. Every field named in the label table (F4)

- `settings_label_key` lists every `AppConfig` field by name. The internal ones are `None`
  **explicitly**, so no `_` arm sends an unknown field to "an internal value".
- **Test:** using Commit 1's instrument (the keys of the serialized config), every key appears in
  the table.
  - Show it failing with one field's line removed.
  - If a wildcard arm is left in place, the test must still fail for an unlisted key.

## 5. The banner's actions inside the banner (F6)

- Show details, Read again and Use default settings are drawn **inside** the banner's box, under
  its sentences.
- The details block, when open, is inside the box too.
- Extend `notice` to carry actions, as it now carries `dismiss`.
- The conflict overlay's call (`overlays/conflict.rs`) passes none and looks exactly as before:
  **show it identical**, by a pixel comparison of before and after.
- RFC-033 A1's rules hold:
  - every action is available or says why;
  - a reason never moves or hides a neighbour.
- Measured at 533 × 400 logical in Japanese: the actions lie wholly inside the window and inside
  the banner.

Also correct `use_default_settings`'s doc comment: it writes the current settings, in-session
changes included.

## 6. Evidence (F5)

In `.git-exclude/evidence/rfc-079/a1/`, with its own index. Settings **A (English, 100 %, Light)**
and **B (Japanese, 150 %, Dark)**, at 1280 × 720. This build only: these are new screens.

**Live** (start-up states, so no clicks are needed). In both settings:
1. case a, one wrong value;
2. case b, broken syntax;
3. D4, one unreadable workspace file.

**Headless, labelled `-headless` in the file name.** Build each state through the real handlers:
call `app::update` with `StartupBannerMessage::ShowDetailsToggled` or
`UseDefaultSettingsRequested`, and with a real settings change for item 6, against files in a
`TempDir`. Do not set fields directly. Set `window_width` and `window_height` to the window's
logical size. In both settings:

4. case b with Show details open;
5. case b after Use default settings, showing the kept path;
6. case a after the first save, showing the kept path.

**Paths:** these images show paths. Say whose folder each one is: the session's own isolated
config folder, or the probe's `TempDir`, under `/tmp`. Neither may be a home folder.

**Measurement:** any number comes from a 1 px outline drawn on a copy saved as
`<name>-measured.png`, and looked at before the number is written.

**Privacy:**
- the strict chunk check, by a script, pasted;
- **per image**, every path, name and time on screen.

The tooling problems you found (`wtype` focus drift, `xwayland-satellite` exiting with its client)
are worth their own small chore. Note them in the request's last section; do not fix them here.

## 7. Report

- The commit, with each test failing on the baseline, then passing.
- §1's enumeration; §3's `.join(" ")` verdicts.
- The evidence, with its index.
- Gates, pasted, with each crate's counts and their sum (baseline 769).
- **CI's result once the run has finished, with its id.**
- knotra's status, reflog (pasted) and `git worktree list`.

# RFC-079 - A file knotra cannot read is kept, and explained

| Field | Value |
|---|---|
| Status | Implemented (main: 8c7b5db, c0f0525, 354722e, 6024fe7), with handoff Amendments A1 (e6ba4e2) and A2 (862e02e) |
| Decided by | project owner, 2026-12-09 - D1-D4 and the texts accepted, with 「既定の設定」 changed to 「デフォルト設定」 (and 「既定値」 to 「デフォルト値」) |
| Priority | High - one typo in `config.toml` loses every setting in it, silently, the first time the user adds a project |
| Effort | Medium - per-key reading, one rule at the write, Read again, one banner with catalog texts, tests, captures |
| Target | 0.38.0 |
| Related files | `crates/knotra-app/src/config.rs` (`load_config`, `save_config`), `crates/knotra-app/src/app.rs:56-70` (the startup warning), `crates/knotra-app/src/app/{workspace,misc}.rs` (`persist_config`), `crates/knotra-app/src/persistence.rs:41-75` (`load_workspaces`), `crates/knotra-app/src/view/dashboard/mod.rs:103` (`status_bar`), `crates/knotra-ui/src/i18n.rs` |
| Related RFCs | RFC-072 (remove knotra's data safely: knotra never destroys what it did not make without asking), RFC-073 (calm by default), RFC-021 (plain language) |
| Found by | Review 355 §3, W1 and W2 (Task 142's captures a/26 and b/24, then the code) |

## Problem

- **P1. An unreadable settings file is overwritten.**
  - `load_config` falls back to the defaults when `config.toml` does not parse.
  - The next `save_config` writes those defaults over the user's file, and knotra saves
    settings by itself: adding a project saves the folder it came from (`workspace.rs:405`,
    `:578`), among 17 automatic saves.
  - So a user who mistypes one line in `config.toml` loses every setting in it, without being
    asked. They never see the defaults being written.
- **P2. The warning is the parser's own text.**
  - It is drawn as plain text in the dashboard's status line: "config.toml parse error (using
    defaults): TOML parse error at line 1, column 10", TOML's `|`/`^` diagram, then
    "Path: …".
  - It is in English on a Japanese screen.
  - It has no mark and no action, and cannot be closed.
  - At 150 % it is drawn over the list (b/24 cuts the 「対応が必要 (1)」 heading through).
- **P3. An unreadable workspace file disappears without a word.**
  - `load_workspaces` skips a file that does not parse and only logs it (`tracing::warn!`).
  - That workspace, and its project list, is simply gone from the app.
  - If every file is unreadable, knotra starts with a new, empty "My Workspace", and the user
    reads that as "my projects are gone".
  - The file itself is not overwritten, since files are named by id. But nothing says it exists.

## Who meets this, and what each needs

Weighing safety and ease means asking who reaches an unreadable file:

- **Most users never open `config.toml`.** knotra writes it atomically, so it is rarely damaged by
  knotra itself. When it is unreadable, the cause is outside the user's view: a sync conflict, a
  disk fault, or a file left by another version. They need knotra to keep working and keep
  remembering their choices, with one clear sentence and one obvious button. They should never be
  asked to edit a file.
- **A few users edit the file by hand.** Their mistake is almost always one value: a misspelt
  theme, a word where a number goes. Now and then it is the syntax: a missing quote or bracket.
  They need knotra to keep everything else they wrote, to point at the mistake, and to leave their
  file where it is so that fixing it is enough.

No single rule serves both if knotra treats every fault as "the whole file is unreadable". So the
design narrows the fault first (D1). Only then does it decide what to keep and what to write (D2).

## Design

### D1. Read everything that can be read

**One bad value costs only that value.** knotra already does this for `theme` (RFC-070 D1:
`resolve_theme_key`): an unknown theme falls back to the default while every other setting loads.
D1 makes it the rule for every key:
- each setting is read on its own;
- a value of the wrong kind, or one knotra does not know, falls back to its default alone;
- the rest load as written.

Only a file whose **syntax** cannot be parsed at all (an unclosed quote or bracket) leaves knotra
with nothing to read.

So a hand edit with one wrong value no longer resets anything else. This is the common case, and it
becomes calm: one setting at its default, and the banner names it.

### D2. The user's file is never lost, and never changed behind their back

**a. Some values could not be used** (the file parses):
- knotra works normally, and saves normally;
- the **first** time it saves, it first keeps the user's file as `config.toml.unreadable`
  (`-2`, `-3`, … if the name is taken), so the bad line is still there to read;
- it keeps one copy per episode, never one per start.

**b. The file's syntax is broken** (nothing could be read):
- knotra uses the defaults, and **does not write the file**. The user's file stays exactly where
  it is, so a hand editor fixes it and is done;
- settings changed meanwhile last until knotra closes, and the banner says so;
- the banner offers two ways forward, both one click:
  - **Read again:** reads the file again after it has been fixed, and applies it without a
    restart. Settings marked "Takes effect after restart" (RFC-073 D13) still need one;
  - **Use default settings:** keeps the file as `config.toml.unreadable`, then saves knotra's
    current settings in its place. From then on knotra saves normally. This is for the user who
    never touched the file and does not want to.

In both a and b: if keeping the copy fails, knotra does not write, and the banner says the settings
are for this session only.

**Why not one rule for both?**
- "Always keep a copy and write" (my first draft) is easy for most users. But a hand editor's whole
  file disappears behind a renamed copy the moment they change the zoom, and putting it back means
  renaming files by hand.
- "Never write until fixed" protects the file, but asks a user who never touched it to fix it.
- D1 makes case b rare, and b's two buttons give each kind of user their own way forward, with
  nothing done to the file until someone chooses.

### D3. The banner says what happened, what knotra did, and what to do

At the top of the dashboard, above the chips, with the warning mark (RFC-073 D9), in the user's
language. It is laid out like any other row: it pushes the list down and never draws over it.

- **One or two plain sentences** (texts below). The parser's own text, with its line, column and
  `^` diagram, appears **only** under Show details, in a selectable block, unchanged.
- **Actions:**
  - Show details;
  - in case b only, Read again and Use default settings;
  - **×**, which closes the banner for this run. It comes back on the next start while the cause
    remains.
- **Case a names the settings** by their Settings label (「テーマ」, "Zoom"), joined with
  `plain.list_separator`. A key with no Settings label is named "an internal value" (「内部の値」).
- **Unresolvable folders** (`AppPaths::resolve`'s warning) use the same banner, with one sentence.

**Texts** (owner approval needed, as RFC-073 D16):

| Key | English | Japanese |
|---|---|---|
| `startup.settings_partly_unread` | knotra could not use some values in its settings file, so these use their defaults: {names}. | 設定ファイルの一部の値を使えなかったため、次の項目はデフォルト値になっています：{names} |
| `startup.settings_unreadable` | knotra could not read its settings file, so it is using the default settings for now. Your file has not been changed. | 設定ファイルを読み込めなかったため、いまはデフォルト設定を使っています。ファイルは変更していません。 |
| `startup.settings_session_only` | Settings you change now last until knotra closes. | いま変更した設定は、knotra を閉じるまで有効です。 |
| `startup.settings_kept` | Your earlier file was kept as {path}. | 元のファイルは {path} として残してあります。 |
| `startup.read_again` | Read again | もう一度読み込む |
| `startup.use_defaults` | Use default settings | デフォルト設定を使う |
| `startup.internal_value` | an internal value | 内部の値 |
| `startup.workspace_unreadable` | knotra could not read some workspace files ({n}). They are left as they are; see the details. | {n} 件のワークスペースファイルを読み込めませんでした。ファイルはそのまま残っています。詳細を確認してください。 |
| `startup.folders_unresolved` | knotra could not find its usual folders, so it is keeping its data in {path}. | 通常のフォルダーが見つからないため、データを {path} に保存しています。 |

### D4. An unreadable workspace file is reported, not skipped silently

- The same banner, with `startup.workspace_unreadable`. Each file's path and error are under Show
  details.
- The files are left untouched. knotra names workspace files by id, so it never writes over one.
- If every file is unreadable, "My Workspace" is still made, so the app can be used, and the
  banner explains why it is empty.

## Tests

- **D1:**
  - a file with a wrong-typed `zoom_percent` and a custom `language`: the language loads, zoom is
    100, and the banner names Zoom;
  - the same for each setting key, enumerated from `AppConfig`'s fields by instrument, not from
    a list in the test.
- **D2 a:**
  - adding a project writes `config.toml.unreadable` with the original bytes, then a
    `config.toml` that parses and keeps the custom `language`;
  - a second start makes no new copy;
  - a taken name gets `-2`.
- **D2 b:**
  - with broken syntax, adding a project and changing zoom leave `config.toml`'s bytes unchanged;
  - Read again, after the file is fixed, applies it;
  - Use default settings writes the copy and then a file that parses;
  - with the copy failing, nothing is written and the session-only sentence shows.
- **D3:**
  - in both languages, the banner reads the catalog sentences;
  - no parser text appears until Show details;
  - × hides the banner;
  - at 150 % in an 800 × 600 window, the list's first heading lies wholly below the banner
    (measured).
- **D4:**
  - one unreadable workspace file of two: the readable one loads, the banner counts 1, and the
    unreadable file's bytes are unchanged;
  - all unreadable: "My Workspace", and the banner.

## Out of scope

- Repairing the file, or pointing at the bad line in the interface. Show details carries the
  parser's own line and column.
- A value that parses but is out of range: already snapped to the nearest step (RFC-071 D11,
  RFC-073 D12).
- Keys a newer knotra wrote that this one does not know are dropped on save today. That is worth
  its own look, but it is not this RFC.

## Decision needed

1. **D1 with D2 a and b, as recommended:**
   - read each value on its own;
   - keep a copy before the first save when some values failed;
   - never write a file with broken syntax until the user fixes it (Read again) or chooses Use
     default settings.
2. The texts in D3.

*Revised 2026-12-09 after the owner's note ("both safety and easiness are important to users").
The first draft's single rule, always rename then write, is replaced by D1 and D2 above, for the
reasons under D2.*

**Accepted by the owner on 2026-12-09** ("All except it are accepted"). One change in the texts:
「既定の設定」 became 「デフォルト設定」, and so 「既定値」 became 「デフォルト値」, in the owner's
words. The handoff is `rfcs/handoffs/079-a-file-knotra-cannot-read-is-kept-and-explained/implementation-handoff.md`.

**Implemented** in 8c7b5db, c0f0525, 354722e and 6024fe7, with handoff Amendment A1 (e6ba4e2:
Read again refreshes Settings, one sentence per line, every field named, actions inside the
banner) and Amendment A2 (862e02e: one look for the banner, no control squeezed, the kept copy
always named). Reviews 357, 358 and 359.

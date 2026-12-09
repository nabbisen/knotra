# RFC-079 - A file knotra cannot read is kept, and explained

| Field | Value |
|---|---|
| Status | Proposed |
| Decided by | (the owner) |
| Priority | High - one typo in `config.toml` loses every setting in it, silently, the first time the user adds a project |
| Effort | Small to medium - one rule at the write, one banner, catalog texts, tests, captures |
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

## Design

### D1. knotra never writes over a settings file it could not read

When `config.toml` did not parse at start-up, the **first** time knotra would write it, it first
**renames** the unreadable file to `config.toml.unreadable` (`.unreadable-2`, `-3`, … if that name
is taken). Then it writes. After that it saves normally.

- The user's text is kept, whole, beside the new file, and the banner (D2) says where.
- Nothing is copied at start-up, so starting knotra ten times with the same broken file leaves
  one kept file, not ten.
- If the rename fails, knotra **does not write**. The setting applies for this session only, and
  the banner says it could not be saved.

*Alternative, not recommended:* never write while the file is unreadable, keeping every change
for this session only, until the user fixes the file. That is safer for the file, but zoom, theme
and "last folder" would silently stop being remembered, which is itself confusing.

### D2. The warning is a banner in the user's language

At the top of the dashboard, above the chips, with the warning mark (RFC-073 D9):

- **Unreadable settings:**
  - "knotra could not read its settings file, so it is using the default settings."
  - After D1's rename: "Your file was kept as {path}."
- **Unresolvable folders** (`AppPaths::resolve`'s warning): one sentence of the same kind.
- **Show details** opens the parser's own text, unchanged, in a selectable, copyable block. This
  is the only place raw text appears.
- **×** closes the banner for this run. It comes back next start if the cause is still there.
- It is laid out like any other row: it pushes the list down and never draws over it.

**Texts** (owner approval needed, as RFC-073 D16):

| Key | English | Japanese |
|---|---|---|
| `startup.settings_unreadable` | knotra could not read its settings file, so it is using the default settings. | 設定ファイルを読み込めなかったため、既定の設定を使っています。 |
| `startup.settings_kept` | Your file was kept as {path}. | 元のファイルは {path} として残してあります。 |
| `startup.settings_not_saved` | Settings changed now cannot be saved, so they apply until knotra closes. | 変更した設定は保存できないため、knotra を閉じるまでの間だけ有効です。 |
| `startup.workspace_unreadable` | knotra could not read some workspace files ({n}). They are left as they are; see the details. | {n} 件のワークスペースファイルを読み込めませんでした。ファイルはそのまま残っています。詳細を確認してください。 |
| `startup.folders_unresolved` | knotra could not find its usual folders, so it is keeping its data in {path}. | 通常のフォルダーが見つからないため、データを {path} に保存しています。 |

### D3. An unreadable workspace file is reported, not skipped silently

The same banner: `startup.workspace_unreadable`, with each file's path and error under Show
details. The files are left untouched. If every file is unreadable, the new "My Workspace" is
still made, so the app can be used, and the banner explains why it is empty.

## Tests

- **D1:**
  - an unreadable `config.toml`, then adding a project: `config.toml.unreadable` holds the
    original bytes, and `config.toml` parses;
  - a second start with the new file makes no new kept file;
  - a taken name gets `-2`;
  - with a failing rename, `config.toml` is unchanged and the setting applies in the session.
- **D2:**
  - in both languages, the banner reads the catalog sentence;
  - no parser text is shown until Show details;
  - × hides it.
  - Measured at 150 % in an 800 × 600 window: the list's first heading lies wholly below the
    banner.
- **D3:**
  - one unreadable workspace file among two: the readable one loads, the banner counts 1, and the
    file's bytes are unchanged;
  - all unreadable: "My Workspace" and the banner.

## Out of scope

- Repairing the file, or pointing at the bad line in the interface. Show details carries the
  parser's own line and column.
- A settings file that parses but holds a value out of range: already snapped (RFC-071 D11,
  RFC-073 D12).

## Decision needed

1. D1 as recommended (keep the file by renaming it at the first write), or the alternative
   (never write while unreadable).
2. The texts in D2.

# RFC-072 - Remove knotra's data safely

| Field | Value |
|---|---|
| Status | Accepted |
| Priority | High - knotra keeps project paths, workspace names and command history, and they stay on disk after an uninstall with nothing to tell the user (Review 258: the one postponed item that touches privacy) |
| Effort | Medium - one removal function with its safety checks, one confirmation, one closing step; the "Your data" part is RFC-073 D18 |
| Target | Together with RFC-073 D18, once the owner's check of both on Windows is done. Moved from 0.38.0, then from 0.39.0, while that check is outstanding. Stage 1 is implemented on the branch `rfc-072/stage-1` (seven commits, 2026-11-30 to 12-01, tip `23f0ce4`). It is kept off `main` until that check, and must be brought up to date with `main` before it merges. |
| Decided by | project owner, 2026-11-30 - "RFC 072 is accepted.", with its texts and D2's "Remove and close" (Review 338 §3); Amendments A2 (Review 339 §4) and A3 (Review 340 §6) accepted the same day |
| Related files | `crates/knotra-app/src/config.rs` (`AppPaths`), `crates/knotra-app/src/persistence.rs`, `crates/knotra-app/src/atomic_write.rs`, the Settings view, `crates/knotra-ui/src/i18n.rs`, the new "Your data" page in `docs/src/`, `README.md` |
| Related | Issue #6 ("config: remove .config app dir to clean it up"); Review 246 §3 (first outline); Reviews 258, 259 §2 and 323 §2 (the split, and why it waits for measured facts); RFC-073 D17 and D18 ("Your data"); RFC-067 (a destructive step asks first) |

## Summary

knotra keeps three things of its own: its settings, the workspaces (each a list of project
folders), and a history of what it did. Uninstalling knotra does not remove them on every
platform, and nothing tells the user they are there.

This RFC adds one explicit action, in Settings → Advanced, beside RFC-073's "Your data":

- **remove knotra's own data**, after a confirmation that names every folder;
- **never touch a project**, guaranteed by checks that refuse rather than guess;
- **then close**, so that nothing is written again.

## Problem

Measured in the code at `84aeda7` (`config.rs:222-266`, `persistence.rs:79-141`).

- **P1. What stays behind.**
  - Settings: `<config>/knotra/config.toml`. It includes `last_project_parent`, a folder path.
  - Workspaces: `<config>/knotra/workspaces/<id>.toml`, each with its project folders.
  - History: `<local data>/knotra/history/<time>_<id>.json`, one file per operation run.
  - `<config>` and `<local data>` are the system's own folders (`dirs::config_dir()`,
    `dirs::data_local_dir()`).
- **P2. Removing them by hand is unsafe for most users.** The folders are hidden, differ per
  platform, and sit beside other applications' data.
- **P3. Three traps that a careless removal would fall into:**
  - **The fallback.** If the system folder cannot be found, knotra uses the **current
    directory** (`config.rs:237-260`). A removal there could delete from wherever knotra was
    started, which may be a project.
  - **Links.** `atomic_write` writes **through** a symbolic link (`resolve_write_target`), so
    `config.toml` or a whole `knotra` folder may be a link into a dotfiles repository, which may
    itself be a registered project.
  - **Writes after removal.** A running operation writes history when it ends, and settings are
    saved on change. Either would recreate what was just removed.

## Design

### D1. Where it is

- In Settings → Advanced, inside RFC-073 D18's "Your data" part, after the folders it lists:
  **"Remove knotra's data…"**.
- Advanced is closed by default (RFC-073 D11). The action is never in the main flow.
- Danger style, as RFC-067's destructive step is.

### D2. The confirmation

A dialog, in the order a reader needs it:

1. what goes: the settings, the workspaces (the list of project folders), and the history;
2. **every folder in full**, as resolved on this machine, one per line;
3. **"Your projects and their files are never touched."**;
4. "This cannot be undone. knotra closes when it is done.";
5. **Cancel**, with the focus, and **Remove and close**, in danger style.

Escape and × cancel. Nothing is removed before **Remove and close**.

### D3. What is removed: knotra's own files, by name

Not a recursive delete of the folders. Only what knotra writes:

- `config.toml`;
- `workspaces/*.toml`;
- `history/*.json`;
- the `.tmp` sibling that `atomic_write` names for each (`<name>.tmp`), left by an interrupted
  write.

Then `workspaces/`, `history/` and each `knotra/` folder, **only if empty**.

Anything else found there is **left in place, and named** in D6's result. A user's own files,
or a future version's, are never removed by a guess.

### D4. It refuses rather than guesses

The action is **unavailable**, with its reason shown (RFC-075), when:

- **either folder came from the current-directory fallback** (P3). The reason says knotra could
  not find the system's folder;
- **an operation is running.** It reuses `plain.activity.busy`, "Wait for the current operation
  to finish.".

Then, after **Remove and close** is pressed and before anything is removed, knotra checks again.
It stops, removes nothing, and says why if:

- **any path it would remove is a link,** or lies under one. The link is the user's: it is
  neither followed nor removed, and it is named;
- **any path it would remove is inside a project, or holds one.** This covers every project in
  **every** workspace, compared by canonical path, as `same_folder` does (RFC-076);
- **an operation started** in the meantime.

### D5. Nothing is written after the removal

- From the moment the removal starts, every save is a no-op: settings, workspaces and history.
- When it ends, knotra closes, writing nothing.
- The next start is a first start.

### D6. The result, before closing

The dialog changes to the result:

- **Done:** "knotra's data was removed." with **Close knotra**;
- **Partly done** (a file could not be removed, or D3 left something): what is left, each path in
  full, and the same **Close knotra**.

Closing is the only way on: the in-memory state no longer matches the disk.

### D7. What it never does

- It never touches a project, a repository, Git's or Jujutsu's own settings, or credentials.
- It never removes the program. The "Your data" page says how, per way of installing:
  - `cargo uninstall knotra`;
  - delete the unpacked folder (tar.gz, macOS zip, Windows zip);
  - the Store: uninstall from Windows Settings.

### D8. The Windows Store slot

- The Store package may keep knotra's writes in its own storage, and its uninstall may remove
  them.
- **Amendment A1** fills this slot from the owner's checklist (RFC-073 D17):
  - where the files really are under the Store package;
  - whether D2 names the right folders there;
  - whether the action is needed there at all, or the page should say that uninstalling
    removes everything.
- **Until A1 is accepted, nothing of D1–D6 ships** (Review 323 §2). Stage 1 can be built and
  tested before it.

## Texts for the owner

All new except where marked. **The owner's wording is final.** The folder paths are composed,
never part of a key.

| Where | English | Japanese |
|---|---|---|
| D1, the action | Remove knotra's data… | knotra のデータを削除… |
| D2, the title | Remove knotra's data? | knotra のデータを削除しますか？ |
| D2, what goes | This removes knotra's settings, your workspaces (the lists of project folders) and the history of what knotra did, from: | knotra の設定、ワークスペース（プロジェクトフォルダーの一覧）、knotra が行った操作の履歴を、次の場所から削除します: |
| D2, the reassurance | Your projects and their files are never touched. | プロジェクトとその中のファイルには一切触れません。 |
| D2, no undo | This cannot be undone. knotra closes when it is done. | 元に戻すことはできません。完了すると knotra は終了します。 |
| D2, the button | Remove and close | 削除して終了 |
| D4, the fallback | knotra could not find this system's folder for its data, so it cannot remove it safely. | knotra がデータ用のシステムフォルダーを見つけられなかったため、安全に削除できません。 |
| D4, a link | Nothing was removed. This is a link, and knotra does not remove through links: | 何も削除していません。次はリンクのため、knotra はリンク先を削除しません: |
| D4, a project | Nothing was removed. This folder is part of a project: | 何も削除していません。次のフォルダーはプロジェクトの一部です: |
| D6, done | knotra's data was removed. | knotra のデータを削除しました。 |
| D6, partly done | Some items were left in place: | 一部の項目は残っています: |
| D6, the button | Close knotra | knotra を終了 |

Reused, unchanged: "Wait for the current operation to finish." (`plain.activity.busy`),
"Cancel".

## Requirements

- R1. D3's list is the only list of names. It is built from `AppPaths` and `atomic_write`'s
  temp-name rule, not repeated as strings. A test fails if a new file kind is written under
  either folder and the list does not know it.
- R2. **D4's refusals are each tested with a real fixture,** under an absolute temporary root
  (`assert_safe_root`):
  - the fallback;
  - a link at each of the `knotra` folder, `workspaces/`, `history/` and `config.toml`;
  - a project equal to, inside, or holding a knotra folder, in a workspace other than the open
    one;
  - an operation running;
  - an operation started after the confirmation.
  Each test asserts that every file is still there, byte for byte.
- R3. D3's "left in place": a foreign file in each folder survives, and is named.
- R4. D5: after the removal, an operation's end, a settings change and a workspace change each
  write nothing (tested through the real message path).
- R5. Keyboard: Cancel has the focus when the confirmation opens; Tab order; Escape cancels;
  disabled reasons per RFC-075.
- R6. Texts exact, in both catalogs; the label and description guards.
- R7. Captures under the GUI rules: the confirmation and both results, English and Japanese,
  with a `/tmp` fixture so that no real home folder appears.

## Stages

1. **The removal, with no interface.** A function in `knotra-app` (no new process, no shell),
   with D3–D5 and R1–R4. It can start once this RFC is accepted, before the Windows facts.
2. **The interface and the page,** after Amendment A1 and RFC-073 D18's texts:
   - D1, D2, D6;
   - the "Your data" page;
   - R5–R7;
   - the guide and `README.md`;
   - the CHANGELOG.

## Alternatives considered

- **Move the files to the system's trash.** Rejected. It is kinder to a mistake, but the paths
  stay on disk until the trash is emptied, which is what the user asked to end. It would also
  add a dependency whose behaviour differs per platform and under the Store package.
- **Delete the two `knotra` folders recursively.** Rejected. It removes whatever else is there,
  and some recursive deletes follow links.
- **A command-line `--remove-data`.** Not now. Older users use Settings; a flag can be added later
  on the same function.

## Out of scope

- Removing the program itself (D7).
- Any change to where knotra keeps its data.
- Flatpak (RFC-068, parked).

## Owner inputs

1. Acceptance, with the texts.
2. The Windows checklist (`.git-exclude/owner/windows-data/checklist.md`), for Amendment A1.

## Amendment A2 (accepted, 2026-11-30): a project is any repository, registered or not

Decided by the project owner, 2026-11-30: "Amendment A2 is accepted."

A1 is reserved for the Windows facts (D8).

**Found while writing stage 1.** D4 refuses when a knotra folder is inside a project, or holds
one, but checks only the projects in the workspaces. Two cases slip through:

- **A workspace file knotra cannot read.** Its projects are unknown, so D4 cannot check them.
- **A repository the user never added.** For example, `~/.config` kept in a dotfiles
  repository. The removal would delete files that repository tracks, which breaks D2's promise
  that projects and their files are never touched.

**Change:** D4 also refuses when any path it would remove lies inside, or holds, a folder with
`.git` or `.jj`, registered or not. That is RFC-076's definition of a project
(`knotra_vcs::scan::project_kind_at`), checked on every parent folder up to the root, and
inside the knotra folders.

- It uses D4's existing text, "This folder is part of a project:". No new text.
- **The cost:** someone who keeps `~/.config` (or their home folder) in a repository cannot
  remove knotra's data from inside knotra. The refusal names the folder, so they can remove it
  by hand and commit.

**Accepted.**

## Amendment A3 (accepted, 2026-11-30): a link above knotra's folder does not refuse

Decided by the project owner, 2026-11-30: "Amendment A3 is accepted."

**Found in stage 1's review (Review 340 §2).** D4 refuses when any path "is a link, or lies under
one", and stage 1's handoff checked every parent folder up to the root. Ordinary systems have
such links:

- **macOS:** `/var` is a link to `/private/var`.
- **Fedora's atomic desktops** (Silverblue, Kinoite, Bazzite, Bluefin): `/home` is a link to
  `/var/home`.

On those desktops, every user would be refused, and told that `/home` is a link. That is wrong,
and confusing. The same rule made 13 of stage 1's 18 tests fail when the temporary folder was
reached through a link, which is macOS's normal case.

**Change:**

- **A link at or below a knotra folder still refuses, as D4 says.** That covers the knotra folder
  itself, `workspaces/`, `history/` and each file. The user placed that link; knotra neither
  follows it nor removes it.
- **A link above a knotra folder does not refuse.** knotra resolves the folder to where it really
  is, and runs D4's project checks there:
  - the registered projects;
  - A2's any repository, on every parent of the real place, and of the path as written.

  If the real place is inside a repository (for example, `~/.config` linked into a dotfiles
  repository), A2 refuses.

**Why it is safe:** the files removed are still exactly knotra's own, by name, inside knotra's own
folder (D3). A link above that folder changes only where the folder is, never which files are
removed.

No new text. **Accepted.**

# RFC-072 handoff — Stage 1: the removal, with no interface

RFC: `rfcs/accepted/072-remove-knotra-s-data-safely.md` (D3, D4, D5; R1–R4). Read it first, and
Review 339.

**Start now.** Baseline: `origin/main` (`7ddf869` or later). No version change, no CHANGELOG, no
catalog text: stage 2 adds those, with the interface.

**This handoff is immutable.**

## 0. Where the work lives: a branch, not `main`

knotra is a binary crate. Until stage 2 calls it, stage 1's code is unused by the binary, so
clippy's `-D warnings` and the dead-code probe would fail on `main`. A suppression to hide that
would be exactly the clutter the owner rules out.

- **Work in a scratch worktree** (`.git-exclude/tmp/rfc-072-stage-1`), on a local branch
  `rfc-072/stage-1` from `origin/main`, with its own `CARGO_TARGET_DIR`. **Do not push it.**
- Stage 2 continues on the same branch. Both land on `main` together, rebased, when Amendment A1
  (the Windows facts) is accepted.
- **Never use `git stash`, `git reset`, file moves, or a tool that runs `git checkout` itself, in
  the shared checkout.**
- Tasks 137 and 138 run at the same time. Take nothing from them.

**Commits on the branch:**

1. §1–§2;
2. §3–§5;
3. §6, **only after the owner accepts Amendment A2.** Review 339 records the word. Until then,
   stop after commit 2 and file the review request.

## 1. Commit 1 — knotra knows where its data is, and whether it guessed

- **`AppPaths` records, per root, whether it was resolved or fell back** to the current
  directory (`config.rs:237-260`). The warning stays as it is.
- **The two knotra folders:** `<config>/knotra` and `<local data>/knotra`. When they are the
  same folder, they are **one** entry. On macOS, `dirs::config_dir()` and
  `dirs::data_local_dir()` are both `~/Library/Application Support`. Test it with equal roots.

## 2. Same commit — one list of knotra's own files (D3, R1)

A new module, `crates/knotra-app/src/data_removal.rs`.

- **The list:**
  - `config.toml`;
  - `workspaces/*.toml`;
  - `history/*.json`;
  - for each, the temp sibling `atomic_write` names.
- **The temp name comes from `atomic_write` itself.** Factor its rule (`atomic_write.rs:116`)
  into one function that both `write` and the list call. The string `".tmp"` appears once.
- **Write-site guard** (a text-scanning test, like `process_command_guard.rs`):
  - First, enumerate with an instrument every non-test call in `crates/knotra-app/src` that
    writes or creates in the file system: `atomic_write::write`, `fs::write`, `File::create`,
    `OpenOptions`, `create_dir_all`, `create_dir`. Paste the output.
  - The guard fails if one appears outside the sites you measured. A new kind of file in knotra's
    folders then cannot arrive without this list knowing.
  - Say, for each measured site, whether it writes into knotra's folders.
- **Round trip:** a test writes each kind through the real functions (`save_config`,
  `save_workspace`, `save_operation_log`, and a left-over temp file) into a temporary
  `AppPaths`. It removes them, and asserts both knotra folders are gone.

## 3. Commit 2 — the plan, and every refusal (D4, R2)

- **The plan:**
  - `plan(&AppPaths, all workspaces) -> Result<RemovalPlan, Refusal>`;
  - `RemovalPlan` holds the folders (for D2 to list) and the entries;
  - `Refusal` is data: the kind, and the path to name. **No text:** stage 2 maps it to D4's
    texts.
- **Fallback:** either root fell back, so the plan refuses.
- **Busy:** `OperationInterlock::is_busy` (`state.rs:428`).
  - **Enumerate the five callers of `persist_log`,** and show that each runs under the
    interlock.
  - Any that does not must also count as busy. Say which, if any.
- **Links:**
  - `symlink_metadata` on each knotra folder, `workspaces/`, `history/` and every listed file;
  - **and on every parent folder up to the root:** `~/.config` itself may be a link to a
    dotfiles folder.
  - A link anywhere refuses, naming the link.
- **Projects:**
  - Every project in **every** workspace, not only the open one.
  - Compared by canonical path:
    - a knotra folder equal to, inside, or holding the project refuses, naming the knotra
      folder;
    - a project whose folder is gone is compared by its stored path, made absolute;
    - a path that cannot be compared with certainty counts as a match.

## 4. Same commit — the removal (D3)

- **Order:**
  1. the plan's checks again, at once, before anything else;
  2. then the gate closes (§5);
  3. then each entry is removed.
- **Per entry, immediately before removing it:**
  - `symlink_metadata` again;
  - a regular file goes by `remove_file`;
  - a folder goes by `remove_dir`, only when empty.
- **Never `remove_dir_all`.** Extend the guard: it fails if `remove_dir_all` appears in
  `crates/knotra-app/src` outside tests.
- **Anything not on the list stays,** including any subfolder, which is not descended. It is
  named in the outcome.
- **One failure does not stop the rest.** Removing as much as possible serves the user's
  privacy.
- **The outcome:** removed, left in place, and failed (each with its path and the
  `io::ErrorKind`). Stage 2 shows it as D6's "Done" or "Partly done".

## 5. Same commit — nothing is written afterwards (D5, R4)

- **One gate, inside the write functions themselves**: `save_config`, `save_workspace`,
  `save_operation_log` and `delete_workspace_file`. It is checked before any I/O, including
  `create_dir_all`, and never at the call sites. Propose where it lives (for example, shared
  through `AppPaths`) and why it cannot be bypassed.
- A closed gate makes each of those functions return success, writing nothing.
- **Say whether knotra writes anything when its window closes.** If it does, the gate covers
  that too.

**Tests, through the real message path,** after the gate closes, one for each save site
(`app/misc.rs:481`; `app/workspace.rs:31, 37, 774, 853, 907`; `app/background/mod.rs:62`):

- nothing is written;
- no folder is created;
- every existing file is unchanged, byte for byte.

## 6. Commit 3 — Amendment A2, only after the owner accepts it

- **The plan also refuses** when any path it would remove lies inside, or holds, a folder with
  `.git` or `.jj`, registered or not:
  - every parent folder up to the root is checked with `knotra_vcs::scan::project_kind_at`;
  - so is every entry inside the knotra folders.
- **The refusal is the same project kind,** naming the knotra folder.
- **Tests:**
  - a fixture root holding `.git` above the knotra folders;
  - a `.jj` inside a knotra folder;
  - a workspace file that cannot be parsed, with the knotra folder inside an unregistered
    repository.

## 7. Tests (R2–R4), with fixtures under an absolute temporary root (`assert_safe_root`)

| Case | Expect |
|---|---|
| Every kind written, then removed | both folders gone |
| The config and data roots equal | one folder listed; all removed |
| Fallback, on each root | refused; nothing touched |
| A link at each knotra folder, `workspaces/`, `history/`, `config.toml`, and a parent | refused, naming the link; nothing touched |
| A project equal to, inside, or holding a knotra folder, in a workspace other than the open one | refused; nothing touched |
| A gone project stored under a knotra folder | refused |
| Busy at the plan; busy only at the second check | refused; nothing touched |
| A foreign file, and a foreign subfolder, in each folder | both survive, named; the folder stays |
| A file that cannot be removed (Unix: a read-only folder) | the rest are removed; the failure is named |
| Each save site after the gate closes | §5 |

**"Nothing touched" means:** every file's bytes are compared before and after, and no file or
folder was added.

## 8. Gates, on Rust 1.95, in the worktree

```
cargo +1.95 fmt --all --check
cargo +1.95 clippy --workspace --all-targets -- -D warnings -A dead_code
cargo +1.95 test -p knotra
cargo +1.95 test -p knotra-ui --features test-support
cargo +1.95 test -p knotra-vcs
git diff --check
cargo +1.95 clippy -p knotra --bin knotra -- --force-warn dead_code
cargo +1.95 deny --manifest-path Cargo.toml check advisories
```

**On this branch only,** clippy runs with `-A dead_code`. The binary does not call stage 1's API
yet. The dead-code probe then lists what is unused:

- paste it;
- show that every item it names is stage 1's new API, and nothing else.

Stage 2 calls that API, so on `main` both gates run unchanged, with no `-A`.

## 9. Docs

None in this stage. Nothing a user sees changes until stage 2, which writes the "Your data" page,
the guide and `README.md`.

## 10. Report

- §1–§6, each with its tests.
- The §2 enumeration and the §3 `persist_log` callers, pasted.
- Gates, pasted, with each crate's counts and their sum.
- `git log --oneline origin/main..rfc-072/stage-1` and `git diff --stat origin/main`.
- knotra's shared checkout: status, reflog (pasted) and `git worktree list`.

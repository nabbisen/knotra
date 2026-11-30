# RFC-072 handoff — Stage 1, fixes from Review 340

RFC: `rfcs/accepted/072-remove-knotra-s-data-safely.md` (D3, D4, A2, A3). Read Review 340 first.

**Start now.** On the same branch, `rfc-072/stage-1`, in the same worktree
(`.git-exclude/tmp/rfc-072-stage-1`), with its own `CARGO_TARGET_DIR`. New commits on top. No
rewriting of the three already reviewed. One review request.

**This handoff is immutable.**

## 0. The rules, unchanged and one new

- **Never use `git stash`, `git reset`, file moves, or a tool that runs `git checkout` itself, in
  the shared checkout.**
- **New: you may push `rfc-072/stage-1` to `origin`, for CI only** (Review 340 §4).
  - Run `gh workflow run ci.yaml --ref rfc-072/stage-1` after the last commit, and report the
    run once it has finished, with its id and each platform's result.
  - No pull request. No merge into `main`.

**Commits:**

1. §1 (F2–F5);
2. §2 (F6–F9);
3. §3 (A3), **only after the owner accepts Amendment A3.** Review 340's addendum records the word.
   Until then, file the review request after commit 2, without CI. Commit 3 then follows, with
   CI.

## 1. Commit 1 — the removal

**F2. One form of path on every platform.**

- `canonical_or_absolute` canonicalises the **nearest existing ancestor**, and joins the rest
  unchanged.
- A gone path then has the same form as a canonical one: Windows' `\\?\` prefix, and the real
  case of the part that exists.
- Correct the doc comment to say what is true.
- **Test:** a gone project under a knotra folder, as today. It must pass on Windows (§4).

**F3. Foreign entries directly in a knotra folder are named.**

- Name every entry in each knotra folder that is not on the list. Leave out `workspaces/` and
  `history/` themselves, which are reported their own way.
- **Tests:**
  - a foreign file in each knotra folder, with distinct roots;
  - the same with equal roots.

**F4. Only a regular file is removed.**

- Immediately before removing an entry, check its `symlink_metadata`:
  - a regular file goes by `remove_file`;
  - **anything else** (a folder, a link) stays, and is named in `left_in_place`. It is neither
    removed nor counted as failed.
- **Test:** a folder named `x.toml` in `workspaces/` stays, named, and the rest is removed.

**F5. An orphan temp file is knotra's own.**

- A file in `workspaces/` or `history/` whose name is the temp sibling of a name of that folder's
  kind (`<name>.toml.tmp`, `<name>.json.tmp`) is on the list, even when `<name>` does not exist.
- **Decide it with `temp_sibling` itself:** strip the suffix, recompute, compare. The string
  `".tmp"` stays spelled once.
- **Test:** an orphan in each folder is removed.

## 2. Commit 2 — the tests and the guard

**F6. No production `Default` for `AppPaths`.**

- Remove the derive.
- Test fixtures use a `#[cfg(test)]` constructor, beside `AppPaths::under`.
- The gate's field goes back to private.

**F7. Every gate test has its control.**

- For each of the six site tests, the same dispatch with the gate **open** writes the file that
  site writes. Assert that file.
- Then the existing test, with the gate closed, writes nothing.
- Every fixture in those tests uses `assert_safe_root`.

**F8. The guard sees every way to put a name in a folder.**

- Add `fs::copy`, `fs::rename`, `fs::hard_link`, and the `symlink` functions of
  `std::os::unix::fs` and `std::os::windows::fs`.
- Re-measure the map, paste it, and say for each new site whether it writes into knotra's
  folders.

**F9. A failing test leaves nothing behind.**

- The read-only test restores permissions in a drop guard, so a panic cannot leave a folder that
  cannot be deleted.

## 3. Commit 3 — Amendment A3, only after the owner accepts it

**The link check covers a knotra folder and what is below it:**

- the folder itself;
- `workspaces/` and `history/`;
- each entry.

**Parents above a knotra folder are not checked for links.**

**The project checks run on the real place.** For each knotra folder, use its canonical path:

- the registered projects, compared as today;
- A2's walk, run on every parent of the **canonical** path and of the path as written.

**Tests:**

| Case | Expect |
|---|---|
| The whole module, with `TMPDIR` reached through a symlink, on Linux | every test passes. Paste the run |
| A parent link above the knotra folder, to an ordinary folder | the plan succeeds; the removal removes knotra's files there |
| A parent link above the knotra folder, into a folder inside a repository whose `.git` is above the link's target | `Refusal::Project`, naming the knotra folder |
| A link at the knotra folder, `workspaces/`, `history/`, `config.toml` | `Refusal::Link`, as today |

**`link_at_a_parent_above_the_knotra_folder_refuses_naming_the_link` asserts the rule A3
replaces.** Replace it with the second and third rows, and say so in the commit message.

## 4. Gates and evidence

On Rust 1.95, in the worktree, after each commit:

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

- **The dead-code probe** names only stage 1's API, as before. List it.
- **The module's tests with `TMPDIR` through a symlink**, outside `/tmp` and outside the project
  (e.g. under `$XDG_RUNTIME_DIR`). Paste the run, and remove what it made.
- **CI on the branch** (§0), once the last commit is in: macOS, Windows and Linux, each result
  pasted, with the run id, after the run has finished.

## 5. Report

- F2–F9 and A3: each change, its test, and its result.
- The guard's new map, pasted.
- Gates, pasted, with each crate's counts and their sum.
- The symlinked-`TMPDIR` run, and the CI run.
- `git log --oneline origin/main..rfc-072/stage-1`.
- knotra's shared checkout: status, reflog (pasted) and `git worktree list`.

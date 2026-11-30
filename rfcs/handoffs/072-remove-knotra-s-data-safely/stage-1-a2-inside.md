# RFC-072 handoff — Stage 1: A2 inside the knotra folders again

RFC: `rfcs/accepted/072-remove-knotra-s-data-safely.md`, Amendment A2: "checked on every parent
folder up to the root, **and inside the knotra folders**". Read Review 341 §2.

**Start now.** Same branch, `rfc-072/stage-1`, same worktree, with its own `CARGO_TARGET_DIR`.
**One commit** on top. One review request.

**Never use `git stash`, `git reset`, file moves, or a tool that runs `git checkout` itself, in the
shared checkout.**

**This handoff is immutable.**

## 1. The fix

- **Keep `plan`'s walk on each root as it is:** the canonical root and the root as written, each
  up to the filesystem root.
- **Add:** `knotra_vcs::scan::project_kind_at` on `workspaces_dir` and on `history_dir`. These are
  the two folders below a root whose files the removal deletes.
- **Either finding refuses with `Refusal::Project`,** naming the knotra root that holds that
  folder.
- Say in the commit message that A3's commit dropped this check, and that this restores it.

A foreign subfolder needs no check. The removal never enters one and never deletes anything in it
(D3).

## 2. Tests

| Case | Expect |
|---|---|
| `.git` inside `workspaces/` | `Refusal::Project`, naming the config root; every file unchanged |
| `.jj` inside `history/`, with distinct roots | `Refusal::Project`, naming the data root; every file unchanged |
| The same two cases with equal roots | `Refusal::Project`, naming the one root |

## 3. Gates and evidence

As in `stage-1-fixes.md` §4:

- the gates, on every commit, with clippy's `-A dead_code` and the dead-code probe's list;
- the module's tests with `TMPDIR` through a symlink under `$XDG_RUNTIME_DIR`, pasted, and the
  fixture removed;
- **CI on the branch:** `gh workflow run ci.yaml --ref rfc-072/stage-1`. Report the run once it
  has finished, with its id and each job's result.

## 4. Report

- The change and its tests.
- The gates, pasted, with each crate's counts and their sum.
- The symlinked-`TMPDIR` run, and the CI run.
- `git log --oneline origin/main..rfc-072/stage-1`.
- knotra's shared checkout: status, reflog (pasted) and `git worktree list`.

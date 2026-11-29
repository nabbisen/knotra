# RFC-076 handoff — Stage 1: the search, in knotra-vcs

RFC: `rfcs/accepted/076-add-a-folder-of-projects.md` (D2, and D4's comparison). Read it first.

**Start now.** Baseline: `origin/main`. One stage, one review request. No version change, no
release preparation, **no interface and no CHANGELOG entry** (stage 3 writes the entry).

**This handoff is immutable.**

## 1. One test for "is this a project"

- Add one function in `knotra-vcs` that answers whether a folder is a project, and which kind.
  Keep today's rule and order exactly: a `.jj` folder means Jujutsu; otherwise `.git` (a folder
  **or a file**) means Git; otherwise not a project.
- `detect_vcs_kind` (`vcs/adapter.rs:18`) and `VcsAdapter::repo_exists` (`vcs/adapter.rs:676`) both
  call it, so nothing can disagree with the search. Their behaviour does not change: their own
  tests, and the 10 call sites elsewhere, stay as they are.

## 2. The search

A new module, `crates/knotra-vcs/src/scan.rs`, public, since `knotra-app` calls it in stage 2.

**Its shape** (names are yours; the behaviour is fixed):

- **Input:**
  - the chosen folder;
  - the limits (a `Default` holding the RFC's values: depth 5, 100,000 folders, 1,000 projects,
    so tests can pass smaller ones and the app always passes the default);
  - a cancellation flag;
  - a progress callback, given the number of projects found so far.
- **Output:**
  - every project found: its path and its kind, **sorted by path**, so results never depend on
    the order the file system lists entries;
  - every folder that could not be read;
  - why it stopped early, if it did: cancelled, the folder limit, or the project limit.
- **Synchronous and blocking.** Stage 2 runs it off the interface thread. It starts no process
  and writes nothing.

**Its rules (RFC-076 D2):**

- **The chosen folder itself** is examined first. If it is a project, it is the only result.
  (Stage 2 does not call the search then, but the rule keeps "never look inside a project" true
  everywhere.)
- **Inside a project:** never looked into.
- **Depth:** the chosen folder is depth 0. A folder at depth 5 is examined, and nothing below it.
- **Links:** an entry that is a symbolic link, or a Windows junction, is never entered. Decide
  from the entry's own type **without following it**.
- **Hidden folders:** names starting with `.`; and on Windows, folders with the hidden attribute.
  Skipped.
- **Unreadable:** if a folder cannot be listed, record it, and go on.
- **Limits:** count every folder listed. Stop at 100,000 folders, or at 1,000 projects found, and
  say which.
- **Cancellation:** check the flag at least once per folder listed. When it is set, stop, and
  return what was found so far, marked cancelled.

## 3. D4's comparison: "the same folder"

One public function in the same module that decides whether two paths are the same folder:

- **as the file system resolves them** (`std::fs::canonicalize`);
- **as written,** for a path that cannot be resolved (for example, a folder that is gone);
- **on a case-insensitive file system, names differing only in case are the same folder.**
  macOS's and Windows's default file systems are; Linux's usually is not. Make the test run where
  the file system is case-insensitive, and **report what canonicalisation returns there.** If it
  does not settle case on its own, settle it, and say how.

Stage 2 uses it for both the single add and the list.

## 4. Tests

Real folders, built under an **absolute temporary root** (`tempfile`), never inside knotra's
checkout. Before writing, each test asserts its root is absolute and is not inside knotra's
workspace root (two folders above `env!("CARGO_MANIFEST_DIR")`). A fixture script once ran git commands inside
knotra; this guard keeps that from recurring.

| Case | Expect |
|---|---|
| Three projects at depths 1, 2 and 3; one plain folder | the three, sorted, with their kinds |
| A Git project with a nested clone and a submodule (`.git` file) inside it | the outer project only |
| A linked worktree (`.git` file), outside any project | found, as Git |
| A `.jj` project, and one with both `.jj` and `.git` | both found, both Jujutsu |
| The chosen folder is itself a project | exactly that one |
| A project at depth 5, and one at depth 6 | the first only |
| A symbolic link to a project, and a link to its own parent (a loop) | neither followed; the scan ends |
| On Windows CI: a junction to a project | not followed |
| A hidden folder (`.cache`) holding a project | not found |
| On Unix: a folder with no read permission, holding a project | the folder recorded as unreadable; the scan goes on and finds the rest |
| Folder limit and project limit, with small limits | the right reason; results up to the limit |
| Cancellation set from the progress callback after the first project | marked cancelled, with what was found by then |
| Same folder: `a` and `a/./`; a link to `a` and `a`; a folder that is gone, compared as written; case on a case-insensitive file system | equal / equal / as written / equal |
| The two existing detection functions | unchanged behaviour |

**Creating a junction or a link in a test** must add no `#[allow]` (the suppression map stays at
6) and no runtime dependency. Say how you did it.

## 5. Gates, on Rust 1.95

```
cargo +1.95 fmt --all --check
cargo +1.95 clippy --workspace --all-targets -- -D warnings
cargo +1.95 test -p knotra
cargo +1.95 test -p knotra-ui --features test-support
cargo +1.95 test -p knotra-vcs
git diff --check
cargo +1.95 clippy -p knotra --bin knotra -- --force-warn dead_code     # must print no "never used"
cargo +1.95 deny --manifest-path Cargo.toml check advisories
```

## 6. Report

- The public items added to `knotra-vcs`, listed by `cargo public-api -p knotra-vcs -sss diff`
  against `main` (scratch worktree, its own `CARGO_TARGET_DIR`). They need a developer line at
  release; I word it.
- §3's finding on case.
- How the link and the junction are made in tests.
- The tests, and the gates, with each crate's counts and their sum, **pasted**.
- **CI's result once the run has finished, with its run id,** including Windows and macOS.
- knotra's status, reflog (pasted) and `git worktree list`.

# RFC-082 handoff — code, CI and config cite only the repository (D3), and a guard (D5)

**RFC:** `rfcs/accepted/082-knotra-s-record-stands-on-its-own.md`. Read it first.

**Start now.** Baseline: `origin/main` (`9a0359b` or later). This is Order step 3: the dev team's
part. The architect writes the records and cleans `rfcs/` and `ROADMAP.md` in parallel. Neither
part touches the other's files.

## Ground rules

- **Commit messages name "RFC-082" and the stage** (D6), never a private task or review.
- **Checkout:**
  - no `git stash`, `git reset`, `commit --amend`, or file moves in the shared checkout;
  - work in a scratch worktree with its own `CARGO_TARGET_DIR`;
  - bring the work in with `git merge --ff-only` after checking the shared checkout is clean.
- **Local runs** go through the heat guard tool, changed crates only: fmt, then clippy, then tests.
  CI runs the rest.

## Stage 1. Every reference in code, CI and config states its reason or names a public document

**Scope:** every tracked file outside `rfcs/`, `ROADMAP.md`, `CHANGELOG.md` and `docs/`. That is
`crates/`, `.github/`, `.cargo/config.toml`, `about.toml` and `deny.toml`.

**What it covers:** every match of the patterns in RFC-082 D5:
- the private folder's path, and the name of its request folder;
- `Task NNN`, `Tasks NNN`, `task-NNN`;
- `Review NNN`, `Report NNN`.

Today that is about 120 source files, the three workflows and the three config files. Enumerate
them with `git grep`; this list is not the enumeration.

**For each reference:**
- **If the comment's point stands without the reference,** remove the reference. For example,
  a doc comment that opens with a task number and then says "a project's *current* name,
  looked up by id" becomes `/// A project's *current* name, looked up by id`.
- **If the reference carried the reason,** write the reason in words, in one or two plain sentences.
  For example, a review finding's number in brackets beside a rule becomes the reason
  the rule exists.
- **If a public RFC or handoff records it,** name that instead: `RFC-073 D19`,
  `rfcs/handoffs/073-calm-by-default/amendment-a4-…`.
- **Never** invent a reason. If one cannot be told from the code, the commit and the public RFCs,
  list the reference in the report, and I will supply the wording.

**Not in scope:** behaviour, tests' logic, names of items.
- Only comments, doc comments, strings that are messages to developers (assert and panic texts),
  and workflow or config comments change.
- A test's **name** containing a task number is renamed, and the report lists every rename.

**Proof:**
- `git grep -E` for the D5 patterns over the stage's scope prints nothing.
- The diff touches only comments and messages. Show this with a script that compares the files with
  comments and string literals removed, and paste its output.
- The test list is unchanged, apart from listed renames.

## Stage 2. The guard on that scope (D5)

- **`record_reference_guard`,** under `crates/knotra-app/src/tests/`, scans every tracked text file
  in stage 1's scope for the D5 patterns.
- **Text files:** `.rs`, `.toml`, `.yaml`/`.yml`, `.md`, `.sh`, `.xml`, `.desktop`, `.json`.
  Exclude `target/` and the private folder itself.
- **Exempt, each with its reason in the test:**
  - `.gitignore`'s line that ignores the private folder;
  - in `rfcs/README.md`, the lines between `<!-- commit-reference index -->` and
    `<!-- end commit-reference index -->`. That file is outside the scope for now, but write the
    exemption now so stage 3 only widens the scope.
- **The guard's own source builds the patterns from parts**, so it never matches itself; it does
  not exempt its own file by name.
- **The patterns are a constant list**, matched case-insensitively for the words, with three-digit
  numbers.
- **Plant one match of each pattern** in a source file, in a scratch worktree, and show the guard
  failing on each. Paste the first line of each failure.

## Stage 3 (later)

The architect amends this handoff to widen the scope to `rfcs/`, `ROADMAP.md`, `docs/` and the
rest, once Order step 2 has cleaned them.

## Report

One review request for stages 1 and 2, filed and numbered as usual. Include:
- the commits;
- the proofs, pasted;
- the references whose reason you could not tell, if any;
- the test renames;
- each heat-guard summary line;
- CI's run id.

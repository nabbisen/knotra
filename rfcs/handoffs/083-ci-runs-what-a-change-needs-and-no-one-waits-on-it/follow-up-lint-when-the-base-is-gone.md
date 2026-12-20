# RFC-083 handoff — follow-up: Lint's whitespace check when the base commit is gone

**RFC:** RFC-083 (D2's rule "when in doubt, run", applied to Lint's own base). Start now, from
`main` at `bea26b2` or later. Commit messages name "RFC-083 follow-up". RFC-083 D1 applies, and so
do the ground rules of the Amendment A1 handoff.

## What happened

- `main` was force-pushed once, on 2026-12-21, to remove a private file from its history. The
  `changes` job handled it: the diff could not be computed, so every job ran.
- Lint's step "git diff --check (against the base of this push/PR)" did not. It took
  `github.event.before`, a commit no longer in the repository, and stopped with
  `fatal: bad object`. Every other job of that run succeeded.
- The same happens on any push whose previous tip is gone, and on a branch pushed after a rebase.

## The fix

- **In that step, treat a base that is not a commit the same as no base.** Before diffing, check
  `git cat-file -e "$BASE^{commit}"`. If it fails, say so in the log and use the existing fallback
  (`HEAD~1`, then the merge base with `origin/main`, then skip).
- **Change nothing else** in the step or the workflow.

## Proof

- **Run the step's script locally three times,** in a scratch clone, with `BASE` set to:
  - a real commit, which diffs as before;
  - a SHA that does not exist, which says so and uses `HEAD~1`;
  - empty, which uses `HEAD~1` as today.

  Paste the three outputs.
- **The push's own CI run, by its id,** as usual.
- **Commit straight to `main`.** No proof commits on `main`: its history is the public record. A
  proof that needs pushes belongs on a scratch pull request.

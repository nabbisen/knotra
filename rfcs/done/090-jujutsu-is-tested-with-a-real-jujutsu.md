# RFC-090 - Jujutsu is tested with a real Jujutsu

| Field | Value |
|---|---|
| Status | Done (`252e8c3` to `5b9f65a`, `461fa5d` to `1ffce03`, `4ba45c0`, `dfcd5a5`, `f922e0d`); 0.39.0 |
| Decided by | project owner, 2026-12-30 - D1 to D5 accepted as proposed |
| Priority | High - knotra offers Jujutsu, and no test run checks it |
| Effort | Small for CI; what the tests then find is not known yet |
| Target | 0.39.0 |
| Related files | `.github/workflows/ci.yaml`, `crates/knotra-vcs/tests/git_integration.rs` and its Jujutsu tests, `crates/knotra-vcs/src/vcs/jj.rs`, `crates/knotra-app/src/view/overlays/conflict.rs`, `docs/src/guide/resolve_conflicts.md` |
| Related RFCs | RFC-055 (every `jj` command was once written without `jj`), RFC-080 (a command runs where it is pasted), RFC-083 (CI runs what a change needs), RFC-089 D7 (the command with Copy, which waits for this) |

## Summary

The Jujutsu tests skip themselves when `jj` is not installed. It is not installed in CI, so they are
skipped in every run, and the run reports them as passed. This RFC installs one fixed version of `jj` in
the Linux test job, and makes a missing `jj` a failure there.

## Problem

- **P1. Green says nothing about Jujutsu.** CI installs no `jj`. Each test returns early and is counted
  as "ok".
- **P2. A change in `jj` would reach users first.** knotra runs `jj` and reads its output. `jj` is before
  1.0, and its commands and output still change.
- **P3. RFC-089 D7 cannot be finished.** The command that resolves a file must run where it is pasted.
  `jj` reads a file name as an expression, so a name with a space or a parenthesis needs proof.

## Design

### D1. CI has one fixed `jj`

- The Linux test job downloads `jj` 0.48.0 from the project's own GitHub release, and checks it against
  a SHA-256 written in the workflow. This is how CI already gets `mdbook`. A wrong hash fails the job.
- Linux only. The `jj` commands are the same on each system, and quoting for PowerShell has its own
  tests.
- The version changes only by a commit.

### D2. In CI, a missing `jj` fails

- The job sets `KNOTRA_REQUIRE_JJ=1`. With it, a Jujutsu test without `jj` fails instead of skipping.
- On a contributor's computer nothing changes. `jj` stays optional there.

### D3. Each `jj` command that knotra runs or shows has a real test

- **Runs:** reading status, conflicts, history and candidates; changing the work area; creating and
  removing a release point.
- **Shows:** each command it offers for copying, run from another folder.
- Each test has its own `HOME` and `jj` configuration.

### D4. The command that resolves a file (RFC-089 D7)

"Finish with:" is followed by `jj -R <folder> resolve <file>` with Copy, in the form that the tests prove
for an ordinary name, a name with a space, and one with parentheses. If no form works for a name, knotra
shows `jj -R <folder> resolve`, which lets `jj` find the file.

### D5. What the tests find is reported, not hidden

A test that fails with the real `jj` shows a defect users have today. It is reported. A fix that stays
inside an accepted rule goes into this work. Anything else becomes its own RFC. No test is changed to
accept a wrong result.

## Alternatives

- **Install `jj` on the owner's computer.** Rejected: it proves one moment on one computer.
- **Always use the newest `jj`.** Rejected: a release elsewhere could then break knotra's CI, and the
  file would not be checked against a known hash.
- **After 0.39.0.** Possible: nothing here got worse since 0.38. But 0.39.0 would again offer Jujutsu
  without one test run behind it.

## Tests

- A run with the variable and no `jj` fails, and names the reason.
- A wrong hash fails the job.
- The log of the Linux job shows the version of `jj`, and no Jujutsu test skips.

## Out of scope

- The oldest `jj` that knotra supports. It is worth writing down once one version is proven.
- Pushing Jujutsu bookmarks.

## Rollback

The step and the variable can be removed. Nothing a user has changes.

# RFC-083 - CI runs what a change needs, and no one waits on it

| Field | Value |
|---|---|
| Status | Implemented (main: 1f94e7e, bfa179e; Amendment A1 0dbcc8c, 4f131fd, bea26b2; follow-up aa0231f). It moves to `done/` when the index's Done list is rebuilt under RFC-082 |
| Decided by | The project owner, 2026-12-20: "Yes. Accepted." Amendment A1 accepted by the owner, 2026-12-21: "Accepted." |
| Priority | High - every development round has been held up waiting on CI |
| Effort | Small - one workflow reorganised, and a change to how work is filed and reviewed |
| Target | 0.39.0, right after RFC-082's first stage |
| Related files | `.github/workflows/ci.yaml`, `.github/workflows/dependencies.yaml` |
| Related | RFC-082 (its guard reads Markdown, which today never triggers CI) |

## Summary

The project is built for long, steady operation, so CI must cost a development round no more than
it needs:
- each check runs when, and only when, what it checks has changed;
- a run that is no longer needed stops;
- nobody sits waiting for a run to finish. The person who files the work moves on, and the
  reviewer reads the finished run.

## Problem

The owner: "My focus is not on one-off runs. It is designed for long-term and constant operation.
If we continue to do something that takes a long time like this every development cycle or
development round, it will not be productive at all. We should do what we need, when we need it.
The CI design becomes important."

Measured from the last 30 push runs:

- **P1. Running takes minutes; waiting takes hours.**
  - A run takes 4–13 minutes once it starts.
  - Four of the 30 waited in GitHub's queue first: 18 minutes, 27 minutes, and twice about two
    hours (2026-12-19), with no other run of this repository ahead of them. The queue is GitHub's
    and cannot be designed away.
- **P2. The waiting sits inside the development loop.**
  - A developer pushes, then polls until the run concludes, then files the work.
  - On 2026-12-19 that meant about two hours of idle polling for a four-line change. The polling
    also tripped the GitHub API rate limit, which then blocked other work for the same account.
- **P3. Some checks never run when they should.**
  - `ci.yaml` ignores pushes that change only `**.md`, `docs/**` or `rfcs/**`. So the documentation
    build (`mdbook build docs`) runs only when code also changes, and a docs-only push is never
    checked.
  - RFC-082's guard, which reads Markdown, would have the same gap.
- **P4. A run nobody needs still runs.**
  - There is no `concurrency` setting, so a run for a commit already superseded on `main` runs to
    the end, and queues ahead of the newer one.
  - No job has `timeout-minutes`, so a hung step holds its runner for GitHub's six-hour default.

## Design

### D1. Nobody waits on a run

- **The developer:**
  1. runs the local gates (fmt, then clippy and tests of the changed crates);
  2. pushes once per stage, not once per commit;
  3. files the work with the run's id, **without waiting for it to finish**.
- **The reviewer:**
  - reads the finished run when reviewing, with a single query per run (each job's conclusion),
    never by polling;
  - if the run has not finished, reviews the rest and checks again later.
  - Approval still needs every job to succeed, as now.
- **Nobody polls GitHub in a loop.** A wait that must happen is one scheduled check, not a
  loop.

### D2. Each check runs when what it checks changes

| Job | Runs when the push or pull request changes | Checks |
|---|---|---|
| Lint | Rust code, `Cargo.*`, workflows, `deny.toml`, `.cargo/`, `packaging/` | fmt, clippy (`--locked`, `-D warnings`), dead code, the desktop and metainfo validators, `git diff --check` |
| Test (Linux, Windows, macOS) | Rust code, `Cargo.*`, workflows, `.cargo/`, `packaging/` | the three crates' tests |
| MSRV | `Cargo.*`, Rust code, workflows | the build at the declared `rust-version` |
| Docs | `docs/**`, `README.md`, `CHANGELOG.md`, `ROADMAP.md`, `rfcs/**`, workflows | `mdbook build docs`; the tests that read documentation (the guide's UI names, and RFC-082's guard) |

- **Each job decides from the changed paths** inside one workflow, using a small path filter step,
  so `workflow_dispatch` can still run everything on demand. The `paths-ignore` lists go.
- **The full matrix stays the rule for code,** as the owner's rules require. What changes is that
  documentation work no longer triggers it, and code work no longer skips the docs check.

### D3. A run that is no longer needed stops

- `concurrency: { group: ci-${{ github.ref }}, cancel-in-progress: true }`.
  - On `main`, only the newest commit's run continues.
  - That is safe because D1 pushes once per stage: the newest commit carries everything before it.
- Every job gets a `timeout-minutes` at about three times its longest successful run, so a hung
  step fails in minutes, not hours.

### D4. Out of the loop, not out of the record

- Releases still run the full set on the tag, as today (`release.yaml`). The dependency scan keeps
  its own triggers and weekly schedule (`dependencies.yaml`).
- Nothing that is checked today stops being checked when it changes.

## Alternatives considered

- **Run Windows and macOS only before a release.** This would save runner time. But the long
  waits were GitHub's queue for the whole run, Linux included, so it would not have shortened
  them. It would also break the owner's rule that CI is the full matrix. Rejected.
- **Self-hosted runners.** These avoid GitHub's queue, but they would put heavy builds back on a
  shared machine, against the local machine rules. Rejected.
- **Keep polling but more slowly.** The developer would still be idle. D1 removes the wait instead.
  Rejected.

## Tests

- **For each job:**
  - a push changing only a file in its trigger list runs that job and no other;
  - a docs-only push runs Docs alone;
  - a code push runs Lint, Test, MSRV and Docs, if the code push also touches its paths.
- **Each case runs on a scratch branch,** and its run id is reported.
- **Two pushes to the same branch in quick succession:** the first run is cancelled.

## Out of scope

- The release and dependency workflows' own triggers.
- Which runners GitHub provides.

## Amendment A1 (accepted 2026-12-21): a file no row names still runs the checks, and `main` never cancels

Found when reviewing stage 2. The workflow does what D2 and D3 say. The defects are in D2 and D3
themselves.

### Defect 1. D2 lists what runs each check, so a file no row names runs nothing

- **Files in no row** that a check reads:
  - the test fixtures under `crates/knotra-app/tests/fixtures/`, which tests compile in;
  - `about.toml`, which two guards read;
  - `.gitignore`, which RFC-082's guard reads;
  - `clippy.toml`, which configures Lint's clippy.

  A change to any of them runs no job at all.
- **The Docs job runs two tests by name.** The glossary guard also reads `docs/` and is not one of
  them. Every new test that reads documentation would need the workflow edited too.

### Defect 2. With D2, D3's cancelling loses checks on `main`

D3 assumed the newest run checks everything the older one did. With D2, a run checks only what its
own push changed.

- **What goes wrong:**
  1. Push A changes code, and its Test job starts.
  2. Push B, a minute later, changes only `rfcs/`.
  3. B cancels A, and B runs only Docs.
  4. A's code is never tested.
- **Why it will happen:** `main` has two writers, and one of them pushes `rfcs/` often.
- **Pull requests are safe.** A pull request's run compares the whole request against its base, so
  the newer run covers the older.

### The amended decisions

- **D2.**
  - **The documentation paths** are `docs/**`, `rfcs/**` and the `*.md` files at the repository's
    top level.
  - **Docs** runs when a documentation path or a workflow changes.
  - **Lint, Test and MSRV** run when anything else changes. A file nobody listed therefore runs
    the code checks: when in doubt, run.
  - **The Docs job runs `cargo test -p knotra` whole**, not tests by name. Building is most of the
    cost, so a few more tests cost little. A new test that reads documentation is then covered
    without editing the workflow.
- **D3.**
  - **Cancel a superseded run only for a pull request.** That is a concurrency group per pull
    request, with `cancel-in-progress` true.
  - **On `main`, every push's run completes.** That is a concurrency group per commit.
  - `timeout-minutes` is unchanged.

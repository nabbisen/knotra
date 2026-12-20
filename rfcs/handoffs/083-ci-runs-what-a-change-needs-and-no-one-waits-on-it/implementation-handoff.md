# RFC-083 handoff — CI runs what a change needs, and no one waits on it

**RFC:** `rfcs/accepted/083-ci-runs-what-a-change-needs-and-no-one-waits-on-it.md`. Read it first.

Two stages. **Stage 1 starts now** and changes no file. **Stage 2 starts now** (2026-12-20). It waited for
the RFC-082 handoff's stages 1–2 and its Amendment A1, because they also change
`.github/workflows/ci.yaml`. All three are merged. Start from `main` at `f4da5f8` or later.

Commit messages name "RFC-083 stage 2". The checkout and local-run rules of the RFC-082 handoff
apply.

## Stage 1. Nobody waits on a run (D1), from now on, for all work

- **Before a push:** run the local gates for the changed crates (fmt, then clippy, then tests).
- **Push once per stage,** not once per commit.
- **File the work as soon as it is pushed,** with the run's id and URL. Do not wait for the run
  to finish.
- **Never poll GitHub in a loop.** If something must be checked later, check it once.
- **If you learn that a run you filed has failed,** say so in a short follow-up filing with the
  failed job's name. Do not wait to be asked.

The reviewer reads the finished run, each job's conclusion, when reviewing. Approval still needs
every job to succeed.

## Stage 2. The workflow (D2, D3)

### A `changes` job decides, and the other jobs follow it

- **A first job, `changes`** (ubuntu, checkout with enough history), computes the changed paths:
  - **for a push:** `git diff --name-only <before>..<sha>`;
  - **for a pull request:** the diff against the base.
- **Use a shell step, not a third-party action.** The workflows use only GitHub's own actions
  today, and this keeps it so.
- **Its outputs are four flags:** `lint`, `test`, `msrv` and `docs`, each `true` when a changed
  path matches RFC-083 D2's table for that job.
- **It sets every flag to `true` when:**
  - the event is `workflow_dispatch`;
  - `<before>` is all zeros (a new branch);
  - the diff cannot be computed.

  When in doubt, run.
- **The other jobs** get `needs: changes`, plus `if: needs.changes.outputs.<flag> == 'true'`.
- **Remove both `paths-ignore` lists.** Keep `workflow_dispatch`.

### The Docs job

- **Runs on ubuntu.** It installs mdbook exactly as the Lint job does today (pinned version, SHA-256
  checked, cached), then runs `mdbook build docs`. Move those steps out of Lint.
- **Runs the tests that read documentation:** `cargo test -p knotra docs_ui_names` and
  `cargo test -p knotra record_reference_guard`. Use the same cargo cache as the Test job.

### Superseded runs stop, hung jobs fail (D3)

- At the workflow's top: `concurrency: { group: ci-${{ github.ref }}, cancel-in-progress: true }`.
- **Every job gets `timeout-minutes`** at about three times its longest successful run, rounded
  up. Take the times from the last 30 successful runs, and list them in the report.
  - `dependencies.yaml` and `release.yaml` are out of scope (RFC-083 D4).

### Proof, on scratch branches (one push each; delete each branch afterwards)

| Push changes only… | Expected jobs |
|---|---|
| a file under `docs/` | `changes`, Docs |
| a file under `rfcs/` | `changes`, Docs |
| a `.rs` file | `changes`, Lint, Test ×3, MSRV |
| `Cargo.lock` | `changes`, Lint, Test ×3, MSRV |
| `packaging/linux/*.desktop` | `changes`, Lint, Test ×3 |
| two pushes, seconds apart | the first run is cancelled |
| `workflow_dispatch` | every job |

- Report each run's id, with the list of jobs that ran and those skipped.
- Then push the stage to `main` and report that run's id, without waiting for it to finish
  (stage 1).

## Report

One review request for stage 2, filed and numbered as usual.

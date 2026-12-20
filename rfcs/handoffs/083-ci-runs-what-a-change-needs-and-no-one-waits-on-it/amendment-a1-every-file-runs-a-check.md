# RFC-083 handoff — Amendment A1: a file no row names still runs the checks, and `main` never cancels

**RFC:** RFC-083, Amendment A1 (at the end of the RFC). Read it first. It starts once the owner
accepts A1, from the `main` of that day. Commit messages name "RFC-083 A1". RFC-083 D1 applies: file as soon
as it is pushed, with the run ids.

## 1. The `changes` step decides by exclusion

- **One flag for documentation:** any changed path matches `^docs/`, `^rfcs/` or `^[^/]+\.md$`.
- **One flag for everything else:** any changed path that does not match those.
- **Lint, Test and MSRV** run when the second flag or a workflow change is set. **Docs** runs when
  the first flag or a workflow change is set.
- **The "when in doubt, run" cases stay as they are:** `workflow_dispatch`, a new branch, or a diff
  that cannot be computed.
- **Delete the per-kind flags** (`RUST`, `CARGO_FILES`, `PACKAGING`, …). Nothing uses them now.

## 2. The Docs job runs the whole `knotra` test suite

- Replace the two named `cargo test` lines with `cargo test -p knotra`.
- Move `MDBOOK_VERSION` and `MDBOOK_SHA256` from the workflow's `env` into the Docs job's own `env`.
  Only that job uses them now.
- **Docs' `timeout-minutes`:** take its longest real run since stage 2 merged, multiply by three, and
  round up. List the runs you used.

## 3. Cancel only within a pull request

```yaml
concurrency:
  group: ci-${{ github.event_name == 'pull_request' && github.ref || github.sha }}
  cancel-in-progress: ${{ github.event_name == 'pull_request' }}
```

Rewrite the comment above it to say why: a run on `main` checks only what its own push changed, so
it must never be cancelled by a later push.

## 4. One more comment

The workflow's opening comment cites "(N-9 / DEC-007)". Those are identifiers of a document this
repository does not hold (RFC-082 D3). Restate the point in words, and drop the identifiers.

## 5. Proof

Use scratch pull requests, each cut from `main` *after* §1–§4 are merged. Say in the report which
commit each one was cut from.

| Pull request changes only… | Expect |
|---|---|
| a fixture under `crates/knotra-app/tests/fixtures/` | Lint, Test ×3, MSRV; no Docs |
| `clippy.toml` (a comment line) | Lint, Test ×3, MSRV; no Docs |
| `docs/src/reference/glossary.md` (one word) | Docs only, and its log shows the glossary guard ran |
| two pushes to one pull request, seconds apart | the first run is cancelled |

- **A change must keep every check green.** It must not, for example, add a blank line at the end of
  a file; that makes Lint fail for a reason that has nothing to do with the proof.
- **`main` not cancelling cannot be shown on a pull request.** Show the workflow's expression, and
  list the next two runs on `main` that overlapped in time, with both concluded.

## Ground rules this time adds

- **Before pushing a change to any file in RFC-082's guard scope** (`crates/`, `.github/`,
  `.cargo/config.toml`, `about.toml`, `deny.toml`, `.gitignore`), run
  `cargo test -p knotra record_reference_guard` locally. It takes seconds, and it would have kept a
  private citation off `main` in stage 2.
- **Keep a scratch `CARGO_TARGET_DIR` outside the worktree,** so that `git add` can never pick it up.
  Stage files by name, not with `git add -A`.

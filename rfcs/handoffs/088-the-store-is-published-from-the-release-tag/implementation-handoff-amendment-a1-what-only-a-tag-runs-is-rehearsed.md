# Amendment A1 to RFC-088's handoff: what only a tag runs is rehearsed

**Amends:** `implementation-handoff.md`. **Baseline:** `origin/main` at `eb14c4d` or later. **Start now, first.**
`STORE_PUBLISH` stays unset until this is reviewed.

The jobs, the scripts and the environments' rule are right. But the `store` job has never run, and it runs only
**after** the GitHub release is public. Two of its steps are likely to fail there.

## 1. The version

"Read the crate version" reads `Cargo.toml` line by line in bash, on Windows. The checkout there has Windows line
endings. Run on Linux against such a copy, the step reads **an empty version**. Git Bash may behave differently;
nothing has shown it.

- Remove the step. The version is the tag: `notes` has already proved that they are equal.

## 2. The folder for the tool's files

`$(pwd)/store-upload-root` is a Git Bash path (`/d/a/…`), handed as `TMP` to a Windows program. Whether the program
and the script then mean the same folder is not known. If they do not, the script finds no `Upload.zip`.

- Use a Windows path under the runner's temp folder, as omriss does and has measured
  (`${{ runner.temp }}\…`), the same value for the tool and for the script.

## 3. Rehearse it

- What `store` does before and between its secret steps moves into one script: find the one package, make the empty
  folder, hand on the paths. `store` and the manual run both call it.
- On a manual run, in the package job, a **native Windows program** started the same way prints its temp folder and
  opens the package. A Python that is not Git Bash's own will do. Both must be what the script expects.
- Prove once that the rehearsal fails with §2's old path, or say that it does not.

## 4. The rehearsal must not hold a release back

The package job now downloads the Store's tool and runs the script tests on every tag, even for a pre-release or
with the Store switched off. If that download fails, nothing is released, and `STORE_PUBLISH` is no way out.

- These steps run on **manual runs only**.
- `packaging/windows/store-listing.md` says: make one manual run before each tag.

## 5. Two releases at once

The handoff asked that the two Store jobs never run at the same time in two releases. That is missing, and the
report did not say so.

- One `concurrency` group for `store-check` and `store`, never cancelling a running one.
- Correct the comment that leaves this to practice.

## 6. The tests of the workflow

The report says R1's tests check how a pre-release is skipped. They do not. Add, each proved by breaking a copy:

- **the pre-release case:** the package job has no `if` of its own; every step that packs, checks or submits carries
  the skip condition; the check and the submission take the decision from the job before;
- no `always()`, `cancelled()` or `failure()` in `release.yaml`;
- an environment written as a mapping (`environment: { name: … }`) is seen;
- `id-token: write` or `write-all` for the whole workflow, or `write-all` on a job, is seen;
- `- uses:` as the first line of a step is checked for its commit;
- the `concurrency` group of §5.

## 7. The script tests run when a script changes

They take 12 minutes and now run on every code change. RFC-083: CI runs what a change needs.

- They run when `scripts/`, `release.yaml` or `ci.yaml` changes, and on a manual run.

## 8. Small things

- `persist-credentials: false` on the checkouts of `store-check` and `store`.
- `NOTICE` names omriss, whose scripts are in this repository: its two lines, copied from omriss's own `NOTICE`.
- **Say what the lockfile gained.** The YAML parser is for tests only, but it raised `thiserror` from 2.0.18 to 2.0.24
  for the program itself. That is accepted. It belonged in the report.

## 9. Report

A manual run, by job and by the new rehearsal's lines; one push that ran the script tests and one that did not; the
broken copies of §6. For every point of the first handoff that was left out or done otherwise: say it.

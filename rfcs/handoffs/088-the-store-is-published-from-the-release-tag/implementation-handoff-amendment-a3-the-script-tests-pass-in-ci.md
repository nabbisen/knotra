# Amendment A3 to RFC-088's handoff: the script tests pass in CI, and touch nothing outside

**Amends:** `implementation-handoff-amendment-a1-what-only-a-tag-runs-is-rehearsed.md` §3. **Baseline:** `origin/main`.
**Start now,** in the same push as Amendment A2 if that is still open.

## 1. What is wrong

The job "Release scripts (RFC-088)" failed in both runs that had it: 52019361631 and 52021392640. All of it is in
`scripts/test-store-upload-prep.sh`; `store-upload-prep.sh` itself is right.

- **It passes on a developer's machine and fails in CI.** The case "GITHUB_ENV set but not GITHUB_ACTIONS" relies on
  `GITHUB_ACTIONS` being unset. In Actions it is always `true`.
- **It writes into the job's real `GITHUB_ENV`.** The other cases inherit that variable too, so the next step of
  52021392640 had a made-up `MSIX_PATH` and `STORE_UPLOAD_ROOT` in its environment.
- **It leaves two empty folders in the checkout:** `C:\runner-temp\store-upload-root` and, from one mutation,
  `store-upload-root`.

## 2. What to do

- Unset `GITHUB_ACTIONS` and `GITHUB_ENV` once, at the top of the test script. A case that needs them sets them
  itself. Tried on a copy: every case and mutation passes, and nothing is written outside.
- Run every case, the mutations too, from a folder under `$tmp`, so that nothing is made in the checkout.
- Remove the two folders from the shared checkout, after checking that they are empty.
- Look at `test-store-release-notes.sh` and `test-store-check.sh` for the same two faults.

## 3. Check

Run each script test twice, once plainly and once as CI does, with `--mutations`:

```sh
GITHUB_ACTIONS=true GITHUB_ENV=<an empty file> bash scripts/test-store-upload-prep.sh --mutations
```

Each run passes, the file stays empty, and no new file or folder is in the checkout. Empty folders do not show in
`git status`; list them.

## 4. Report

With Amendment A2's report: the finished CI run in which "Release scripts (RFC-088)" passed. That push must also have
the macOS tests finished: on 13d5883 no macOS runner took the job, so A1's code has not passed there.

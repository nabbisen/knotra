# Amendment A2 to RFC-088's handoff: the rehearsal starts the program the same way

**Amends:** `implementation-handoff-amendment-a1-what-only-a-tag-runs-is-rehearsed.md`. **Baseline:** `origin/main` at
`13d5883` or later. **Start now.** `STORE_PUBLISH` stays unset until this is reviewed.

A1's §1, §2, §4 to §8 are done. §3 is not, and §9's manual run was cancelled in the queue.

## 1. The rehearsal

In `store`, **Git Bash** starts the Windows program. Git Bash may rewrite `TMP` and `TEMP` when it does; that is what
is to be shown. The rehearsal is a PowerShell step, so Git Bash is not in it. It also prints the variable, not the
folder the program would use.

- The step runs in `shell: bash`, with `TMP` and `TEMP` set in the step's `env`, exactly as "Publish the package as
  a draft" does.
- From that shell, start a native Windows program that asks Windows for its temp folder and opens the package at
  `$MSIX_PATH`. For example `pwsh` with `[IO.Path]::GetTempPath()`.
- **Compare, do not only print:** the folder is `STORE_UPLOAD_ROOT`, a trailing `\` aside, or the step fails. Then
  the program writes a file there, and Git Bash finds it the way `store-release-notes.sh` looks for `Upload.zip`.

## 2. The old path, once

On a throwaway branch, the same step with `$(pwd)/store-upload-root`: say whether it fails. Either answer is fine.
Delete the branch.

## 3. The manual run

One manual run of the release workflow on `main`, finished. A run that waits in the queue is left there, not
cancelled: file the report when it is done.

## 4. Before a commit

Two of the project's guards were red on `main` after A1, because only one test file had been run. Before every
push: the whole suite of each changed crate.

## 5. Report

The manual run by job, with the rehearsal's lines; §2's answer; one push that ran the script tests, and one code
push that did not.

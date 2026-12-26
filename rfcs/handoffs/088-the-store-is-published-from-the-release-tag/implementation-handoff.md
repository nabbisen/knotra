# RFC-088 handoff: the Store is published from the release tag

**Baseline:** `origin/main` at `7dde8af` or later. **Start now.** It shares no file with RFC-075's or RFC-033's
open handoffs, so it can go beside them.

**Nothing here publishes.** No tag is pushed, `STORE_PUBLISH` stays unset, and no secret's value is read or
printed by anyone.

## 1. Source

omriss, commit `0549785` (Apache-2.0): `install-msstore.sh`, `msstore-cli.pin`, `store-check.sh`,
`store-release-notes.sh`, their tests, and `release.yml`, under
`https://github.com/nabbisen/omriss/blob/0549785/`. Read each in full before using it. Each file taken names its
source and licence in its header. Its comments speak of knotra and RFC-088, not of omriss's own records.

Compute the pinned tool's SHA-256 yourself, and compare it with the pin and with GitHub's own digest.

## 2. The jobs in `release.yaml`

```
notes ─ build ─┬─ msix ─ store-check ─ publish ─┬─ crates
               └────────────────────────────────┴─ store
```

- **`notes`** also refuses a tag whose commit is not on `main`. That needs the history, so check the checkout's
  depth.
- **`store-check`** (environment `microsoft-store`): tag pushes only; needs the package.
  - `STORE_PUBLISH` is not `true`: it passes with a notice.
  - Otherwise: the five values, sign-in, knotra's answer, nothing pending. It checks out the tag, since it runs
    a script.
- **`publish`** needs `store-check`. What it does is unchanged.
- **`store`** (environment `microsoft-store`): needs the package, `store-check` and `publish`, not `crates`.
  Only on a tag push, with `STORE_PUBLISH` = `true`, and never for a pre-release.
- **A pre-release tag** still makes its GitHub release and crates. The package job is skipped today for such a
  tag, and a skipped job skips all that need it. Let the package job run and end early with its notice, or
  another way without `always()`. Test the result.
- **The package now holds the release back** when it fails. That is new, and it is meant (RFC-088 D3). Update the
  comments that say otherwise.
- The two jobs that use the environment do not run at the same time in two releases.
- Every action is pinned to a commit, its version in a comment.

## 3. "What's new"

- Listings whose language starts with `ja` get the Japanese text; every other gets the English one. The texts are
  RFC-088's, exactly.
- The Japanese text is not ASCII. The draft is still written back as pure ASCII JSON, and read back equal.
- Only that field changes. Test that every other field comes back the same.

## 4. The dry run

- A manual run does, on Windows, everything that needs no secret: the tool downloaded, checked and started, and
  the notes script against stand-ins, Windows line endings and the masking included.
- It never names an environment.

## 5. Tests

- The workflow test and the script tests of RFC-088 R1 and R2, each rule proved by breaking a copy.
- They run in CI when `release.yaml` or a script changes. RFC-083's path rules must know those paths: show a run
  that proves it.
- `actionlint` if it needs no new install in CI; otherwise at least a real YAML parser.

## 6. Prove the environments' rule

On a throwaway branch named `0.0.0-env-probe`, a workflow with two jobs, one for each environment, that print one
word and read no secret. **Both must be refused.** A third job with no environment must run, to show that the
workflow itself started.

Then delete the branch, its run and its deployment records. Look at each before deleting it, and touch nothing
else. The environments themselves stay.

## 7. Documents

- `packaging/windows/store-listing.md`: "Before you submit" says what the release does now, what stays by hand,
  and how to submit by hand when `STORE_PUBLISH` is not set.
- The header comment of `release.yaml`.
- No CHANGELOG entry: nothing changes for people who use knotra.

## 8. Stop and report if

- a step needs a secret in a manual run;
- the Store's tool behaves differently from what the scripts expect;
- a pre-release cannot be handled without `always()`.

## 9. Report

The jobs of one manual run by name and result, the tests with their broken copies, the refusal messages of §6 word
for word, what was deleted, and what only a real tag can prove. No log excerpt that shows a value.

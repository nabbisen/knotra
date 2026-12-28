# RFC-088 - the Microsoft Store is published from the release tag

| Field | Value |
|---|---|
| Status | Done (`0439b89`, `67f974f`, `eb14c4d`, `92ba453`, `07fe1ef`, `13d5883`, `bc2b178`); 0.39.0. The Store's own answers are proved by the first release tag |
| Decided by | project owner, 2026-12-26 - "RFC 087 amendment and 088 draft are accepted." |
| Priority | Medium - every release now needs a download and an upload by hand |
| Effort | Medium - two jobs, three scripts, their tests |
| Target | 0.39.0 |
| Related files | `.github/workflows/release.yaml`, `scripts/`, `packaging/windows/store-listing.md` |
| Related RFCs | RFC-061 (the Store package; left this out until a first submission existed), RFC-063 (crates.io from the pipeline), RFC-064 (the manifest's version), RFC-083 (what CI runs) |

## Summary

Pushing a version tag already makes the GitHub release and publishes the crates. It will also send the
package to the Microsoft Store. Before anything is published, one job checks that the Store will accept it.
The owner's one act stays what it is: authorizing the version.

The design follows omriss, which released this way
([its workflow](https://github.com/nabbisen/omriss/blob/0549785/.github/workflows/release.yml)).

## Problem

- **P1. Every release needs handwork.** The owner downloads the package and uploads it in Partner Center.
- **P2. A mistake is found late.** A wrong or expired credential would only show after the rest is public.
- **P3. The release environments accepted any branch.** `crates-io` and `microsoft-store` had no rule. A copy
  of a workflow on any branch of this repository could use them.

## Design

### D1. Only a pushed tag publishes

A manual run stays a dry run, always. No box to tick, and no approval click: the owner authorizes each
version in words before the tag exists.

### D2. The environments accept version tags only

- `crates-io` and `microsoft-store` accept tags of the form `[0-9]*.[0-9]*.[0-9]*`, and nothing else.
  Set on 2026-12-26, with the owner's permission.
- The Store's five values are secrets of `microsoft-store`. They are never repository secrets.
- Before every tag, the release check reads both rules and the secrets' **names**.
- The rule is proved once by a branch that tries and is refused.

### D3. `store-check`, before anything is published

It only reads:
1. the five values are present; a missing one is named;
2. sign-in works;
3. the Store answers for knotra, and **no submission is pending**. Publishing would silently delete a draft
   someone was preparing.

**If it fails, nothing is published anywhere.** This changes RFC-061 D1, where a Store failure never held
the release back. Nothing is out at that point, so stopping costs little, and one version is then the same
everywhere.

**The way out:** the repository variable `STORE_PUBLISH`. Unless it is `true`, the check passes at once
with a notice, and the Store is left out of that release. The package is still built for uploading by hand.

### D4. `store`, after the GitHub release

- It needs the package, the check and the GitHub release. It does not wait for the crates, nor they for it.
- It uploads the package as a draft, sets "What's new" in every listing language, reads the draft back, and
  only then submits it. It changes nothing else in the listing.
- It then reads the Store's own status, with a time limit. An error, or a status it does not know, fails.
- Messages say on which side of the submission a failure is. Before it, run the job again. After it, look in
  Partner Center first: a blind second run could delete a submission in review.

### D5. A pre-release tag

`0.40.0-rc.1` makes a GitHub release as today and never goes to the Store. A skipped job also skips every
job that needs it, so this case has its own test.

### D6. The tool is pinned

- The Store's command-line tool is one fixed version, downloaded over https and compared with a SHA-256 kept
  in the repository. If it differs, nothing is unpacked. It is handed the Store's secret.
- Every action in `release.yaml` is pinned to a commit, with its version in a comment.

### D7. Nothing secret is printed

- Secrets reach commands as environment variables, quoted.
- The upload address the Store returns is itself a credential. It is masked as soon as it is read, and the
  tool's answers are never printed whole.
- On Windows, a line ending can stop the mask from matching. The dry run tests exactly that, on Windows.

### D8. One more check at the start

The tagged commit must be on `main`. The tag already has to match the version.

## Texts (approved with this RFC)

"What's new in this version", written by the release itself:

| Listing | Text |
|---|---|
| English | knotra X.Y.Z. Release notes: https://github.com/nabbisen/knotra/releases/tag/X.Y.Z |
| Japanese | knotra X.Y.Z。リリースノート（英語）: https://github.com/nabbisen/knotra/releases/tag/X.Y.Z |

Nobody writes this per release. The rest of the listing stays as it is in Partner Center.

## Alternatives

- **An approval click in GitHub.** Rejected: the owner has already decided when the tag is made.
- **The Store fails alone, as RFC-061 has it.** Rejected for the check, which runs before anything is out.
  Kept for the submission itself, which cannot undo the release.
- **Microsoft's own action.** Rejected: it downloads the newest tool each time, unchecked.
- **Leave "What's new" alone.** Rejected: a new submission copies the last one, so it would describe an old
  version.

## Requirements

- R1. A test reads the workflow and fails if a publishing job can run by hand, stops needing the check, or
  runs in another order; if the sign-in permission for crates.io appears elsewhere; or if an action is not
  pinned. Each rule is proved by breaking it in a copy.
- R2. The scripts are tested against a stand-in for the tool: each value missing, sign-in refused, wrong
  app, a pending draft, a banner before the answer, Windows line endings, each final status.
- R3. Every manual run rehearses, on Windows, all steps that need no secret, the tool's download included.
- R4. RFC-061's package and RFC-063's publishing of crates work as before.
- R5. `packaging/windows/store-listing.md` says what the release does and what stays by hand.
- R6. Scripts taken from omriss (Apache-2.0) name their source.

What only a real tag can prove is said in the report: the Store's own answers, and "What's new".

## Out of scope

- Price, screenshots, description, age rating: by hand in Partner Center.
- Signing. The Store signs.
- Flathub.

## Owner inputs

After it is built and reviewed: set the repository variable `STORE_PUBLISH` to `true`. The Store must hold one
published submission of knotra, since the tool copies the last one. The README already sends people to the
Store.

Handoff: `rfcs/handoffs/088-the-store-is-published-from-the-release-tag/`.

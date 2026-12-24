# Every Tab stop can be seen

**RFC:** RFC-033, footers and reasons, Amendment A6: *a control is never drawn smaller than its natural
size.* RFC-075: Tab reaches the controls a person can use. **Baseline:** `origin/main` at `1d8a80e` or
later. **Start now.** One commit, then one review request. Commit messages name "RFC-033".

**This handoff is immutable.** A correction comes as an amendment.

## The problem

In snora up to 0.75, a control squeezed to nothing is not drawn, **but Tab still stops on it and Enter
presses it.** A person could confirm something they cannot see. knotra uses 0.72.

knotra's layout guard checks named controls at the smallest window. It does not check every Tab stop, so
a control nobody listed could have this fault unseen.

## 1. The test

For every screen, every window and every phase of it that the existing guards can build:
- at 800 × 600 and 1280 × 720, zoom 100 % and 150 %, English and Japanese;
- walk Tab from the first stop until it comes back, by real key presses;
- at **each** stop, the focused control:
  - is at least as large as its natural size, within the existing guard's tolerance;
  - after any scrolling Tab causes, lies inside the window and inside every scrolling area around it.

Rules:
- The stops come from the walk, never from a list. A control added later is covered by itself.
- The scenes come from the existing guards' builders. No second list of windows.
- A failure names the scene, the size, the language and the control.
- **Prove the test can fail:** squeeze one control to nothing in a scratch copy, and show it reported.

If the whole matrix takes over a minute, split it into tests that run in parallel.

## 2. If it finds something

- **A row or a body that should wrap or scroll:** fix it so, as Amendment A6 says, in the same commit,
  with the test failing before.
- **Anything else,** or a case that only snora can correct: **stop and report.**

## 3. Not in this handoff

The snora upgrade. No release of knotra changes version here.

## 4. Report

The scenes and the number of stops walked; each finding, with a picture before and after; the proof that
the test can fail; how long it takes; the test totals before and after, copied from the output; CI's run
ids, with the jobs that ran.

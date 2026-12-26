# Amendment A1 to "An open list can be used": click after Enter

**Amends:** `an-open-list-can-be-used.md`. **Start now**, beside other work. One live check and one sentence.

## 1. The click after Enter

A click on an item did nothing when the list had been opened with Tab and Enter. The fix is expected to cure that,
and the headless test passes, but it passed before the fix too. So it is not shown.

- On `main`, through the session script: Tab to Theme, Enter, then click "Dark". Ten times. The same for Group.
- Ten of ten: say so. Otherwise stop and report, with what the window received.

## 2. The CHANGELOG

Choosing a Group or a Sort also left the list open, in released versions. Add to the entry already there:

```markdown
Choosing a Group or Sort now closes its list.
```

## 3. Report

The counts, in the next report that is filed. No separate file is needed if every click worked.

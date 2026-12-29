# RFC-060 handoff: the zbus fix is taken

**RFC:** [RFC-060](../../done/060-ci-covers-what-we-ship.md), D1 and D2. **Baseline:** `origin/main` at `7889365` or
later. **Start now, first.** A release tag would fail until this is in.

## 1. What happened

The weekly run of the dependency check failed on 2026-12-28 (run 52319921324), on one advisory:
[RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724.html), `zbus` 5.15.0, rated medium.

On Linux, another program on the same session can send a message that cuts knotra off from the desktop's message bus.
The folder chooser and "Same as system" may then stop working until knotra is started again. No data can be read or
changed.

The fix is out: `zbus` 5.19.1. It fits every version knotra already asks for.

## 2. What to do

- Update `zbus` to 5.19.1 in `Cargo.lock`. Only its own family changes: `zbus`, `zbus_macros`, `zbus_names`,
  `zvariant`, `zvariant_derive`, `zvariant_utils`, and the new `zcheapstr`. No `Cargo.toml` changes.
- `cargo update -p zbus --precise 5.19.1` also moves some `windows-sys`, `hashbrown` and `getrandom` entries to older
  versions. **Leave those out.** A lock file with only the family's entries was tried on a copy: `cargo` accepts it
  with `--locked`, the full `cargo deny check` passes, and knotra builds without a warning on Linux.
- In `deny.toml`, three accepted entries name old versions: `zvariant` and `zvariant_derive` are now 5.15.1,
  `zbus_names` 4.3.5. Correct the versions. The entries stay: the crates are still unmaintained. Add no new one.
- CHANGELOG, under Unreleased:

```markdown
### Security — a stray desktop message can no longer cut knotra off

On Linux, another program could send a message that stopped knotra's folder chooser and "Same as system" until
knotra was started again. This was a fault in a library knotra uses (zbus, RUSTSEC-2026-0724).
```

## 3. Check

- `cargo deny check` with the project's pinned version, and the whole suite of the changed crates.
- Live, through the session script: the folder chooser opens, or its absence is reported as before; and a change of
  the system's look is followed. If the nested session has no such service, say so.

## 4. Report

The list of changed packages; the finished Dependencies and CI runs with the jobs that ran.

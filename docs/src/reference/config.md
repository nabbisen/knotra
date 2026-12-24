# Configuration File

Location: `~/.config/knotra/config.toml`

```toml
locale = "En"                # "En" or "Ja"
theme = "system"              # "system" (the default), "light", "dark", "high_contrast_light", or "high_contrast_dark"
refresh_interval_secs = 60   # 0 = manual only; also 30, 300, 900
max_concurrent_reads = 8
max_log_entries = 200
zoom_percent = 100

# Optional — omit the key to disable
# external_editor = "/usr/bin/nvim"
# external_merge_tool = "/usr/bin/meld"

# Filesystem watch (default: disabled)
fs_watch_enabled = false
fs_debounce_secs = 2
```

Workspace definitions: `~/.config/knotra/workspaces/<uuid>.toml`  
Operation history: `~/.local/share/knotra/history/<timestamp>_<op-id>.json`

A missing config file is not an error: knotra starts with its defaults. A file that
exists but has one or more wrong-typed values uses each value's own default instead —
every other value in the file still loads as written — and a banner at the top of the
dashboard names which ones. Only a file whose syntax cannot be parsed at all leaves
knotra with nothing to read; see the next section for what that means for saving.

## How saving works

knotra rewrites `config.toml` whenever a setting changes — including changing the
dashboard's **Group** or **Sort**, or collapsing a section. There is no Save button;
every change on the Settings page is written as soon as you make it.

Each save is atomic. The new contents go to a temporary file beside the target, are
flushed to disk, and are then renamed into place. A crash, power loss, or full disk
partway through leaves either the old file or the new one intact — never a truncated
one. An existing file's permissions are preserved, so a mode you set deliberately is
not reset by a save.

The same applies to workspace files and operation history.

### When `config.toml` cannot be fully read

If some values in the file could not be used, knotra keeps a byte-for-byte copy of
the file as `config.toml.unreadable` the first time it saves afterward, before writing
anything — so the original line is still there to read even after a Settings change
writes the corrected file over it.

If the file's syntax cannot be parsed at all, knotra does not write it. Settings
changed in the app last only until knotra closes, and the dashboard banner offers two
ways forward: **Read again**, once the file is fixed by hand, or **Use default
settings**, which keeps the broken file as `config.toml.unreadable` and starts saving
knotra's current settings in its place.

An unreadable workspace file is reported the same way, and is never overwritten —
knotra names workspace files by id, not by content.

## Keeping `config.toml` in a dotfiles repository

Symlinking the config file is supported:

```sh
ln -s ~/dotfiles/knotra/config.toml ~/.config/knotra/config.toml
```

knotra writes **through** the link and leaves the link itself in place, so the
repository keeps receiving changes. This works even if the target does not exist
yet — knotra creates it, as long as its directory does. So you can create the link
first and let knotra populate it.

If the link cannot be followed to somewhere writable — its target's directory does
not exist, or it points at another broken link — knotra **refuses to save** rather
than replacing your link with a regular file. The link is left exactly as it was.
Your change still applies for the rest of the session; it is simply not written to
disk. Repair the link, then make the change again to persist it.

When this happens, you see a short "could not save" notice in the status bar; the
full reason — naming the link and the missing directory — is logged at warning
level, which knotra prints by default. It is visible if you started knotra from a
terminal, and lost if you started it from a desktop launcher.

## When the config directory cannot be found

knotra resolves `~/.config` (or the platform equivalent) from your environment. If
that fails, it falls back to the directory knotra was started from and says so in
the status bar. Without that warning the fallback would be silent, and settings
would appear to come and go depending on where you launched knotra from.

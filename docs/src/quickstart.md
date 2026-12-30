# Quick Start

## 1. Build

```sh
cargo build --release -p knotra
```

## 2. Run

```sh
./target/release/knotra
```

## 3. Add repositories

On first run the Dashboard shows an empty state with an **Add project folder** button. Click it and give it a folder's path. If the folder itself is a local Git or jj repository, name it and it's added. Otherwise, knotra looks inside and lists every project it finds there — untick any you don't want, then add the rest at once.

The first screen also lets you choose the theme — it starts at "Same as system", and you can pick another straight away (you can always change it later in Settings).

To add more projects to an existing workspace, open the **Command palette** from the header and choose "Add project folder" there.

## 4. Refresh

Press **Ctrl+R** / **⌘R** or click **Refresh** on the Dashboard to load the current status of all projects.

## 5. Explore

- **Dashboard** — every repository as a row, grouped by how much attention it needs.
- **Get latest safely** — click **Get latest safely** on the Dashboard's toolbar (shown when a
  project has updates available) or in the **Command palette**, with nothing selected, to cover
  every project. Select a few projects first to limit it to those.
- **Change work area** — switch branch or change-set across repositories (`Ctrl+K` or the **Change work area** button).
- **Save release point** — create release tags/bookmarks in every selected project, or none (`Ctrl+T` or the **Save release point** button).
- **History** — browse and copy operation logs, with each one shown in your own time zone.

# Changelog

All five crates share a version. Dates follow publication on crates.io (UTC).

## [1.0.0](https://github.com/AprilNEA/nsh-workspace/releases/tag/v1.0.0) — 2026-12-22

### Added

- Split a dock region horizontally or vertically, resize nested groups and merge them back into tabs. Each group keeps its own selection.
- Maximize a panel without moving it, detach it at its previous floating bounds, or keep a window on top. Floating frames support eight-way resizing, snap previews and tiling.
- Undo and redo layout edits without rolling back session data. Group a drag into one history entry or cancel it. Save named layouts for the same set of live sessions.
- Restrict panel operations, require close confirmation and navigate by recent use or within a tab group. The host resolves focus hints and handles keyboard shortcuts.
- Use the Rust engine from a browser through the [WebAssembly ES module](web) with TypeScript declarations. The [offline desktop](examples/desktop) demonstrates split views, keyboard controls and layout recovery.

### Upgrading from 0.1

- Keep existing `PanelId` values. With `serde` enabled, version 1 snapshots load as one tab group per populated region. New saves use version 2, which 0.1 readers cannot load. Keep a copy of the original snapshot if you need to roll back.
- Register sessions before restoring. `restore_layout` still requires matching IDs. `restore_with` can keep new panels and, in `BestEffort` mode, ignore obsolete IDs. Invalid layouts and prohibited edits are rejected atomically.
- Native `DockArea` edits now support nested splits. Minimized panels stay in the saved tree but not in the native view. If an edit would make their positions ambiguous, use an explicit [layout operation](https://docs.rs/nsh-layout/1.0.0/nsh_layout/struct.Layout.html) instead.

[API reference](https://docs.rs/nsh-workspace/1.0.0/nsh_workspace/) · [Compare v0.1.0 to v1.0.0](https://github.com/AprilNEA/nsh-workspace/compare/v0.1.0...v1.0.0)

## [0.1.0](https://github.com/AprilNEA/nsh-workspace/tree/v0.1.0) — 2026-12-21

Initial release of `nsh-panel`, `nsh-layout`, `nsh-dock`, `nsh-float` and `nsh-workspace`. Panels keep their sessions while moving between docked tabs and floating windows. The portable model supports minimization, activation order and version 1 layout snapshots, with optional Native Shell adapters.

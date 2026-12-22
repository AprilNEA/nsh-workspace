# nsh-layout

A renderer-independent model for placement, nested dock trees, activation order and window presentation. It stores panel IDs and layout metadata, never application state. The 0.1 placement and ordering API remains available.

```rust
use nsh_layout::{Axis, DockSide, Layout, PanelId, Placement, Rect};

let mut layout = Layout::new();
let editor = PanelId::new("editor:42")?;
let logs = PanelId::new("logs")?;
layout.insert(editor.clone(), Placement::Docked(DockSide::Center))?;
layout.insert(logs.clone(), Placement::Docked(DockSide::Center))?;
layout.split(&logs, &editor, Axis::Vertical)?;
// Empty path selects the root split. None means automatic sizing;
// Some(n) means n positive integer logical points, not pixels or weights.
layout.set_split_sizes(DockSide::Center, &[], vec![None, Some(180)])?;
layout.minimize(&logs)?;
assert!(layout.group(&logs).is_some());
layout.restore(&logs)?;
layout.place(&logs, Placement::Floating(Rect::new(24, 48, 600, 400)?))?;
layout.join(&logs, &editor)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Trees and ordering

Each region (`Center`, `Left`, `Right`, `Bottom`) has an optional `DockNode` root. `Tabs` contains a nonempty ordered group. `Split` has at least two children, an axis, and exactly one `Option<u32>` size per child. Sizes are positive logical points or automatic (`None`). Accepted depth is bounded by `MAX_DOCK_DEPTH` (32, counting the root); this limit also permits JSON round trips with serde_json's default recursion limit.

A docked key is always in exactly one tree, including while minimized. Minimize and restore retain the group and tab slot. Removing the last key from a group removes that group and compresses single-child splits. `selected(id)` returns the visible MRU key in the group, or `None` when all its keys are minimized. A region may be closed without minimizing its panels.

Global `iter()` order is the single source of tab ordering: filtering it to a group yields exactly that group's tab list. `move_before` changes this order without changing activation or membership. `join` and `split` require visible source and target keys; the target must be docked, while the source may be floating. Joining appends to the target group. Splitting puts a new leaf after the target's entire tab group. A self-join or self-split is a no-op. Both operations activate the source. Placement into another region uses that region's visible MRU group, or its first group if no docked panel there is visible. Placing a panel into its current region retains its existing group.

`replace_docks` atomically replaces the complete set of docked keys, including minimized ones. It allows moving groups across regions but cannot introduce floating or unknown keys. It rejects duplicate sides or keys, omitted docked keys, empty groups, degenerate splits, invalid sizes and excessive depth. Tree-supplied tab order replaces only the global slots occupied by each group, preserving interleaved keys from other groups and floating panels. Visibility and activation order do not change. Omitted empty regions keep their previous options. `RegionOptions` defaults to size 200, open and collapsible; zero size is rejected. `set_split_sizes` addresses nested splits by child-index path and rejects invalid paths or dimensions atomically.

Window operations can maximize without destroying a dock slot and keep floating windows in a separate always-on-top layer. Explicit placement clears maximization; restoring a minimized panel does not. Actual host or region changes through tree edits apply the same window-state transition as placement.

## Snapshots

Enable `serde` for versioned `Layout` snapshots. Serialization always writes version 2 with `panels`, `activation`, `roots`, `regions` and `windows`. Roots use canonical Center, Left, Right, Bottom order; `regions` is a four-element array in that same order, including options for empty regions. Dock nodes use externally tagged snake-case variants (`tabs` and `split`); axes are `horizontal` or `vertical`.

Version 1 remains readable: its original panel and activation order are preserved, each nonempty region becomes one tab group in panel order, and region/window options use defaults. Saving the result upgrades it to version 2. Version 2 requires every metadata field. Decoding rejects unsupported versions, unknown fields, invalid keys or extents, duplicate panels, activation orders that are not a permutation of visible keys, invalid trees, tree/placement disagreement, inconsistent group/global tab order, and invalid window references. Inconsistent snapshots are rejected, not silently repaired. Input root ordering is normalized without changing tree or tab order.

The host chooses the storage backend. Titles, panel content, sessions and application data are not part of the snapshot.

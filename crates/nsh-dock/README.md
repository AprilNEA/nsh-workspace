# nsh-dock

Dock panels and reorder tabs without changing their IDs. Each region remembers its most recently activated tab, independently of tab order. The default `nsh` feature connects this model to Native Shell's `DockArea`. Disable default features for pure Rust.

```rust
use nsh_dock::{DockSide, Layout, PanelId, Placement, dock, reorder, selected, tabs};

let mut layout = Layout::new();
let files = PanelId::new("files")?;
let search = PanelId::new("search")?;
layout.insert(files.clone(), Placement::Docked(DockSide::Center))?;
layout.insert(search.clone(), Placement::Docked(DockSide::Left))?;
dock(&mut layout, &files, DockSide::Left)?;
reorder(&mut layout, &search, Some(&files))?;
assert_eq!(tabs(&layout, DockSide::Left).next(), Some(&search));
assert_eq!(selected(&layout, DockSide::Left), Some(&files));
# Ok::<(), Box<dyn std::error::Error>>(())
```

`dock` restores and selects a panel. `reorder` moves a visible tab before a peer in the same region; pass `None` to move it to the end of the group. Reordering does not activate the panel.

## Native Shell

Use `dock_area_layout` to project the visible tabs into `DockAreaLayout`. Supply the panel renderer, tab titles and styling on NSH's `DockArea`. The keys are stable application IDs, not titles, indices or NSH container IDs.

Pass proposed changes to `apply_dock_area_layout`. It accepts selections, tab reordering and moves between the center, left, right and bottom regions. An unchanged projection preserves the entire activation order. When several selections change, the adapter applies them in that region order.

Each region supports one tab group. Nested splits, custom sizes or collapse policies, closed regions, invalid selections and changes to the visible key set are rejected atomically. Use the workspace operations to close, float or minimize a panel. If you need arbitrary split trees, keep the NSH layout itself.

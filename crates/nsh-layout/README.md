# nsh-layout

A renderer-independent model for panel placement. Tab order is independent of activation order. A minimized panel retains its position, including the rectangle of a floating window.

```rust
use nsh_layout::{DockSide, Layout, PanelId, Placement, Rect};

let mut layout = Layout::new();
let id = PanelId::new("editor:42")?;
layout.insert(id.clone(), Placement::Docked(DockSide::Center))?;
layout.place(&id, Placement::Floating(Rect::new(24, 48, 600, 400)?))?;
layout.minimize(&id)?;
assert!(layout.active().is_none());
layout.restore(&id)?;
assert_eq!(layout.active(), Some(&id));
# Ok::<(), Box<dyn std::error::Error>>(())
```

Enable `serde` for versioned `Layout` snapshots. Decoding rejects unknown versions, invalid keys and extents, duplicate panels, and any activation order that is not a permutation of the visible keys. The host chooses the storage backend. Content, titles and application data are not part of the snapshot.

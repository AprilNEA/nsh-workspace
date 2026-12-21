# nsh-panel

Keep typed panel sessions alive outside the view tree. Use stable application keys, not translated titles or tab indices. Closing a session returns its value; unmounting a view does not close it.

```rust
use nsh_panel::{PanelId, Panels};

let editor = PanelId::new("editor:42")?;
let mut sessions = Panels::new();
sessions.open(editor.clone(), String::from("draft")).unwrap();
sessions.get_mut(&editor).unwrap().push('!');
assert_eq!(sessions.close(&editor).as_deref(), Some("draft!"));
# Ok::<(), nsh_panel::InvalidPanelId>(())
```

The optional `serde` feature serializes IDs only. The application owns its data and decides what, if anything, should persist across launches.

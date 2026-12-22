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

`PanelPolicy` describes live permissions; `Panels<T>` is only a registry. The integrated workspace checks the policy for each edit. An application using the registry directly must enforce its own rules. Mark a dirty session with `ClosePolicy::Confirm`, ask the user in the host, and check that the session is still current before confirming.

```rust
use nsh_panel::{ClosePolicy, PanelAction, PanelPolicy};
let policy = PanelPolicy::default()
    .deny(PanelAction::Move)
    .with_close(ClosePolicy::Confirm);
assert!(!policy.allows(PanelAction::Move));
assert!(policy.allows(PanelAction::Minimize));
```

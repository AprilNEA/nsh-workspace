# nsh-workspace

Move a live panel between a dock and an in-app floating window. Give each session a stable ID; only closing it releases its content.

```rust
use nsh_workspace::{DockSide, PanelId, Placement, Rect, Workspace};

let notes = PanelId::new("notes")?;
let mut desk = Workspace::new();
desk.open(notes.clone(), String::from("Draft"), Placement::Docked(DockSide::Center)).unwrap();
let bounds = Rect::new(24, 36, 480, 280)?;
desk.float(&notes, bounds)?;
desk.minimize(&notes)?;
assert_eq!(desk.minimized().next(), Some(&notes));
desk.restore(&notes)?;
assert_eq!(desk.windows().next(), Some((&notes, bounds)));
desk.dock(&notes, DockSide::Right)?;
assert_eq!(desk.close(&notes).as_deref(), Some("Draft"));
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Native Shell

The default `nsh` feature provides `dock_area` and `floating_panels`. Place them in the same parent, in that order. Bind the returned dock area to your panel renderer and handle layout changes explicitly. Use a `Signal<Workspace<T>>` with small, long-lived handles for `T`. A panel changing hosts is remounted. Keep draft data, selection and tasks in the session, not inside a disposable view. OS focus, IME composition and native view identity are not transferred automatically.

```rust,no_run
# #[cfg(feature = "nsh")]
# mod example {
use nsh_base::dock::{DockAreaLayout, DockPanel};
use nsh_core::prelude::*;
use nsh_workspace::{Workspace, dock_area, floating_panels};

fn surface(desk: Signal<Workspace<Signal<String>>>) -> impl IntoElement {
    let content = move |key: &str| {
        let draft = desk.with_untracked(|w| *w.sessions().lookup(key).unwrap().1);
        text(move || draft.get())
    };
    let dock = dock_area(desk.read_only())
        .flex_1()
        .render_panel(move |panel: &DockPanel| content(panel.id.as_str()))
        .on_layout_change(move |next: &DockAreaLayout| {
            desk.update(|w| {
                // Reject incompatible changes without replacing the live layout.
                if let Err(error) = w.apply_dock_area_layout(next) {
                    eprintln!("{error}");
                }
            });
        });
    let windows = floating_panels(desk.read_only(), move |key| content(key.as_str()));
    view().flex_1().child(dock).child(windows)
}
# }
```

The portable model represents one tab group per region. For arbitrary splits, retain NSH's native tree separately rather than flattening it into this model. Floating windows stay within one app surface and do not require native window APIs or browser popups.

## Persistence

Enable `serde` to serialize `workspace.layout()` and decode a `Layout`. Register the live sessions, then call `restore_layout`. An incompatible set of IDs rejects the entire change. Choose your own storage and separately decide what application content to retain. Disable default features for a renderer-free dependency tree.

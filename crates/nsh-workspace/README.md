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

The default `nsh` feature binds NSH's own `DockArea`, floating frames and an optional zoom host. Place them in the same positioned parent, in that order. Keep drafts, selections and tasks in the session, not in disposable views. A change of host remounts the view. The logical `focus_target()` hint lets the application restore focus after mounting; OS focus, IME composition and native view identity are not transferred automatically.

```rust,no_run
# #[cfg(feature = "nsh")]
# mod example {
use nsh_base::dock::{DockAreaLayout, DockPanel};
use nsh_core::prelude::*;
use nsh_workspace::{Workspace, dock_area, floating_panels, maximized_panel};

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
    let zoom = maximized_panel(desk.read_only(), move |key| content(key.as_str()));
    view().flex_1().child(dock).child(windows).child(zoom)
}
# }
```

## Editing and recovery

`split` creates a sibling group, `join` moves a panel into another group, and `set_split_sizes` edits a divider. `activate` selects a tab or raises a frame within its paint layer. `maximize` covers the surface without moving the panel; `unmaximize` reveals its original slot. `restore` only reverses minimization. Use `refit` on viewport changes and `detach` to recover remembered floating bounds.

Call `begin_edit` on gesture grant, `commit_edit` on release and `cancel_edit` on cancellation. The default 32-step history is layout-only. Session membership or policy changes invalidate history and any pending batch. Ordinary activation and viewport fitting do not consume steps. Map keyboard commands to `cycle`, `end_cycle` and `cycle_tab`; leave shortcuts to the application to respect text inputs and IME.

Set a `PanelPolicy` to deny actions, pin a tab to its slot (`deny(PanelAction::Move)`) or require close confirmation. A host prompt should use `try_close` and only pass `CloseIntent::Confirmed` for the current session. Neither a native layout callback nor a saved layout can change the rules.

Enable `serde` to serialize only `workspace.layout()`. Version 1 snapshots migrate on read. Register live sessions before calling `restore_layout` (exact keys), or `restore_with` using `RestoreMode::Merge` (keep additions) or `RestoreMode::BestEffort` (also ignore obsolete IDs). The report lists both differences. All modes reject invalid input and unauthorized changes. Named presets use the same checks and share live sessions. Disable default features for a renderer-free dependency tree.

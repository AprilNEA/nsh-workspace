# nsh-float

Position and stack floating panels inside one application surface. These are not operating-system windows. Disable default features to use the geometry and placement API without Native Shell.

```rust
use nsh_float::{Layout, PanelId, Placement, Rect, drag, float, resize, windows};

let mut layout = Layout::new();
let panel = PanelId::new("editor")?;
let start = Rect::new(20, 30, 300, 200)?;
let viewport = Rect::new(0, 0, 800, 600)?;
layout.insert(panel.clone(), Placement::Floating(start))?;
let moved = drag(start, 40, 10, viewport);
float(&mut layout, &panel, moved)?;
let larger = resize(moved, (80, 20), (120, 80), viewport);
float(&mut layout, &panel, larger)?;
assert_eq!(windows(&layout).next_back(), Some((&panel, larger)));
# Ok::<(), Box<dyn std::error::Error>>(())
```

`float` restores and raises a registered panel. `windows` yields only visible floating panels, back to front. Other geometry functions return rectangles without mutating the layout.

- `fit` shrinks and clamps a rectangle to the viewport.
- `drag` moves a rectangle using cumulative displacement from the gesture start.
- `resize` adjusts the right and bottom edges. Available space takes precedence over minimum sizes.

Use the same starting rectangle throughout each gesture, not the last clamped result. Keep all coordinates relative to the same parent.

## Native Shell

The default `nsh` feature adds two unstyled views. Build them inside an NSH owner:

- `floating_frame(bounds)` reactively applies position and size to an absolute view. NSH uses `f32` points, so very large coordinates may lose precision when rendered.
- `floating_drag_handle(bounds, viewport, on_change)` captures the frame at pan activation and reports requested positions. The application can accept a change with `float` or reject it. Cancellation retains the last accepted rectangle.

Put the handle in a title bar, not over the panel's interactive content. The application supplies labels, keyboard alternatives, focus, styling and any resize handles.

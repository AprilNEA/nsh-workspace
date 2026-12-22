# nsh-float

Position, resize, snap and arrange floating panels inside one application surface. These are not operating-system windows. Disable default features to use the geometry and placement API without Native Shell. Geometry uses wide integer arithmetic and keeps dimensions positive and origins representable, even at `i32` / `u32` limits.

```rust
use nsh_float::{Layout, PanelId, Placement, Rect, ResizeEdge, SnapTarget,
    Arrangement, arrange, drag, float, resize, resize_from, snap, windows};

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

let from_left = resize_from(larger, ResizeEdge::West, (-20, 0), (120, 80), viewport);
float(&mut layout, &panel, from_left)?;
if let Some(target) = snap((0, 250), viewport, 12) {
    assert_eq!(target, SnapTarget::Left);
    let preview = target.preview(viewport);
    // The application displays this preview, then decides whether to commit it.
    float(&mut layout, &panel, preview)?;
}
let tiles = arrange(3, Arrangement::Tile, viewport);
assert_eq!(tiles.len(), 3);
# Ok::<(), Box<dyn std::error::Error>>(())
```

`float` restores and raises a registered panel. `windows` yields only visible floating panels, back to front: ordinary panels first, then always-on-top panels, with each layer ordered from oldest to newest activation. Reverse iteration starts at the front. Other geometry functions return rectangles without mutating the layout. Existing `float`, `windows`, `fit`, `drag`, `resize` and NSH frame/drag-handle APIs remain available.

## Geometry

- `fit` shrinks and clamps a rectangle to the viewport.
- `drag` moves using cumulative displacement from the gesture start.
- `resize` adjusts the right and bottom edges, preserving its original behavior.
- `resize_from` supports `North`, `NorthEast`, `East`, `SouthEast`, `South`, `SouthWest`, `West` and `NorthWest`. It fits the start first, fixes opposite edges and ignores unused delta components. `SouthEast` is equivalent to `resize`. North/west calculations also constrain the moving origin to the representable coordinate range.

Minimum dimensions are normalized to at least one unit. Available space takes precedence over requested minimum sizes. Use the same starting rectangle throughout each gesture, not the last clamped result, so returning from a constrained edge does not introduce drift. Keep all coordinates relative to the same parent.

## Snapping and arrangements

`snap(point, viewport, threshold)` detects edges within an inclusive threshold, including points just outside the viewport. Points outside the threshold-expanded viewport never snap. Corner and overlapping-threshold priority is top (`Maximize`), left, right, then bottom. Top/right/bottom edges use the geometric boundaries `x + width` / `y + height`, not the last pixel. Detection and `SnapTarget::preview` do not change window state. Display the preview during a drag and commit it only if the application accepts the completed gesture.

Previews use the left half, right half, bottom half or full viewport. Odd split dimensions give the remainder to the right or bottom. One-unit viewports remain positive. Where a viewport extends beyond representable origins, previews saturate the origin and remain contained rather than promising an exact half boundary.

`arrange(count, mode, viewport)` returns frames in input order; it does not assign panel IDs or change activation:

- `Cascade` uses three-quarter-size frames with 24-unit diagonal offsets, wrapping when no more offsets fit.
- `Tile` uses a near-square grid in row-major order; an incomplete final row leaves unused cells.
- `Columns` divides the width into equal strips.
- `Rows` divides the height into equal strips.

Partition boundaries use integer arithmetic, including odd dimensions. Zero count returns an empty vector. When the viewport has fewer units than cells, or partition origins exceed `i32`, frames overlap to preserve positive dimensions and containment. Callers must bound count to available memory, as with any vector-producing API.

## Native Shell

The default `nsh` feature adds unstyled views. Build them inside an NSH owner:

- `floating_frame(bounds)` reactively applies position and size to an absolute view. NSH uses `f32` points, so very large coordinates may lose precision when rendered.
- `floating_drag_handle(bounds, viewport, on_change)` captures the frame at pan activation and reports requested positions.
- `floating_resize_handle(bounds, edge, minimum, viewport, on_change)` uses the same gesture contract for any resize edge or corner.

Handles use the default native pan activation threshold and cumulative delta from grant, consulting the current viewport on each update. They report changed rectangles only, including a final release update, and clear scratch state before callbacks to permit synchronous re-entry. Non-finite deltas are ignored; finite deltas are rounded and saturated to integer points. The application can synchronously accept a change with `float` or reject it. Cancellation clears the gesture, sends no final change and retains the last rectangle the application accepted; it does not roll back prior accepted updates. A subsequent gesture captures fresh bounds.

Put the drag handle in a title bar, not over interactive content. Place resize handles at edges/corners. The application supplies hit-target sizing, labels, focus, styling, keyboard move/resize alternatives, snap-preview presentation and any commit/rollback policy.

For cancellable previews use `floating_gesture_handle` instead. It emits `FrameGesture::Begin`, changed `Preview` rectangles, then `Commit` or `Cancel`. In a workspace, pair these with `begin_edit`, `float`, `commit_edit` and `cancel_edit`. Ignore the gesture if a different batch is already in progress. Cancel outstanding batches before unmounting the handle.

## Verify

```sh
cargo fmt -p nsh-float -- --check
cargo test -p nsh-float
cargo test -p nsh-float --no-default-features
cargo clippy -p nsh-float --all-targets -- -D warnings
```

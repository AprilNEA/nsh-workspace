#![doc = include_str!("../README.md")]

#[cfg(feature = "nsh")]
mod gesture;
#[cfg(feature = "nsh")]
pub use gesture::{FrameGesture, floating_gesture_handle};

pub use nsh_layout::{Layout, LayoutError, PanelId, Placement, Rect};

/// Places an existing panel in a floating frame, restores it and activates it.
///
/// Returns the layout's error without modifying it when `id` is unknown.
pub fn float(layout: &mut Layout, id: &PanelId, bounds: Rect) -> Result<(), LayoutError> {
    layout.place(id, Placement::Floating(bounds))
}

/// Visible floating panels in back-to-front paint order (last is frontmost).
///
/// Normal panels precede always-on-top panels; each layer is ordered from oldest
/// to newest activation. Docked and minimized panels are excluded.
pub fn windows(layout: &Layout) -> impl DoubleEndedIterator<Item = (&PanelId, Rect)> {
    let layer = move |top| {
        layout
            .visible()
            .filter_map(move |(id, placement)| match placement {
                Placement::Floating(bounds) if layout.is_always_on_top(id) == top => {
                    Some((id, bounds))
                }
                _ => None,
            })
    };
    layer(false).chain(layer(true))
}

/// Shrinks and translates a rectangle until it fits entirely inside `viewport`.
///
/// Dimensions stay positive, including in a one-unit viewport. Calculations use
/// wide integers so extreme coordinates and dimensions cannot overflow. Origins
/// remain representable as `i32`, even when a viewport's far edge exceeds that range.
pub fn fit(bounds: Rect, viewport: Rect) -> Rect {
    let width = bounds.width().min(viewport.width());
    let height = bounds.height().min(viewport.height());
    let x = fit_axis(bounds.x(), width, viewport.x(), viewport.width());
    let y = fit_axis(bounds.y(), height, viewport.y(), viewport.height());
    rectangle(x, y, width, height)
}

/// Moves `start` by the cumulative displacement from the gesture's start.
///
/// Always pass the same starting rectangle throughout a gesture, not the previous
/// result. This avoids drift and lets the frame move away from a clamped edge as
/// soon as the pointer returns. The result is fitted into `viewport`.
pub fn drag(start: Rect, dx: i32, dy: i32, viewport: Rect) -> Rect {
    let width = start.width().min(viewport.width());
    let height = start.height().min(viewport.height());
    rectangle(
        fit_axis_wide(
            i64::from(start.x()) + i64::from(dx),
            width,
            viewport.x(),
            viewport.width(),
        ),
        fit_axis_wide(
            i64::from(start.y()) + i64::from(dy),
            height,
            viewport.y(),
            viewport.height(),
        ),
        width,
        height,
    )
}

/// Resizes the right and bottom edges using cumulative displacement from `start`.
///
/// The fitted starting origin stays fixed. Minimum dimensions are normalized to
/// at least one unit; the available viewport space takes precedence when it is
/// smaller than the requested minimum. Always reuse the same `start` for a gesture.
pub fn resize(start: Rect, delta: (i32, i32), minimum: (u32, u32), viewport: Rect) -> Rect {
    let (dx, dy) = delta;
    let (min_width, min_height) = minimum;
    let anchor = fit(start, viewport);
    let available_width =
        i64::from(viewport.x()) + i64::from(viewport.width()) - i64::from(anchor.x());
    let available_height =
        i64::from(viewport.y()) + i64::from(viewport.height()) - i64::from(anchor.y());
    let width = resize_axis(start.width(), dx, min_width, available_width);
    let height = resize_axis(start.height(), dy, min_height, available_height);
    rectangle(anchor.x(), anchor.y(), width, height)
}

fn resize_axis(size: u32, delta: i32, minimum: u32, available: i64) -> u32 {
    let minimum = i64::from(minimum.max(1)).min(available);
    (i64::from(size) + i64::from(delta)).clamp(minimum, available) as u32
}

fn fit_axis(position: i32, size: u32, origin: i32, extent: u32) -> i32 {
    fit_axis_wide(i64::from(position), size, origin, extent)
}

fn fit_axis_wide(position: i64, size: u32, origin: i32, extent: u32) -> i32 {
    let origin = i64::from(origin);
    let end = origin + i64::from(extent) - i64::from(size);
    coordinate(position.clamp(origin, end))
}

fn coordinate(value: i64) -> i32 {
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

fn rectangle(x: i32, y: i32, width: u32, height: u32) -> Rect {
    // Rect inputs have positive dimensions, and every transformation preserves that.
    Rect::new(x, y, width, height).expect("floating dimensions remain positive")
}

/// The edge or corner moved by a resize gesture.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResizeEdge {
    /// Top edge.
    North,
    /// Top and right edges.
    NorthEast,
    /// Right edge.
    East,
    /// Bottom and right edges.
    SouthEast,
    /// Bottom edge.
    South,
    /// Bottom and left edges.
    SouthWest,
    /// Left edge.
    West,
    /// Top and left edges.
    NorthWest,
}

/// Resizes an edge or corner using cumulative displacement from `start`.
///
/// First fits the starting frame. Opposite edges remain fixed and unused delta
/// components are ignored. Minimum sizes are at least one; available space wins.
/// North/west origins also remain representable as `i32`, even for huge viewports.
/// SouthEast preserves the behavior of [`resize`], including oversized starts.
pub fn resize_from(
    start: Rect,
    edge: ResizeEdge,
    delta: (i32, i32),
    minimum: (u32, u32),
    viewport: Rect,
) -> Rect {
    if edge == ResizeEdge::SouthEast {
        return resize(start, delta, minimum, viewport);
    }
    let anchor = fit(start, viewport);
    let horizontal = match edge {
        ResizeEdge::West | ResizeEdge::NorthWest | ResizeEdge::SouthWest => -1,
        ResizeEdge::East | ResizeEdge::NorthEast => 1,
        _ => 0,
    };
    let vertical = match edge {
        ResizeEdge::North | ResizeEdge::NorthWest | ResizeEdge::NorthEast => -1,
        ResizeEdge::South | ResizeEdge::SouthWest => 1,
        _ => 0,
    };
    let axis = |position: i32,
                size: u32,
                original: u32,
                delta: i32,
                minimum: u32,
                origin: i32,
                extent: u32,
                direction| {
        match direction {
            -1 => {
                let far = i64::from(position) + i64::from(size);
                let lower = i64::from(origin);
                let minimum = i64::from(minimum.max(1)).min(far - lower);
                let upper = (far - minimum).min(i64::from(i32::MAX));
                let next = (i64::from(position) + i64::from(delta)).clamp(lower, upper);
                (coordinate(next), (far - next) as u32)
            }
            1 => (
                position,
                resize_axis(
                    original,
                    delta,
                    minimum,
                    i64::from(origin) + i64::from(extent) - i64::from(position),
                ),
            ),
            _ => (position, size),
        }
    };
    let (x, width) = axis(
        anchor.x(),
        anchor.width(),
        start.width(),
        delta.0,
        minimum.0,
        viewport.x(),
        viewport.width(),
        horizontal,
    );
    let (y, height) = axis(
        anchor.y(),
        anchor.height(),
        start.height(),
        delta.1,
        minimum.1,
        viewport.y(),
        viewport.height(),
        vertical,
    );
    rectangle(x, y, width, height)
}

/// An arrangement of floating frames, independent of panel state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arrangement {
    /// Overlapping three-quarter-size frames, offset by 24 units and wrapped.
    Cascade,
    /// A near-square grid, in row-major order.
    Tile,
    /// Equal-width vertical strips.
    Columns,
    /// Equal-height horizontal strips.
    Rows,
}

/// Returns `count` positive frames fitted into the viewport; zero returns empty.
///
/// Partition boundaries use integer arithmetic. Frames may overlap when there
/// are more cells than viewport units or origins exceed `i32` representation.
/// As with any Vec-producing API, callers must bound count to available memory.
pub fn arrange(count: usize, mode: Arrangement, viewport: Rect) -> Vec<Rect> {
    if count == 0 {
        return Vec::new();
    }
    let (columns, rows) = match mode {
        Arrangement::Columns => (count, 1),
        Arrangement::Rows => (1, count),
        Arrangement::Tile => {
            let mut low = 1;
            let mut high = count;
            while low < high {
                let mid = low + (high - low) / 2;
                if mid >= count.div_ceil(mid) {
                    high = mid;
                } else {
                    low = mid + 1;
                }
            }
            (low, count.div_ceil(low))
        }
        Arrangement::Cascade => (1, 1),
    };
    let partition = |origin: i32, extent: u32, index: usize, parts: usize| {
        let begin = (u128::from(extent) * index as u128 / parts as u128) as u32;
        let end = (u128::from(extent) * (index as u128 + 1) / parts as u128) as u32;
        let size = (end - begin).max(1);
        (
            fit_axis_wide(i64::from(origin) + i64::from(begin), size, origin, extent),
            size,
        )
    };
    (0..count)
        .map(|index| {
            if mode == Arrangement::Cascade {
                let width = ((u64::from(viewport.width()) * 3 / 4) as u32).max(1);
                let height = ((u64::from(viewport.height()) * 3 / 4) as u32).max(1);
                let slots =
                    u64::from(((viewport.width() - width).min(viewport.height() - height)) / 24)
                        + 1;
                let offset = (index as u128 % u128::from(slots)) as i64 * 24;
                return fit(
                    rectangle(
                        coordinate(i64::from(viewport.x()) + offset),
                        coordinate(i64::from(viewport.y()) + offset),
                        width,
                        height,
                    ),
                    viewport,
                );
            }
            let (x, width) = partition(viewport.x(), viewport.width(), index % columns, columns);
            let (y, height) = partition(viewport.y(), viewport.height(), index / columns, rows);
            rectangle(x, y, width, height)
        })
        .collect()
}

/// A viewport-edge snap operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SnapTarget {
    /// Left half of the viewport.
    Left,
    /// Right half of the viewport.
    Right,
    /// Bottom half of the viewport.
    Bottom,
    /// Entire viewport, detected at its top edge.
    Maximize,
}

/// Detects an edge within an inclusive threshold, inside or outside the viewport.
///
/// Points outside the threshold-expanded viewport do not snap. At corners or
/// overlapping thresholds, priority is top (maximize), left, right, then bottom.
pub fn snap(point: (i32, i32), viewport: Rect, threshold: u32) -> Option<SnapTarget> {
    let (x, y) = (i64::from(point.0), i64::from(point.1));
    let (left, top) = (i64::from(viewport.x()), i64::from(viewport.y()));
    let (right, bottom) = (
        left + i64::from(viewport.width()),
        top + i64::from(viewport.height()),
    );
    let threshold = i64::from(threshold);
    if x < left - threshold
        || x > right + threshold
        || y < top - threshold
        || y > bottom + threshold
    {
        return None;
    }
    [
        (top - y, SnapTarget::Maximize),
        (left - x, SnapTarget::Left),
        (right - x, SnapTarget::Right),
        (bottom - y, SnapTarget::Bottom),
    ]
    .into_iter()
    .find_map(|(distance, target)| (distance.abs() <= threshold).then_some(target))
}

impl SnapTarget {
    /// Returns a positive, fitted preview without mutating any panel state.
    ///
    /// Odd split dimensions give the remainder to the right/bottom half. A
    /// one-unit axis uses that unit for both halves. Huge origins saturate to i32.
    pub fn preview(self, viewport: Rect) -> Rect {
        let half_width = (viewport.width() / 2).max(1);
        let half_height = (viewport.height() / 2).max(1);
        let bounds = match self {
            Self::Maximize => viewport,
            Self::Left => rectangle(viewport.x(), viewport.y(), half_width, viewport.height()),
            Self::Right => {
                let offset = viewport.width() / 2;
                rectangle(
                    coordinate(i64::from(viewport.x()) + i64::from(offset)),
                    viewport.y(),
                    viewport.width() - offset,
                    viewport.height(),
                )
            }
            Self::Bottom => {
                let offset = viewport.height() / 2;
                rectangle(
                    viewport.x(),
                    coordinate(i64::from(viewport.y()) + i64::from(offset)),
                    viewport.width(),
                    (viewport.height() - offset).max(half_height),
                )
            }
        };
        fit(bounds, viewport)
    }
}

/// An unstyled, absolutely positioned NSH frame bound to the owner's rectangle.
///
/// Call inside an NSH owner. Signal reads inside `bounds` remain reactive: position
/// and dimensions update together without rebuilding the frame or its children.
/// Coordinates are parent-local NSH points. NSH uses `f32`, so very large integer
/// coordinates lose precision at this renderer boundary. Add content, accessibility
/// and styling through the returned view's normal builder methods.
#[cfg(feature = "nsh")]
pub fn floating_frame(bounds: impl Fn() -> Rect + 'static) -> nsh_core::prelude::View {
    use nsh_core::prelude::{Styled, px, view};

    view().absolute().style_with(move |style| {
        let bounds = bounds();
        style
            .left(px(bounds.x() as f32))
            .top(px(bounds.y() as f32))
            .w(px(bounds.width() as f32))
            .h(px(bounds.height() as f32))
    })
}

/// An unstyled NSH pan handle that reports requested floating rectangles.
///
/// Call inside an NSH owner and supply parent-local rectangles. On native pan
/// activation it captures `bounds` once; moves use `PanGesture`'s cumulative delta
/// from that grant and the current `viewport`. It reports changed rectangles only,
/// including a final release update. Cancellation keeps the last accepted rectangle
/// and clears the gesture. Non-finite deltas are ignored; finite deltas are rounded
/// to integer points and saturated. The owner may synchronously accept or reject
/// each intent in `on_change`; this handle never changes the layout itself.
///
/// The default NSH pan activation threshold applies. Add your own handle content,
/// hit-target size, styling and accessibility, and provide equivalent keyboard move
/// commands in the application. Do not attach this over interactive panel content.
#[cfg(feature = "nsh")]
pub fn floating_drag_handle(
    bounds: impl Fn() -> Rect + 'static,
    viewport: impl Fn() -> Rect + 'static,
    on_change: impl Fn(Rect) + 'static,
) -> nsh_core::prelude::View {
    floating_gesture_handle(
        bounds,
        move |start, delta| drag(start, delta.0, delta.1, viewport()),
        move |event| {
            if let FrameGesture::Preview(next) = event {
                on_change(next);
            }
        },
    )
}

/// An unstyled NSH resize handle for one edge or corner.
///
/// Uses the same activation, cumulative-delta, final-release and cancellation
/// contract as [`floating_drag_handle`]. Cancellation clears scratch state without
/// reporting a new rectangle or rolling back changes the owner already accepted.
/// Supply hit-target sizing, accessible names, focus and keyboard resizing in the
/// application. Keep handles separate from interactive panel content.
#[cfg(feature = "nsh")]
pub fn floating_resize_handle(
    bounds: impl Fn() -> Rect + 'static,
    edge: ResizeEdge,
    minimum: (u32, u32),
    viewport: impl Fn() -> Rect + 'static,
    on_change: impl Fn(Rect) + 'static,
) -> nsh_core::prelude::View {
    floating_gesture_handle(
        bounds,
        move |start, delta| resize_from(start, edge, delta, minimum, viewport()),
        move |event| {
            if let FrameGesture::Preview(next) = event {
                on_change(next);
            }
        },
    )
}

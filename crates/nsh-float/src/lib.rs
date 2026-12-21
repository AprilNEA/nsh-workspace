#![doc = include_str!("../README.md")]

pub use nsh_layout::{Layout, LayoutError, PanelId, Placement, Rect};

/// Places an existing panel in a floating frame, restores it and activates it.
///
/// Returns the layout's error without modifying it when `id` is unknown.
pub fn float(layout: &mut Layout, id: &PanelId, bounds: Rect) -> Result<(), LayoutError> {
    layout.place(id, Placement::Floating(bounds))
}

/// Visible floating panels in back-to-front paint order (last is frontmost).
///
/// Docked and minimized panels are excluded. Reverse iteration starts at the front.
pub fn windows(layout: &Layout) -> impl DoubleEndedIterator<Item = (&PanelId, Rect)> {
    layout
        .visible()
        .filter_map(|(id, placement)| match placement {
            Placement::Floating(bounds) => Some((id, bounds)),
            Placement::Docked(_) => None,
        })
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
    let x = coordinate(i64::from(start.x()) + i64::from(dx));
    let y = coordinate(i64::from(start.y()) + i64::from(dy));
    fit(rectangle(x, y, start.width(), start.height()), viewport)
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
    let origin = i64::from(origin);
    let end = origin + i64::from(extent) - i64::from(size);
    coordinate(i64::from(position).clamp(origin, end))
}

fn coordinate(value: i64) -> i32 {
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

fn rectangle(x: i32, y: i32, width: u32, height: u32) -> Rect {
    // Rect inputs have positive dimensions, and every transformation preserves that.
    Rect::new(x, y, width, height).expect("floating dimensions remain positive")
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
    use nsh_core::prelude::{
        Interactive, PanActivation, ResponderEvent, TouchClaim, stored, untracked, view,
    };
    use std::rc::Rc;

    let gesture = stored(None::<(Rect, Rect)>);
    let update = Rc::new(move |event: &ResponderEvent, release: bool| {
        let current = if release {
            gesture.replace(None)
        } else {
            gesture.with(|current| *current)
        };
        let Some((start, last)) = current else { return };
        let delta = event.gesture.delta;
        if !delta.x.0.is_finite() || !delta.y.0.is_finite() {
            return;
        }
        let next = drag(
            start,
            delta.x.0.round() as i32,
            delta.y.0.round() as i32,
            untracked(&viewport),
        );
        if !release {
            gesture.replace(Some((start, next)));
        }
        // Clear/update scratch state before calling the owner, allowing re-entry.
        if next != last {
            on_change(next);
        }
    });
    let released = Rc::clone(&update);
    view()
        .claim_touches(TouchClaim::on_pan(PanActivation::default()))
        .on_responder_grant(move |_: &ResponderEvent| {
            let start = untracked(&bounds);
            gesture.replace(Some((start, start)));
        })
        .on_responder_move(move |event: &ResponderEvent| update(event, false))
        .on_responder_release(move |event: &ResponderEvent| released(event, true))
        .on_responder_terminate(move |_: &ResponderEvent| {
            gesture.replace(None);
        })
}

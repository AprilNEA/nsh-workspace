//! Explicit gesture boundaries for controlled frame previews and rollback.
use crate::Rect;
use nsh_core::prelude::{
    Interactive, PanActivation, ResponderEvent, TouchClaim, View, stored, untracked, view,
};
use std::rc::Rc;

/// Synchronous events for one native frame gesture.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrameGesture {
    /// Capture an undo checkpoint at the starting bounds.
    Begin(Rect),
    /// Apply a changed candidate, including the final release position.
    Preview(Rect),
    /// Commit the batch as a single edit.
    Commit,
    /// Restore the checkpoint instead of committing previews.
    Cancel,
}

/// A native pan handle with explicit start, preview, commit and cancel events.
///
/// `transform` receives the fixed grant rectangle and cumulative delta; use
/// [`crate::drag`] or [`crate::resize_from`] with the current viewport. Only
/// finite coordinates produce previews. Pair `Begin` with the workspace's
/// `begin_edit`; if it returns false, ignore this entire gesture. The owner
/// applies preview bounds and commits or cancels only the batch it started.
/// An unmounted handle may never receive a terminal event: cancel outstanding
/// batches before replacing the host.
pub fn floating_gesture_handle(
    bounds: impl Fn() -> Rect + 'static,
    transform: impl Fn(Rect, (i32, i32)) -> Rect + 'static,
    on_event: impl Fn(FrameGesture) + 'static,
) -> View {
    let gesture = stored(None::<(Rect, Rect)>);
    let notify = Rc::new(on_event);
    let preview = Rc::clone(&notify);
    let update = Rc::new(move |event: &ResponderEvent, release: bool| {
        let current = if release {
            gesture.replace(None)
        } else {
            gesture.with(|current| *current)
        };
        let Some((start, last)) = current else { return };
        let delta = event.gesture.delta;
        if delta.x.0.is_finite() && delta.y.0.is_finite() {
            let next = untracked(|| {
                transform(start, (delta.x.0.round() as i32, delta.y.0.round() as i32))
            });
            if !release {
                gesture.replace(Some((start, next)));
            }
            if next != last {
                preview(FrameGesture::Preview(next));
            }
        }
        if release {
            preview(FrameGesture::Commit);
        }
    });
    let released = Rc::clone(&update);
    let grant = Rc::clone(&notify);
    view()
        .claim_touches(TouchClaim::on_pan(PanActivation::default()))
        .on_responder_grant(move |_: &ResponderEvent| {
            let start = untracked(&bounds);
            gesture.replace(Some((start, start)));
            grant(FrameGesture::Begin(start));
        })
        .on_responder_move(move |event: &ResponderEvent| update(event, false))
        .on_responder_release(move |event: &ResponderEvent| released(event, true))
        .on_responder_terminate(move |_: &ResponderEvent| {
            if gesture.replace(None).is_some() {
                notify(FrameGesture::Cancel);
            }
        })
}

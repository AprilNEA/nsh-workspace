//! Real NSH responder lifecycle tests, without OS windows.
#![cfg(all(feature = "nsh", not(target_arch = "wasm32")))]
use nsh_core::prelude::*;
use nsh_core::{EventKind, EventPayload, ROOT_ID, TouchEvent, TouchPhase, TouchPoint};
use nsh_engine::{EngineConfig, Root};
use nsh_float::{Rect, ResizeEdge, floating_drag_handle, floating_frame, floating_resize_handle};
use nsh_testing::Headless;

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).unwrap()
}
#[component]
fn Fixture() -> impl IntoElement {
    let bounds = signal(rect(40, 50, 100, 80));
    let count = signal(0_u32);
    let original = stored(None::<Rect>);
    let viewport = || rect(0, 0, 300, 250);
    let changed = move |next| {
        bounds.set(next);
        count.update(|count| *count += 1);
    };
    view()
        .flex_1()
        .child(floating_frame(move || bounds.get()).test_id("frame"))
        .child(
            floating_drag_handle(move || bounds.get(), viewport, changed)
                .test_id("drag")
                .w_10()
                .h_10(),
        )
        .child(
            floating_resize_handle(
                move || bounds.get(),
                ResizeEdge::NorthWest,
                (20, 30),
                viewport,
                changed,
            )
            .test_id("resize")
            .w_10()
            .h_10(),
        )
        .child(
            nsh_float::floating_gesture_handle(
                move || bounds.get(),
                move |start, (x, y)| nsh_float::drag(start, x, y, viewport()),
                move |event| match event {
                    nsh_float::FrameGesture::Begin(start) => {
                        original.replace(Some(start));
                    }
                    nsh_float::FrameGesture::Preview(rect) => changed(rect),
                    nsh_float::FrameGesture::Cancel => bounds.set(original.replace(None).unwrap()),
                    nsh_float::FrameGesture::Commit => {
                        original.replace(None).unwrap();
                    }
                },
            )
            .test_id("controlled")
            .w_10()
            .h_10(),
        )
        .child(text(move || {
            let bounds = bounds.get();
            format!(
                "Bounds {} {} {} {} Changes {}",
                bounds.x(),
                bounds.y(),
                bounds.width(),
                bounds.height(),
                count.get()
            )
        }))
}
fn start() -> Headless {
    Headless::start(EngineConfig::new(Root::of::<Fixture>())).unwrap()
}
fn touch(
    app: &Headless,
    target: u32,
    phase: TouchPhase,
    x: f32,
    y: f32,
    time: f64,
    activated: bool,
) {
    app.engine().control().dispatch_event(
        ROOT_ID,
        EventKind::Touch,
        EventPayload::Touch(Box::new(TouchEvent {
            phase,
            timestamp: time,
            modifiers: Default::default(),
            activated: activated.then_some(target),
            points: vec![TouchPoint {
                id: 1,
                target,
                path: if phase == TouchPhase::Start {
                    vec![target]
                } else {
                    Vec::new()
                },
                page: nsh_core::geometry::point(px(x), px(y)),
                location: nsh_core::geometry::point(px(x), px(y)),
                changed: true,
                pointer_type: nsh_core::PointerType::Touch,
                pressure: 0.5,
                tilt_x: 0.0,
                tilt_y: 0.0,
                coalesced: Vec::new(),
                eraser: false,
                barrel: false,
            }],
        })),
    );
}
fn grant(app: &Headless, target: u32, time: f64) {
    touch(app, target, TouchPhase::Start, 0.0, 0.0, time, false);
    // Native pan activation grants the responder. Cumulative deltas begin here.
    touch(app, target, TouchPhase::Move, 10.0, 10.0, time + 16.0, true);
}

#[test]
fn native_drag_updates_the_rendered_frame() -> Result<(), String> {
    let mut app = start();
    app.wait_for("Bounds 40 50 100 80 Changes 0")?;
    let before = app.screen().layout("id:frame")?.unwrap().bounds;
    app.drag(
        "id:drag",
        nsh_core::geometry::point(px(60.0), px(60.0)),
        Default::default(),
    )?;
    let after = app.screen().layout("id:frame")?.unwrap().bounds;
    assert!(after.origin.x > before.origin.x && after.origin.y > before.origin.y);
    assert_eq!(after.size, before.size);
    Ok(())
}

#[test]
fn resize_uses_grant_delta_cancels_and_restarts_with_fresh_bounds() -> Result<(), String> {
    let mut app = start();
    app.wait_for("id:resize")?;
    let target = app.screen().id("id:resize")?;
    grant(&app, target, 0.0);
    touch(&app, target, TouchPhase::Move, 20.0, 30.0, 32.0, false);
    app.wait_for("Bounds 50 70 90 60 Changes 1")?;
    touch(&app, target, TouchPhase::Move, 20.0, 30.0, 48.0, false);
    touch(&app, target, TouchPhase::Cancel, 250.0, 250.0, 64.0, false);
    app.wait_for("Bounds 50 70 90 60 Changes 1")?;
    // Cancellation retains the accepted frame; a new gesture captures that frame.
    grant(&app, target, 80.0);
    touch(&app, target, TouchPhase::Move, 15.0, 15.0, 112.0, false);
    app.wait_for("Bounds 55 75 85 55 Changes 2")?;
    touch(&app, target, TouchPhase::End, 15.0, 15.0, 128.0, false);
    app.wait_for("Bounds 55 75 85 55 Changes 2")?;
    Ok(())
}

#[test]
fn drag_cancellation_does_not_commit_the_cancel_position() -> Result<(), String> {
    let mut app = start();
    app.wait_for("id:drag")?;
    let target = app.screen().id("id:drag")?;
    grant(&app, target, 0.0);
    touch(&app, target, TouchPhase::Move, 30.0, 40.0, 32.0, false);
    app.wait_for("Bounds 60 80 100 80 Changes 1")?;
    touch(&app, target, TouchPhase::Cancel, 200.0, 200.0, 48.0, false);
    app.wait_for("Bounds 60 80 100 80 Changes 1")?;
    grant(&app, target, 64.0);
    touch(&app, target, TouchPhase::Move, 15.0, 15.0, 96.0, false);
    app.wait_for("Bounds 65 85 100 80 Changes 2")?;
    touch(&app, target, TouchPhase::End, 15.0, 15.0, 112.0, false);
    app.wait_for("Bounds 65 85 100 80 Changes 2")?;
    Ok(())
}

#[test]
fn non_finite_move_is_ignored_and_cancellation_allows_recovery() -> Result<(), String> {
    let mut app = start();
    app.wait_for("id:resize")?;
    let target = app.screen().id("id:resize")?;
    grant(&app, target, 0.0);
    touch(
        &app,
        target,
        TouchPhase::Move,
        f32::NAN,
        f32::INFINITY,
        32.0,
        false,
    );
    touch(&app, target, TouchPhase::Cancel, 10.0, 10.0, 48.0, false);
    grant(&app, target, 64.0);
    touch(&app, target, TouchPhase::Move, 15.0, 15.0, 96.0, false);
    app.wait_for("Bounds 45 55 95 75 Changes 1")?;
    touch(&app, target, TouchPhase::End, 15.0, 15.0, 112.0, false);
    Ok(())
}

#[test]
fn controlled_pan_can_rollback_or_commit_the_entire_gesture() -> Result<(), String> {
    let mut app = start();
    app.wait_for("id:controlled")?;
    let target = app.screen().id("id:controlled")?;
    grant(&app, target, 0.0);
    touch(&app, target, TouchPhase::Move, 30.0, 40.0, 32.0, false);
    app.wait_for("Bounds 60 80 100 80 Changes 1")?;
    touch(&app, target, TouchPhase::Cancel, 80.0, 60.0, 48.0, false);
    app.wait_for("Bounds 40 50 100 80 Changes 1")?;
    grant(&app, target, 64.0);
    touch(&app, target, TouchPhase::Move, 30.0, 40.0, 96.0, false);
    touch(&app, target, TouchPhase::End, 30.0, 40.0, 112.0, false);
    app.wait_for("Bounds 60 80 100 80 Changes 2")?;
    Ok(())
}

//! Public floating behavior and geometry regression tests.

use nsh_float::{drag, fit, float, resize, windows};
use nsh_layout::{DockSide, Layout, PanelId, PanelState, Placement, Rect};

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).unwrap()
}

fn id(name: &str) -> PanelId {
    PanelId::new(name).unwrap()
}

fn assert_inside(bounds: Rect, viewport: Rect) {
    assert!(bounds.width() > 0 && bounds.height() > 0);
    assert!(bounds.x() >= viewport.x() && bounds.y() >= viewport.y());
    assert!(
        i64::from(bounds.x()) + i64::from(bounds.width())
            <= i64::from(viewport.x()) + i64::from(viewport.width())
    );
    assert!(
        i64::from(bounds.y()) + i64::from(bounds.height())
            <= i64::from(viewport.y()) + i64::from(viewport.height())
    );
}

#[test]
fn floating_restores_and_activates_an_existing_panel() {
    let mut layout = Layout::new();
    let panel = id("editor");
    layout
        .insert(panel.clone(), Placement::Docked(DockSide::Left))
        .unwrap();
    layout.minimize(&panel).unwrap();
    let bounds = rect(10, 20, 300, 200);
    float(&mut layout, &panel, bounds).unwrap();
    assert_eq!(
        layout.state(&panel),
        Some(PanelState::Visible(Placement::Floating(bounds)))
    );
    assert_eq!(layout.active(), Some(&panel));
}

#[test]
fn unknown_panel_does_not_change_layout() {
    let mut layout = Layout::new();
    layout
        .insert(id("known"), Placement::Floating(rect(0, 0, 10, 10)))
        .unwrap();
    let before = layout.clone();
    assert!(float(&mut layout, &id("missing"), rect(0, 0, 1, 1)).is_err());
    assert_eq!(layout, before);
}

#[test]
fn windows_follow_activation_order_and_skip_other_states() {
    let mut layout = Layout::new();
    let a = id("a");
    let b = id("b");
    let hidden = id("hidden");
    for panel in [&a, &b, &hidden] {
        layout
            .insert(panel.clone(), Placement::Floating(rect(0, 0, 10, 10)))
            .unwrap();
    }
    layout
        .insert(id("dock"), Placement::Docked(DockSide::Center))
        .unwrap();
    layout.minimize(&hidden).unwrap();
    layout.activate(&a).unwrap();
    assert_eq!(
        windows(&layout).map(|(id, _)| id).collect::<Vec<_>>(),
        vec![&b, &a]
    );
    assert_eq!(
        windows(&layout).rev().map(|(id, _)| id).collect::<Vec<_>>(),
        vec![&a, &b]
    );
}

#[test]
fn empty_layout_has_no_windows() {
    assert_eq!(windows(&Layout::new()).count(), 0);
}

#[test]
fn fit_preserves_in_bounds_and_clamps_both_edges() {
    let viewport = rect(-100, 20, 300, 200);
    let bounds = rect(-50, 30, 100, 50);
    assert_eq!(fit(bounds, viewport), bounds);
    assert_eq!(
        fit(rect(-200, -200, 100, 50), viewport),
        rect(-100, 20, 100, 50)
    );
    assert_eq!(
        fit(rect(500, 500, 100, 50), viewport),
        rect(100, 170, 100, 50)
    );
}

#[test]
fn fit_shrinks_into_a_one_unit_viewport() {
    let viewport = rect(i32::MAX, i32::MIN, 1, 1);
    assert_eq!(
        fit(rect(i32::MIN, i32::MAX, u32::MAX, u32::MAX), viewport),
        viewport
    );
}

#[test]
fn drag_is_relative_to_start_and_returns_from_clamping_without_drift() {
    let start = rect(20, 30, 40, 50);
    let viewport = rect(0, 0, 200, 200);
    assert_eq!(drag(start, 10, -10, viewport), rect(30, 20, 40, 50));
    assert_eq!(drag(start, 500, 500, viewport), rect(160, 150, 40, 50));
    assert_eq!(drag(start, 0, 0, viewport), start);
    assert_eq!(drag(start, 10, -10, viewport), rect(30, 20, 40, 50));
}

#[test]
fn resize_uses_start_minimums_and_fixed_origin() {
    let start = rect(20, 30, 100, 80);
    let viewport = rect(0, 0, 200, 150);
    assert_eq!(
        resize(start, (10, 20), (40, 30), viewport),
        rect(20, 30, 110, 100)
    );
    assert_eq!(
        resize(start, (-500, -500), (40, 30), viewport),
        rect(20, 30, 40, 30)
    );
    assert_eq!(
        resize(start, (500, 500), (40, 30), viewport),
        rect(20, 30, 180, 120)
    );
    assert_eq!(resize(start, (0, 0), (40, 30), viewport), start);
}

#[test]
fn viewport_overrides_minimum_and_zero_minimum_stays_positive() {
    let viewport = rect(0, 0, 2, 3);
    let start = rect(0, 0, 1, 1);
    assert_eq!(resize(start, (0, 0), (100, 100), viewport), viewport);
    assert_eq!(resize(start, (i32::MIN, i32::MIN), (0, 0), viewport), start);
}

#[test]
fn extreme_geometry_always_fits_and_fitting_is_idempotent() {
    let coordinates = [i32::MIN, -1, 0, 1, i32::MAX];
    let dimensions = [1, 2, i32::MAX as u32, u32::MAX];
    for x in coordinates {
        for y in coordinates {
            for width in dimensions {
                for height in dimensions {
                    let bounds = rect(x, y, width, height);
                    for viewport in [
                        rect(i32::MIN, i32::MIN, u32::MAX, u32::MAX),
                        rect(i32::MAX, i32::MAX, u32::MAX, u32::MAX),
                        rect(-10, -20, 1, 2),
                    ] {
                        let fitted = fit(bounds, viewport);
                        assert_inside(fitted, viewport);
                        assert_eq!(fit(fitted, viewport), fitted);
                        for delta in [i32::MIN, 0, i32::MAX] {
                            assert_inside(drag(bounds, delta, delta, viewport), viewport);
                            assert_inside(
                                resize(bounds, (delta, delta), (u32::MAX, 0), viewport),
                                viewport,
                            );
                        }
                    }
                }
            }
        }
    }
}

#[cfg(feature = "nsh")]
#[test]
fn frame_returns_a_composable_view() {
    fn compose() -> nsh_core::prelude::View {
        use nsh_core::prelude::{ParentElement, Styled, view};
        nsh_float::floating_frame(|| rect(0, 0, 10, 10))
            .child(
                nsh_float::floating_drag_handle(
                    || rect(0, 0, 10, 10),
                    || rect(0, 0, 100, 100),
                    |_| {},
                )
                .child(view()),
            )
            .flex_col()
    }
    // Construction requires a live NSH owner; this checks the adapter's public type.
    let _: fn() -> nsh_core::prelude::View = compose;
}

#[cfg(feature = "nsh")]
#[test]
fn drag_handle_returns_a_composable_view() {
    fn compose() -> nsh_core::prelude::View {
        use nsh_core::prelude::{ParentElement, view};
        nsh_float::floating_drag_handle(|| rect(0, 0, 10, 10), || rect(0, 0, 100, 100), |_| {})
            .child(view())
    }
    let _: fn() -> nsh_core::prelude::View = compose;
}

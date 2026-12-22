//! Geometry and layer regression tests for the extended floating API.
use nsh_float::{
    Arrangement, Layout, PanelId, Placement, Rect, ResizeEdge, SnapTarget, arrange, drag, fit,
    resize, resize_from, snap, windows,
};

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).unwrap()
}
fn inside(bounds: Rect, viewport: Rect) {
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
    assert_eq!(fit(bounds, viewport), bounds);
}
const EDGES: [ResizeEdge; 8] = [
    ResizeEdge::North,
    ResizeEdge::NorthEast,
    ResizeEdge::East,
    ResizeEdge::SouthEast,
    ResizeEdge::South,
    ResizeEdge::SouthWest,
    ResizeEdge::West,
    ResizeEdge::NorthWest,
];

#[test]
fn eight_edges_keep_the_opposite_edge_and_ignore_unused_delta() {
    let start = rect(40, 50, 100, 80);
    let viewport = rect(0, 0, 300, 250);
    let expected = [
        rect(40, 70, 100, 60),
        rect(40, 70, 110, 60),
        rect(40, 50, 110, 80),
        rect(40, 50, 110, 100),
        rect(40, 50, 100, 100),
        rect(50, 50, 90, 100),
        rect(50, 50, 90, 80),
        rect(50, 70, 90, 60),
    ];
    for (edge, expected) in EDGES.into_iter().zip(expected) {
        assert_eq!(
            resize_from(start, edge, (10, 20), (20, 30), viewport),
            expected
        );
        assert_eq!(resize_from(start, edge, (0, 0), (20, 30), viewport), start);
    }
}

#[test]
fn north_west_clamp_to_minimum_and_return_without_drift() {
    let start = rect(40, 50, 100, 80);
    let viewport = rect(0, 0, 300, 250);
    assert_eq!(
        resize_from(
            start,
            ResizeEdge::NorthWest,
            (i32::MAX, i32::MAX),
            (20, 30),
            viewport
        ),
        rect(120, 100, 20, 30)
    );
    assert_eq!(
        resize_from(
            start,
            ResizeEdge::NorthWest,
            (i32::MIN, i32::MIN),
            (20, 30),
            viewport
        ),
        rect(0, 0, 140, 130)
    );
    assert_eq!(
        resize_from(start, ResizeEdge::NorthWest, (0, 0), (20, 30), viewport),
        start
    );
    assert_eq!(
        resize_from(start, ResizeEdge::NorthWest, (10, 20), (20, 30), viewport),
        rect(50, 70, 90, 60)
    );
}

#[test]
fn all_edges_survive_extreme_geometry_and_minimums() {
    for viewport in [
        rect(i32::MIN, i32::MIN, u32::MAX, u32::MAX),
        rect(i32::MAX, i32::MAX, u32::MAX, u32::MAX),
        rect(-10, -20, 1, 2),
    ] {
        for start in [
            rect(i32::MIN, i32::MAX, u32::MAX, 1),
            rect(i32::MAX, i32::MIN, 1, u32::MAX),
            rect(-3, -4, 3, 4),
        ] {
            for edge in EDGES {
                for delta in [(i32::MIN, i32::MAX), (i32::MAX, i32::MIN), (0, 0)] {
                    for minimum in [(0, 0), (u32::MAX, u32::MAX), (1, 2)] {
                        inside(resize_from(start, edge, delta, minimum, viewport), viewport);
                    }
                    assert_eq!(
                        resize_from(start, ResizeEdge::SouthEast, delta, (10, 20), viewport),
                        resize(start, delta, (10, 20), viewport)
                    );
                }
            }
        }
    }
}

#[test]
fn drag_clamps_wide_sum_before_saturating_coordinates() {
    let viewport = rect(i32::MIN, 0, u32::MAX, 10);
    let start = rect(i32::MAX, 0, 1, 1);
    assert_eq!(drag(start, i32::MIN, 0, viewport), rect(-1, 0, 1, 1));
    inside(drag(start, i32::MAX, i32::MAX, viewport), viewport);
}

#[test]
fn arrangements_partition_odd_dimensions_and_handle_empty() {
    let viewport = rect(-10, 20, 101, 81);
    assert_eq!(
        arrange(2, Arrangement::Columns, viewport),
        vec![rect(-10, 20, 50, 81), rect(40, 20, 51, 81)]
    );
    assert_eq!(
        arrange(2, Arrangement::Rows, viewport),
        vec![rect(-10, 20, 101, 40), rect(-10, 60, 101, 41)]
    );
    assert_eq!(
        arrange(4, Arrangement::Tile, viewport),
        vec![
            rect(-10, 20, 50, 40),
            rect(40, 20, 51, 40),
            rect(-10, 60, 50, 41),
            rect(40, 60, 51, 41)
        ]
    );
    for mode in [
        Arrangement::Cascade,
        Arrangement::Tile,
        Arrangement::Columns,
        Arrangement::Rows,
    ] {
        assert!(arrange(0, mode, viewport).is_empty());
        for viewport in [
            viewport,
            rect(i32::MAX, i32::MIN, u32::MAX, u32::MAX),
            rect(0, 0, 1, 1),
        ] {
            for count in [1, 2, 3, 17, 100] {
                let frames = arrange(count, mode, viewport);
                assert_eq!(frames.len(), count);
                for frame in frames {
                    inside(frame, viewport);
                }
            }
        }
    }
}

#[test]
fn cascade_offsets_wrap_and_are_deterministic() {
    let viewport = rect(0, 0, 400, 400);
    let frames = arrange(7, Arrangement::Cascade, viewport);
    assert_eq!(frames[0], rect(0, 0, 300, 300));
    assert_eq!(frames[1], rect(24, 24, 300, 300));
    assert_eq!(frames[5], frames[0]);
    assert_eq!(frames, arrange(7, Arrangement::Cascade, viewport));
}

#[test]
fn snap_thresholds_are_inclusive_and_corners_have_defined_priority() {
    let viewport = rect(-10, 20, 100, 80);
    assert_eq!(snap((-10, 50), viewport, 0), Some(SnapTarget::Left));
    assert_eq!(snap((90, 50), viewport, 0), Some(SnapTarget::Right));
    assert_eq!(snap((40, 100), viewport, 0), Some(SnapTarget::Bottom));
    assert_eq!(snap((40, 20), viewport, 0), Some(SnapTarget::Maximize));
    assert_eq!(snap((-15, 50), viewport, 5), Some(SnapTarget::Left));
    assert_eq!(snap((-16, 50), viewport, 5), None);
    assert_eq!(snap((40, 50), viewport, 5), None);
    assert_eq!(snap((-10, 20), viewport, 0), Some(SnapTarget::Maximize));
    assert_eq!(snap((-10, 100), viewport, 0), Some(SnapTarget::Left));
    assert_eq!(snap((-10, -100), viewport, 5), None);
    assert_eq!(
        snap(
            (i32::MIN, i32::MAX),
            rect(i32::MAX, i32::MIN, u32::MAX, u32::MAX),
            0
        ),
        None
    );
    assert_eq!(
        snap(
            (i32::MIN, i32::MAX),
            rect(i32::MAX, i32::MIN, u32::MAX, u32::MAX),
            u32::MAX
        ),
        Some(SnapTarget::Maximize)
    );
}

#[test]
fn snap_previews_cover_odd_halves_and_extreme_viewports() {
    let viewport = rect(-10, 20, 101, 81);
    assert_eq!(SnapTarget::Left.preview(viewport), rect(-10, 20, 50, 81));
    assert_eq!(SnapTarget::Right.preview(viewport), rect(40, 20, 51, 81));
    assert_eq!(SnapTarget::Bottom.preview(viewport), rect(-10, 60, 101, 41));
    assert_eq!(SnapTarget::Maximize.preview(viewport), viewport);
    for viewport in [
        viewport,
        rect(i32::MAX, i32::MIN, u32::MAX, u32::MAX),
        rect(0, 0, 1, 1),
    ] {
        for target in [
            SnapTarget::Left,
            SnapTarget::Right,
            SnapTarget::Bottom,
            SnapTarget::Maximize,
        ] {
            inside(target.preview(viewport), viewport);
        }
    }
}

#[test]
fn windows_partition_layers_stably_in_both_directions() {
    let mut layout = Layout::new();
    let keys: Vec<_> = ["normal-old", "top-old", "normal-new", "top-new"]
        .into_iter()
        .map(|name| PanelId::new(name).unwrap())
        .collect();
    for key in &keys {
        layout
            .insert(key.clone(), Placement::Floating(rect(0, 0, 10, 10)))
            .unwrap();
    }
    layout.set_always_on_top(&keys[1], true).unwrap();
    layout.set_always_on_top(&keys[3], true).unwrap();
    layout.activate(&keys[0]).unwrap();
    let expected = vec![&keys[2], &keys[0], &keys[1], &keys[3]];
    assert_eq!(
        windows(&layout).map(|(key, _)| key).collect::<Vec<_>>(),
        expected
    );
    assert_eq!(
        windows(&layout)
            .rev()
            .map(|(key, _)| key)
            .collect::<Vec<_>>(),
        expected.into_iter().rev().collect::<Vec<_>>()
    );
}

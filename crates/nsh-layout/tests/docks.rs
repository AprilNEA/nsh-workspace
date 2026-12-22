//! Tree edits preserve placement, tab order, activation and atomicity.
use nsh_layout::{
    Axis, DockNode, DockSide, Layout, LayoutError, MAX_DOCK_DEPTH, PanelId, PanelState, Placement,
    Rect, RegionOptions,
};

fn id(name: &str) -> PanelId {
    PanelId::new(name).unwrap()
}
fn tabs(names: &[&str]) -> DockNode {
    DockNode::Tabs(names.iter().map(|name| id(name)).collect())
}
fn layout() -> Layout {
    let mut layout = Layout::new();
    for name in ["a", "b", "c", "d"] {
        layout
            .insert(id(name), Placement::Docked(DockSide::Center))
            .unwrap();
    }
    layout
}
fn split(children: Vec<DockNode>) -> DockNode {
    DockNode::Split {
        axis: Axis::Horizontal,
        sizes: vec![None; children.len()],
        children,
    }
}

#[test]
fn split_join_and_minimize_keep_groups_and_compress_empty_nodes() {
    let mut layout = layout();
    layout.split(&id("b"), &id("a"), Axis::Horizontal).unwrap();
    layout.split(&id("c"), &id("b"), Axis::Vertical).unwrap();
    assert_eq!(
        layout.root(DockSide::Center),
        Some(&DockNode::Split {
            axis: Axis::Horizontal,
            children: vec![
                tabs(&["a", "d"]),
                DockNode::Split {
                    axis: Axis::Vertical,
                    children: vec![tabs(&["b"]), tabs(&["c"])],
                    sizes: vec![None, None]
                }
            ],
            sizes: vec![None, None],
        })
    );
    layout.minimize(&id("b")).unwrap();
    assert_eq!(layout.group(&id("b")), Some([id("b")].as_slice()));
    assert_eq!(layout.selected(&id("b")), None);
    let root = layout.root(DockSide::Center).cloned();
    layout.restore(&id("b")).unwrap();
    assert_eq!(layout.root(DockSide::Center), root.as_ref());
    assert_eq!(layout.selected(&id("b")), Some(&id("b")));
    layout.join(&id("c"), &id("a")).unwrap();
    assert_eq!(
        layout.group(&id("a")),
        Some([id("a"), id("d"), id("c")].as_slice())
    );
    layout.remove(&id("b"));
    assert_eq!(layout.root(DockSide::Center), Some(&tabs(&["a", "d", "c"])));
}

#[test]
fn normal_placement_uses_visible_mru_group_and_preserves_existing_group() {
    let mut layout = layout();
    layout.split(&id("b"), &id("a"), Axis::Horizontal).unwrap();
    layout.activate(&id("a")).unwrap();
    layout
        .insert(id("e"), Placement::Docked(DockSide::Center))
        .unwrap();
    assert_eq!(
        layout.group(&id("e")),
        Some([id("a"), id("c"), id("d"), id("e")].as_slice())
    );
    layout.activate(&id("b")).unwrap();
    layout
        .place(&id("a"), Placement::Docked(DockSide::Center))
        .unwrap();
    assert!(layout.group(&id("a")).unwrap().contains(&id("e")));
    layout.minimize(&id("a")).unwrap();
    assert_eq!(layout.selected(&id("a")), Some(&id("e")));
    layout
        .place(
            &id("e"),
            Placement::Floating(Rect::new(0, 0, 100, 100).unwrap()),
        )
        .unwrap();
    layout.join(&id("e"), &id("b")).unwrap();
    assert_eq!(layout.group(&id("e")), Some([id("b"), id("e")].as_slice()));
    layout.move_before(&id("e"), Some(&id("b"))).unwrap();
    assert_eq!(layout.group(&id("b")), Some([id("e"), id("b")].as_slice()));
}

#[test]
fn replacing_roots_moves_regions_and_only_reorders_group_slots() {
    let mut layout = layout();
    layout
        .insert(
            id("float"),
            Placement::Floating(Rect::new(0, 0, 100, 100).unwrap()),
        )
        .unwrap();
    layout.move_before(&id("float"), Some(&id("b"))).unwrap();
    layout.minimize(&id("a")).unwrap();
    let activation: Vec<_> = layout.visible().map(|(id, _)| id.clone()).collect();
    layout
        .replace_docks(vec![(
            DockSide::Left,
            split(vec![tabs(&["d", "a"]), tabs(&["c", "b"])]),
            RegionOptions {
                size: 350,
                open: false,
                collapsible: false,
            },
        )])
        .unwrap();
    let order: Vec<_> = layout.iter().map(|(id, _)| id.to_string()).collect();
    assert_eq!(order, ["d", "float", "c", "b", "a"]);
    assert_eq!(
        layout
            .visible()
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>(),
        activation
    );
    assert_eq!(
        layout.state(&id("a")),
        Some(PanelState::Minimized(Placement::Docked(DockSide::Left)))
    );
    assert!(layout.root(DockSide::Center).is_none());
    assert_eq!(layout.region(DockSide::Left).size, 350);
    layout
        .set_split_sizes(DockSide::Left, &[], vec![Some(80), None])
        .unwrap();
    assert!(
        matches!(layout.root(DockSide::Left), Some(DockNode::Split { sizes, .. }) if sizes == &[Some(80), None])
    );
    let before = layout.clone();
    assert!(
        layout
            .set_split_sizes(DockSide::Left, &[], vec![Some(0), None])
            .is_err()
    );
    assert!(
        layout
            .set_split_sizes(DockSide::Left, &[0], vec![None])
            .is_err()
    );
    assert_eq!(layout, before);
}

#[test]
fn invalid_structural_edits_are_atomic() {
    let mut layout = layout();
    let before = layout.clone();
    for node in [
        tabs(&[]),
        tabs(&["a", "a", "b", "c", "d"]),
        tabs(&["a", "b", "c"]),
        tabs(&["a", "b", "c", "d", "unknown"]),
        DockNode::Split {
            axis: Axis::Vertical,
            children: vec![tabs(&["a", "b", "c", "d"])],
            sizes: vec![None],
        },
        DockNode::Split {
            axis: Axis::Vertical,
            children: vec![tabs(&["a", "b"]), tabs(&["c", "d"])],
            sizes: vec![None],
        },
        DockNode::Split {
            axis: Axis::Vertical,
            children: vec![tabs(&["a", "b"]), tabs(&["c", "d"])],
            sizes: vec![None, Some(0)],
        },
    ] {
        assert!(
            layout
                .replace_docks(vec![(DockSide::Center, node, RegionOptions::default())])
                .is_err()
        );
        assert_eq!(layout, before);
    }
    assert!(
        layout
            .replace_docks(vec![
                (DockSide::Left, tabs(&["a", "b"]), RegionOptions::default()),
                (DockSide::Left, tabs(&["c", "d"]), RegionOptions::default())
            ])
            .is_err()
    );
    assert!(
        layout
            .set_region(
                DockSide::Left,
                RegionOptions {
                    size: 0,
                    ..RegionOptions::default()
                }
            )
            .is_err()
    );
    layout.minimize(&id("b")).unwrap();
    let hidden = layout.clone();
    assert_eq!(
        layout.split(&id("b"), &id("a"), Axis::Horizontal),
        Err(LayoutError::Minimized(id("b")))
    );
    assert_eq!(
        layout.join(&id("a"), &id("b")),
        Err(LayoutError::Minimized(id("b")))
    );
    assert_eq!(layout, hidden);
    layout
        .place(
            &id("c"),
            Placement::Floating(Rect::new(0, 0, 20, 20).unwrap()),
        )
        .unwrap();
    let floating = layout.clone();
    assert_eq!(
        layout.join(&id("a"), &id("c")),
        Err(LayoutError::NotDocked(id("c")))
    );
    assert_eq!(layout, floating);
}

#[test]
fn deep_trees_are_rejected_without_changes() {
    let mut layout = Layout::new();
    layout
        .insert(id("root"), Placement::Docked(DockSide::Center))
        .unwrap();
    let mut node = tabs(&["root"]);
    for n in 0..MAX_DOCK_DEPTH {
        let key = format!("leaf-{n}");
        layout
            .insert(id(&key), Placement::Docked(DockSide::Center))
            .unwrap();
        node = split(vec![node, tabs(&[&key])]);
    }
    let before = layout.clone();
    assert!(
        layout
            .replace_docks(vec![(DockSide::Center, node, RegionOptions::default())])
            .is_err()
    );
    assert_eq!(layout, before);
}

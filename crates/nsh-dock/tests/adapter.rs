//! Native Shell 0.10.1 visible-tree interoperability contracts.
#![cfg(feature = "nsh")]

use nsh_base::dock::{DockAreaLayout, DockNode, DockPlacement, DockRegion};
use nsh_core::geometry::{Axis, px};
use nsh_dock::{
    DockAreaChangeError, apply_dock_area_layout, dock_area_layout, selected_in_group, tabs,
};
use nsh_layout::{
    Axis as PortableAxis, DockNode as PortableNode, DockSide, Layout, PanelId, Placement, Rect,
    RegionOptions,
};

fn id(key: &str) -> PanelId {
    PanelId::new(key).unwrap()
}
fn add(layout: &mut Layout, key: &str, side: DockSide) -> PanelId {
    let panel = id(key);
    layout
        .insert(panel.clone(), Placement::Docked(side))
        .unwrap();
    panel
}
fn node(keys: &[&str], active_index: usize) -> DockNode {
    DockNode::Tabs {
        id: None,
        panels: keys
            .iter()
            .map(|key| nsh_base::dock::PanelId::from((*key).to_owned()))
            .collect(),
        active_index,
    }
}
fn split(axis: Axis, children: Vec<DockNode>) -> DockNode {
    let sizes = vec![None; children.len()];
    DockNode::Split {
        id: None,
        axis,
        children,
        sizes,
    }
}
fn projected_keys(node: &DockNode) -> Vec<&str> {
    match node {
        DockNode::Tabs { panels, .. } => panels.iter().map(|id| id.as_str()).collect(),
        DockNode::Split { children, .. } => children.iter().flat_map(projected_keys).collect(),
    }
}

#[test]
fn empty_projection_is_a_valid_empty_upstream_center() {
    let mut layout = Layout::new();
    let area = dock_area_layout(&layout);
    assert!(matches!(&area.center, DockNode::Split { children, .. } if children.is_empty()));
    assert!(area.left.is_none() && area.right.is_none() && area.bottom.is_none());
    let (tree, edges) = area.to_trees();
    assert!(edges.is_empty());
    assert!(matches!(tree.to_node(), DockNode::Split { children, .. } if children.is_empty()));
    apply_dock_area_layout(&mut layout, &area).unwrap();
    assert_eq!(layout, Layout::new());
}

#[test]
fn keys_selection_and_hidden_members_survive_native_normalization() {
    let mut layout = Layout::new();
    let a = add(&mut layout, "编辑器/session", DockSide::Center);
    add(&mut layout, "second", DockSide::Center);
    add(&mut layout, "files", DockSide::Left);
    add(&mut layout, "outline", DockSide::Right);
    add(&mut layout, "terminal", DockSide::Bottom);
    let hidden = add(&mut layout, "hidden", DockSide::Left);
    layout.minimize(&hidden).unwrap();
    layout
        .insert(
            id("floating"),
            Placement::Floating(Rect::new(0, 0, 300, 200).unwrap()),
        )
        .unwrap();
    layout.activate(&a).unwrap();
    let before = layout.clone();
    let area = dock_area_layout(&layout).normalized();
    assert_eq!(
        projected_keys(&area.left.as_ref().unwrap().layout),
        ["files"]
    );
    apply_dock_area_layout(&mut layout, &area).unwrap();
    assert_eq!(layout, before);
}

#[test]
fn reorder_preserves_interleaving_hidden_states_and_selection() {
    let mut layout = Layout::new();
    let a = add(&mut layout, "a", DockSide::Center);
    add(&mut layout, "left", DockSide::Left);
    let b = add(&mut layout, "b", DockSide::Center);
    let hidden = add(&mut layout, "hidden", DockSide::Center);
    layout.minimize(&hidden).unwrap();
    layout.activate(&a).unwrap();
    let hidden_state = layout.state(&hidden);
    let mut area = dock_area_layout(&layout);
    area.center = node(&["b", "a"], 1);
    apply_dock_area_layout(&mut layout, &area).unwrap();
    assert_eq!(
        tabs(&layout, DockSide::Center).collect::<Vec<_>>(),
        [&b, &a]
    );
    assert_eq!(
        layout.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(),
        ["b", "left", "a", "hidden"]
    );
    assert_eq!(layout.state(&hidden), hidden_state);
    assert_eq!(selected_in_group(&layout, &a), Some(&a));
}

#[test]
fn nested_splits_sizes_cross_region_and_options_round_trip() {
    let mut layout = Layout::new();
    let a = add(&mut layout, "a", DockSide::Center);
    let b = add(&mut layout, "b", DockSide::Center);
    add(&mut layout, "c", DockSide::Center);
    let hidden = add(&mut layout, "hidden", DockSide::Right);
    layout.minimize(&hidden).unwrap();
    let hidden_state = layout.state(&hidden);
    let floating = id("float");
    layout
        .insert(
            floating.clone(),
            Placement::Floating(Rect::new(-10, 20, 300, 400).unwrap()),
        )
        .unwrap();
    let floating_state = layout.state(&floating);
    let mut nested = split(Axis::Vertical, vec![node(&["b"], 0), node(&["c"], 0)]);
    if let DockNode::Split { sizes, .. } = &mut nested {
        *sizes = vec![Some(px(150.5)), None];
    }
    let mut region = DockRegion::new(nested);
    region.size = Some(px(321.5));
    region.open = Some(false);
    region.collapsible = Some(false);
    let area = DockAreaLayout::new(split(Axis::Horizontal, vec![node(&["a"], 0)]))
        .with_dock(DockPlacement::Left, region);
    apply_dock_area_layout(&mut layout, &area).unwrap();
    assert_eq!(layout.state(&hidden), hidden_state);
    assert_eq!(layout.state(&floating), floating_state);
    assert_eq!(
        layout.region(DockSide::Left),
        RegionOptions {
            size: 322,
            open: false,
            collapsible: false
        }
    );
    assert!(
        matches!(layout.root(DockSide::Left), Some(PortableNode::Split { axis: PortableAxis::Vertical, sizes, .. }) if sizes == &[Some(151), None])
    );
    assert_eq!(selected_in_group(&layout, &a), Some(&a));
    assert_eq!(selected_in_group(&layout, &b), Some(&b));
    let before = layout.clone();
    apply_dock_area_layout(&mut layout, &dock_area_layout(&before).normalized()).unwrap();
    assert_eq!(layout, before);
}

#[test]
fn hidden_only_nested_group_is_never_projected_dropped_or_restored() {
    let mut layout = Layout::new();
    let a = add(&mut layout, "a", DockSide::Center);
    let b = add(&mut layout, "b", DockSide::Center);
    let hidden = add(&mut layout, "hidden", DockSide::Center);
    layout.split(&hidden, &a, PortableAxis::Vertical).unwrap();
    layout.minimize(&hidden).unwrap();
    layout
        .set_split_sizes(DockSide::Center, &[], vec![Some(300), Some(180)])
        .unwrap();
    let before = layout.clone();
    let mut area = dock_area_layout(&layout).normalized();
    assert_eq!(projected_keys(&area.center), ["a", "b"]);
    apply_dock_area_layout(&mut layout, &area).unwrap();
    assert_eq!(layout, before);
    // A native selection changes only MRU, not the hidden branch or its slots.
    fn choose_first(node: &mut DockNode) {
        match node {
            DockNode::Tabs { active_index, .. } => *active_index = 0,
            DockNode::Split { children, .. } => {
                for node in children {
                    choose_first(node);
                }
            }
        }
    }
    choose_first(&mut area.center);
    apply_dock_area_layout(&mut layout, &area).unwrap();
    assert_eq!(layout.root(DockSide::Center), before.root(DockSide::Center));
    assert_eq!(selected_in_group(&layout, &b), Some(&a));
    assert_eq!(layout.state(&hidden), before.state(&hidden));
    let before = layout.clone();
    area.center = node(&["a", "b", "hidden"], 0);
    assert!(matches!(
        apply_dock_area_layout(&mut layout, &area),
        Err(DockAreaChangeError::InvalidPanel(_))
    ));
    assert_eq!(layout, before);
    area.center = split(Axis::Horizontal, vec![node(&["a"], 0), node(&["b"], 0)]);
    assert!(matches!(
        apply_dock_area_layout(&mut layout, &area),
        Err(DockAreaChangeError::UnsupportedStructure)
    ));
    assert_eq!(layout, before);
}

#[test]
fn completely_hidden_regions_keep_tree_sizes_options_and_positions() {
    let mut layout = Layout::new();
    let a = add(&mut layout, "a", DockSide::Center);
    let hidden = add(&mut layout, "hidden", DockSide::Center);
    layout.split(&hidden, &a, PortableAxis::Horizontal).unwrap();
    layout.minimize(&a).unwrap();
    layout.minimize(&hidden).unwrap();
    let edge = add(&mut layout, "edge", DockSide::Left);
    layout.minimize(&edge).unwrap();
    layout
        .set_region(
            DockSide::Left,
            RegionOptions {
                size: 450,
                open: false,
                collapsible: false,
            },
        )
        .unwrap();
    let before = layout.clone();
    let area = dock_area_layout(&layout).normalized();
    assert!(projected_keys(&area.center).is_empty());
    assert!(area.left.is_none());
    apply_dock_area_layout(&mut layout, &area).unwrap();
    assert_eq!(layout, before);
}

#[test]
fn changed_group_selections_are_applied_in_depth_first_region_order() {
    let mut layout = Layout::new();
    let a = add(&mut layout, "a", DockSide::Center);
    add(&mut layout, "b", DockSide::Center);
    let c = add(&mut layout, "c", DockSide::Center);
    add(&mut layout, "d", DockSide::Center);
    layout
        .replace_docks(vec![(
            DockSide::Center,
            PortableNode::Split {
                axis: PortableAxis::Horizontal,
                children: vec![
                    PortableNode::Tabs(vec![id("a"), id("b")]),
                    PortableNode::Tabs(vec![id("c"), id("d")]),
                ],
                sizes: vec![None, None],
            },
            RegionOptions::default(),
        )])
        .unwrap();
    let area = DockAreaLayout::new(split(
        Axis::Horizontal,
        vec![node(&["a", "b"], 0), node(&["c", "d"], 0)],
    ));
    apply_dock_area_layout(&mut layout, &area).unwrap();
    assert_eq!(selected_in_group(&layout, &a), Some(&a));
    assert_eq!(selected_in_group(&layout, &c), Some(&c));
    assert_eq!(layout.active(), Some(&c));
    let before = layout.clone();
    apply_dock_area_layout(&mut layout, &area).unwrap();
    assert_eq!(layout, before);
}

#[test]
fn malformed_raw_shapes_keys_and_sizes_are_rejected_atomically() {
    let mut layout = Layout::new();
    add(&mut layout, "a", DockSide::Center);
    add(&mut layout, "b", DockSide::Center);
    let hidden = add(&mut layout, "hidden", DockSide::Center);
    layout.minimize(&hidden).unwrap();
    layout
        .insert(
            id("float"),
            Placement::Floating(Rect::new(0, 0, 10, 10).unwrap()),
        )
        .unwrap();
    let before = layout.clone();
    let mut bad = vec![
        node(&["a"], 0),
        node(&["a", "a"], 0),
        node(&["a", "unknown"], 0),
        node(&["a", "float"], 0),
        node(&["a", "b", "hidden"], 0),
        node(&["a", "b"], 2),
        node(&[], 0),
        split(
            Axis::Horizontal,
            vec![node(&["a", "b"], 0), split(Axis::Vertical, vec![])],
        ),
    ];
    for sizes in [
        vec![],
        vec![None, None],
        vec![Some(px(0.0))],
        vec![Some(px(-1.0))],
        vec![Some(px(f32::NAN))],
        vec![Some(px(f32::INFINITY))],
        vec![Some(px(0.1))],
        vec![Some(px(u32::MAX as f32))],
    ] {
        bad.push(DockNode::Split {
            id: None,
            axis: Axis::Horizontal,
            children: vec![node(&["a", "b"], 0)],
            sizes,
        });
    }
    let mut deep = node(&["a", "b"], 0);
    for _ in 0..40 {
        deep = split(Axis::Horizontal, vec![deep]);
    }
    bad.push(deep);
    for bad in bad {
        assert!(apply_dock_area_layout(&mut layout, &DockAreaLayout::new(bad)).is_err());
        assert_eq!(layout, before);
    }
}

#[test]
fn invalid_region_sizes_do_not_change_any_tree_or_activation() {
    let mut layout = Layout::new();
    add(&mut layout, "a", DockSide::Left);
    let before = layout.clone();
    for value in [0.0, -1.0, f32::NAN, f32::INFINITY, 0.1, u32::MAX as f32] {
        let mut area = dock_area_layout(&layout);
        let region = area.left.as_mut().unwrap();
        region.size = Some(px(value));
        region.open = Some(false);
        assert!(matches!(
            apply_dock_area_layout(&mut layout, &area),
            Err(DockAreaChangeError::UnsupportedRegion)
        ));
        assert_eq!(layout, before);
    }
}

#[test]
fn change_error_converts_layout_rejection() {
    let mut layout = Layout::new();
    let error = layout.activate(&id("missing")).unwrap_err();
    let converted: DockAreaChangeError = error.into();
    assert!(matches!(converted, DockAreaChangeError::Layout(_)));
}

#[test]
fn constrained_single_child_splits_are_not_mistaken_for_synthetic_wrappers() {
    let mut layout = Layout::new();
    add(&mut layout, "a", DockSide::Center);
    let mut center = split(Axis::Horizontal, vec![node(&["a"], 0)]);
    if let DockNode::Split { sizes, .. } = &mut center {
        *sizes = vec![Some(px(400.0))];
    }
    let before = layout.clone();
    assert!(matches!(
        apply_dock_area_layout(&mut layout, &DockAreaLayout::new(center)),
        Err(DockAreaChangeError::Layout(_))
    ));
    assert_eq!(layout, before);
}

#[test]
fn mixed_group_hidden_slots_survive_visible_splits_elsewhere_and_sizes() {
    let mut layout = Layout::new();
    let a = add(&mut layout, "a", DockSide::Center);
    let hidden = add(&mut layout, "hidden", DockSide::Center);
    let b = add(&mut layout, "b", DockSide::Center);
    add(&mut layout, "c", DockSide::Center);
    layout.split(&id("c"), &a, PortableAxis::Vertical).unwrap();
    layout.minimize(&hidden).unwrap();
    let hidden_state = layout.state(&hidden);
    let mut center = split(
        Axis::Horizontal,
        vec![node(&["b", "a"], 1), node(&["c"], 0)],
    );
    if let DockNode::Split { sizes, .. } = &mut center {
        *sizes = vec![Some(px(350.0)), Some(px(200.0))];
    }
    apply_dock_area_layout(&mut layout, &DockAreaLayout::new(center)).unwrap();
    assert_eq!(layout.group(&a).unwrap(), [b, hidden.clone(), a.clone()]);
    assert_eq!(layout.state(&hidden), hidden_state);
    let before = layout.clone();
    let invalid = DockAreaLayout::new(node(&["c"], 0))
        .with_dock(DockPlacement::Left, DockRegion::new(node(&["a", "b"], 0)));
    assert!(matches!(
        apply_dock_area_layout(&mut layout, &invalid),
        Err(DockAreaChangeError::UnsupportedStructure)
    ));
    assert_eq!(layout, before);
}

#[test]
fn same_axis_normalization_restores_original_nested_portable_tree() {
    let mut layout = Layout::new();
    for key in ["a", "b", "c"] {
        add(&mut layout, key, DockSide::Center);
    }
    layout
        .replace_docks(vec![(
            DockSide::Center,
            PortableNode::Split {
                axis: PortableAxis::Horizontal,
                children: vec![
                    PortableNode::Tabs(vec![id("a")]),
                    PortableNode::Split {
                        axis: PortableAxis::Horizontal,
                        children: vec![
                            PortableNode::Tabs(vec![id("b")]),
                            PortableNode::Tabs(vec![id("c")]),
                        ],
                        sizes: vec![None, Some(120)],
                    },
                ],
                sizes: vec![Some(150), None],
            },
            RegionOptions::default(),
        )])
        .unwrap();
    let before = layout.clone();
    apply_dock_area_layout(&mut layout, &dock_area_layout(&before).normalized()).unwrap();
    assert_eq!(layout, before);
}

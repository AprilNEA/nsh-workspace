//! Native Shell 0.10.1 data interoperability contracts.

#![cfg(feature = "nsh")]

use nsh_base::dock::{DockAreaLayout, DockNode, DockPlacement, DockRegion};
use nsh_core::geometry::{Axis, px};
use nsh_dock::{DockAreaChangeError, apply_dock_area_layout, dock_area_layout, selected, tabs};
use nsh_layout::{DockSide, Layout, PanelId, Placement, Rect};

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
fn keys_and_selection_survive_upstream_normalization_and_round_trip() {
    let mut layout = Layout::new();
    let a = add(&mut layout, "编辑器/session", DockSide::Center);
    add(&mut layout, "second", DockSide::Center);
    add(&mut layout, "files", DockSide::Left);
    add(&mut layout, "outline", DockSide::Right);
    add(&mut layout, "terminal", DockSide::Bottom);
    let hidden = add(&mut layout, "hidden", DockSide::Left);
    layout.minimize(&hidden).unwrap();
    let floating = id("floating");
    layout
        .insert(
            floating,
            Placement::Floating(Rect::new(0, 0, 300, 200).unwrap()),
        )
        .unwrap();
    layout.activate(&a).unwrap();
    let before = layout.clone();
    let area = dock_area_layout(&layout).normalized();
    let DockNode::Split { children, .. } = &area.center else {
        panic!("center must be a split")
    };
    assert!(
        matches!(&children[0], DockNode::Tabs { panels, active_index: 0, .. } if panels[0].as_ref() == a.as_str())
    );
    assert!(area.left.is_some() && area.right.is_some() && area.bottom.is_some());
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
    assert_eq!(selected(&layout, DockSide::Center), Some(&a));
}

#[test]
fn moving_and_selecting_tabs_uses_existing_keys() {
    let mut layout = Layout::new();
    add(&mut layout, "a", DockSide::Center);
    let b = add(&mut layout, "b", DockSide::Center);
    add(&mut layout, "left", DockSide::Left);
    let area = DockAreaLayout::new(node(&["a"], 0)).with_dock(
        DockPlacement::Left,
        DockRegion::new(node(&["left", "b"], 1)),
    );
    apply_dock_area_layout(&mut layout, &area).unwrap();
    assert_eq!(
        tabs(&layout, DockSide::Left)
            .map(PanelId::as_str)
            .collect::<Vec<_>>(),
        ["left", "b"]
    );
    assert_eq!(selected(&layout, DockSide::Left), Some(&b));
    assert_eq!(layout.iter().count(), 3);
}

#[test]
fn unsupported_shapes_and_bad_keys_do_not_mutate_layout() {
    let mut layout = Layout::new();
    add(&mut layout, "a", DockSide::Center);
    add(&mut layout, "b", DockSide::Center);
    let before = layout.clone();
    let split = DockNode::Split {
        id: None,
        axis: Axis::Horizontal,
        children: vec![node(&["a"], 0), node(&["b"], 0)],
        sizes: vec![None, None],
    };
    assert!(matches!(
        apply_dock_area_layout(&mut layout, &DockAreaLayout::new(split.clone())),
        Err(DockAreaChangeError::UnsupportedStructure)
    ));
    let nested = DockNode::Split {
        id: None,
        axis: Axis::Horizontal,
        children: vec![split],
        sizes: vec![None],
    };
    assert!(apply_dock_area_layout(&mut layout, &DockAreaLayout::new(nested)).is_err());
    for bad in [
        node(&["a"], 0),
        node(&["a", "a"], 0),
        node(&["a", "unknown"], 0),
        node(&["a", "b"], 2),
    ] {
        assert!(apply_dock_area_layout(&mut layout, &DockAreaLayout::new(bad)).is_err());
        assert_eq!(layout, before);
    }
    let constrained = DockNode::Split {
        id: None,
        axis: Axis::Horizontal,
        children: vec![node(&["a", "b"], 0)],
        sizes: vec![Some(px(400.0))],
    };
    assert!(apply_dock_area_layout(&mut layout, &DockAreaLayout::new(constrained)).is_err());
    assert_eq!(layout, before);
}

#[test]
fn unsupported_region_changes_are_explicit_and_atomic() {
    let mut layout = Layout::new();
    add(&mut layout, "a", DockSide::Left);
    let before = layout.clone();
    for (size, open, collapsible) in [
        (Some(px(300.0)), None, None),
        (None, Some(false), None),
        (None, None, Some(false)),
    ] {
        let mut area = dock_area_layout(&layout);
        let region = area.left.as_mut().unwrap();
        region.size = size;
        region.open = open;
        region.collapsible = collapsible;
        assert!(matches!(
            apply_dock_area_layout(&mut layout, &area),
            Err(DockAreaChangeError::UnsupportedRegion)
        ));
        assert_eq!(layout, before);
    }
}

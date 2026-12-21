//! Pure docking projection and mutation contracts.

use nsh_dock::{ReorderError, dock, reorder, selected, tabs};
use nsh_layout::{DockSide, Layout, PanelId, PanelState, Placement, Rect};

fn id(key: &str) -> PanelId {
    PanelId::new(key).unwrap()
}

fn add(layout: &mut Layout, key: &str, side: DockSide) -> PanelId {
    let key = id(key);
    layout.insert(key.clone(), Placement::Docked(side)).unwrap();
    key
}

fn keys(layout: &Layout, side: DockSide) -> Vec<&str> {
    tabs(layout, side).map(PanelId::as_str).collect()
}

#[test]
fn empty_groups_are_reversible_and_unselected() {
    let layout = Layout::new();
    for side in [
        DockSide::Center,
        DockSide::Left,
        DockSide::Right,
        DockSide::Bottom,
    ] {
        assert_eq!(tabs(&layout, side).next(), None);
        assert_eq!(tabs(&layout, side).next_back(), None);
        assert_eq!(selected(&layout, side), None);
    }
}

#[test]
fn tabs_keep_order_but_selection_tracks_activation() {
    let mut layout = Layout::new();
    let a = add(&mut layout, "a", DockSide::Left);
    let b = add(&mut layout, "b", DockSide::Left);
    let c = add(&mut layout, "c", DockSide::Left);
    add(&mut layout, "elsewhere", DockSide::Right);
    layout.activate(&a).unwrap();
    assert_eq!(keys(&layout, DockSide::Left), ["a", "b", "c"]);
    assert_eq!(selected(&layout, DockSide::Left), Some(&a));
    assert_eq!(
        tabs(&layout, DockSide::Left).rev().collect::<Vec<_>>(),
        [&c, &b, &a]
    );
    layout.minimize(&a).unwrap();
    assert_eq!(keys(&layout, DockSide::Left), ["b", "c"]);
    assert_ne!(selected(&layout, DockSide::Left), Some(&a));
}

#[test]
fn docking_restores_and_preserves_a_floating_key() {
    let mut layout = Layout::new();
    let panel = id("persistent/session");
    layout
        .insert(
            panel.clone(),
            Placement::Floating(Rect::new(1, 2, 300, 200).unwrap()),
        )
        .unwrap();
    layout.minimize(&panel).unwrap();
    dock(&mut layout, &panel, DockSide::Bottom).unwrap();
    assert_eq!(
        layout.state(&panel),
        Some(PanelState::Visible(Placement::Docked(DockSide::Bottom)))
    );
    assert_eq!(selected(&layout, DockSide::Bottom), Some(&panel));
    assert_eq!(layout.iter().count(), 1);
    let before = layout.clone();
    assert!(dock(&mut layout, &id("missing"), DockSide::Center).is_err());
    assert_eq!(layout, before);
}

#[test]
fn reorder_changes_only_tab_order_not_selection_or_placement() {
    let mut layout = Layout::new();
    let a = add(&mut layout, "a", DockSide::Center);
    add(&mut layout, "other", DockSide::Right);
    let b = add(&mut layout, "b", DockSide::Center);
    let c = add(&mut layout, "c", DockSide::Center);
    add(&mut layout, "tail", DockSide::Right);
    layout.activate(&b).unwrap();
    reorder(&mut layout, &c, Some(&a)).unwrap();
    assert_eq!(keys(&layout, DockSide::Center), ["c", "a", "b"]);
    reorder(&mut layout, &c, None).unwrap();
    assert_eq!(keys(&layout, DockSide::Center), ["a", "b", "c"]);
    assert_eq!(keys(&layout, DockSide::Right), ["other", "tail"]);
    assert_eq!(selected(&layout, DockSide::Center), Some(&b));
    assert_eq!(layout.iter().last().unwrap().0.as_str(), "tail");
    let before = layout.clone();
    reorder(&mut layout, &c, Some(&c)).unwrap();
    reorder(&mut layout, &c, None).unwrap();
    assert_eq!(layout, before);
}

#[test]
fn invalid_reorders_are_atomic() {
    let mut layout = Layout::new();
    let a = add(&mut layout, "a", DockSide::Left);
    let b = add(&mut layout, "b", DockSide::Right);
    let hidden = add(&mut layout, "hidden", DockSide::Left);
    layout.minimize(&hidden).unwrap();
    let before = layout.clone();
    assert!(matches!(
        reorder(&mut layout, &a, Some(&b)),
        Err(ReorderError::DifferentSide(_))
    ));
    assert!(matches!(
        reorder(&mut layout, &hidden, Some(&a)),
        Err(ReorderError::NotDocked(_))
    ));
    assert!(reorder(&mut layout, &a, Some(&id("missing"))).is_err());
    assert_eq!(layout, before);
}

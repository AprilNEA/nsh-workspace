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

#[test]
fn real_groups_have_independent_selection_and_reject_cross_split_reorder() {
    use nsh_dock::{Axis, group_tabs, select, selected_in_group};
    let mut layout = Layout::new();
    let a = add(&mut layout, "a", DockSide::Center);
    let b = add(&mut layout, "b", DockSide::Center);
    let c = add(&mut layout, "c", DockSide::Center);
    layout.split(&c, &a, Axis::Vertical).unwrap();
    select(&mut layout, &a).unwrap();
    assert_eq!(selected_in_group(&layout, &a), Some(&a));
    assert_eq!(selected_in_group(&layout, &c), Some(&c));
    assert_eq!(group_tabs(&layout, &a).collect::<Vec<_>>(), [&a, &b]);
    let before = layout.clone();
    assert!(matches!(
        reorder(&mut layout, &a, Some(&c)),
        Err(ReorderError::DifferentSide(_))
    ));
    assert_eq!(layout, before);
    reorder(&mut layout, &b, Some(&a)).unwrap();
    assert_eq!(group_tabs(&layout, &a).collect::<Vec<_>>(), [&b, &a]);
    assert_eq!(selected_in_group(&layout, &a), Some(&a));
    assert_eq!(selected_in_group(&layout, &c), Some(&c));
}

#[test]
fn reorder_keeps_hidden_group_and_unrelated_global_slots() {
    use nsh_dock::{group_tabs, selected_in_group};
    let mut layout = Layout::new();
    let a = add(&mut layout, "a", DockSide::Center);
    let other = add(&mut layout, "other", DockSide::Left);
    let hidden = add(&mut layout, "hidden", DockSide::Center);
    let b = add(&mut layout, "b", DockSide::Center);
    layout.minimize(&hidden).unwrap();
    layout.activate(&a).unwrap();
    reorder(&mut layout, &b, Some(&a)).unwrap();
    assert_eq!(
        layout.group(&a).unwrap(),
        [b.clone(), hidden.clone(), a.clone()]
    );
    assert_eq!(group_tabs(&layout, &hidden).collect::<Vec<_>>(), [&b, &a]);
    assert_eq!(
        layout.iter().map(|(id, _)| id).collect::<Vec<_>>(),
        [&b, &other, &hidden, &a]
    );
    assert_eq!(selected_in_group(&layout, &hidden), Some(&a));
    assert!(layout.state(&hidden).unwrap().is_minimized());
}

#[test]
fn overflow_pages_and_selection_windows_are_bounded_and_read_only() {
    use nsh_dock::{tab_page, tab_window};
    let mut layout = Layout::new();
    let ids: Vec<_> = (0..7)
        .map(|index| add(&mut layout, &format!("tab-{index}"), DockSide::Center))
        .collect();
    layout.minimize(&ids[2]).unwrap();
    layout.activate(&ids[5]).unwrap();
    let before = layout.clone();
    let page = tab_page(&layout, &ids[0], 0, 2);
    assert_eq!(page.panels, [&ids[0], &ids[1]]);
    assert_eq!(page.total, 6);
    assert_eq!(page.overflow_before(), 0);
    assert_eq!(page.overflow_after(), 4);
    assert_eq!(page.selected, Some(&ids[5]));
    let page = tab_page(&layout, &ids[0], usize::MAX, 2);
    assert_eq!(page.panels, [&ids[5], &ids[6]]);
    assert_eq!(page.overflow_before(), 4);
    assert_eq!(page.overflow_after(), 0);
    let window = tab_window(&layout, &ids[0], 0, 2);
    assert_eq!(window.panels, [&ids[4], &ids[5]]);
    assert_eq!(window.start, 3);
    assert!(
        tab_window(&layout, &ids[0], usize::MAX, 0)
            .panels
            .is_empty()
    );
    assert!(tab_page(&layout, &ids[0], usize::MAX, 0).panels.is_empty());
    assert_eq!(
        tab_page(&layout, &ids[0], usize::MAX, usize::MAX)
            .panels
            .len(),
        6
    );
    assert_eq!(tab_window(&layout, &id("missing"), usize::MAX, 2).total, 0);
    assert_eq!(layout, before);
}

#[test]
fn selection_does_not_restore_hidden_members_and_errors_convert() {
    use nsh_dock::{select, selected_in_group, tab_window};
    let mut layout = Layout::new();
    let hidden = add(&mut layout, "hidden", DockSide::Left);
    layout.minimize(&hidden).unwrap();
    let before = layout.clone();
    assert!(matches!(
        select(&mut layout, &hidden),
        Err(ReorderError::NotDocked(_))
    ));
    assert_eq!(selected_in_group(&layout, &hidden), None);
    assert_eq!(tab_window(&layout, &hidden, 0, 4).total, 0);
    assert_eq!(layout, before);
    let error = layout.activate(&id("unknown")).unwrap_err();
    let converted: ReorderError = error.into();
    assert!(matches!(converted, ReorderError::Layout(_)));
}

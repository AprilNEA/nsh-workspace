//! Public layout transitions and ordering invariants.
use nsh_layout::{DockSide, Layout, LayoutError, PanelId, PanelState, Placement, Rect};
use std::collections::BTreeSet;

const CENTER: Placement = Placement::Docked(DockSide::Center);

fn id(key: &str) -> PanelId {
    PanelId::new(key).unwrap()
}

fn three() -> Layout {
    let mut layout = Layout::new();
    for name in ["a", "b", "c"] {
        layout.insert(id(name), CENTER).unwrap();
    }
    layout
}

#[test]
fn minimize_preserves_placement_and_selects_the_previous_panel() {
    let mut layout = three();
    let a = id("a");
    let bounds = Placement::Floating(Rect::new(-15, 7, 450, 380).unwrap());
    layout.place(&a, bounds).unwrap();
    layout.minimize(&a).unwrap();
    layout.minimize(&a).unwrap();
    assert_eq!(layout.active(), Some(&id("c")));
    assert_eq!(layout.state(&a), Some(PanelState::Minimized(bounds)));
    assert_eq!(layout.activate(&a), Err(LayoutError::Minimized(a.clone())));
    layout.restore(&a).unwrap();
    assert_eq!(layout.active(), Some(&a));
    assert_eq!(layout.visible().next_back(), Some((&a, bounds)));
    layout.restore(&id("b")).unwrap();
    assert_eq!(layout.active(), Some(&a));
    assert_eq!(layout.remove(&a), Some(PanelState::Visible(bounds)));
    assert_eq!(layout.active(), Some(&id("c")));
}

#[test]
fn stable_order_is_independent_of_activation() {
    let mut layout = three();
    let order = |layout: &Layout| {
        layout
            .iter()
            .map(|(key, _)| key.to_string())
            .collect::<Vec<_>>()
    };
    layout.move_before(&id("c"), Some(&id("a"))).unwrap();
    assert_eq!(order(&layout), ["c", "a", "b"]);
    layout.move_before(&id("c"), Some(&id("b"))).unwrap();
    assert_eq!(order(&layout), ["a", "c", "b"]);
    layout.move_before(&id("a"), None).unwrap();
    layout.move_before(&id("c"), Some(&id("c"))).unwrap();
    assert_eq!(order(&layout), ["c", "b", "a"]);
    assert_eq!(layout.active(), Some(&id("c")));
}

#[test]
fn rejected_edits_cannot_partially_change_the_layout() {
    let mut layout = three();
    let before = layout.clone();
    let missing = id("missing");
    assert_eq!(
        layout.insert(id("a"), CENTER),
        Err(LayoutError::Duplicate(id("a")))
    );
    assert!(layout.move_before(&id("b"), Some(&missing)).is_err());
    assert!(layout.move_before(&missing, None).is_err());
    assert!(layout.minimize(&missing).is_err());
    assert!(layout.restore(&missing).is_err());
    assert!(layout.activate(&missing).is_err());
    assert!(layout.place(&missing, CENTER).is_err());
    assert_eq!(layout.remove(&missing), None);
    assert_eq!(layout, before);
}

#[test]
fn repeated_edits_keep_one_visible_entry_per_live_panel() {
    let mut layout = Layout::new();
    let keys: Vec<_> = (0..10).map(|i| id(&i.to_string())).collect();
    let mut seed = 35_u32;
    for _ in 0..3000 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let key = &keys[(seed >> 16) as usize % keys.len()];
        match (layout.state(key), (seed >> 12) % 7) {
            (None, _) => layout.insert(key.clone(), CENTER).unwrap(),
            (_, 0) => {
                layout.remove(key).unwrap();
            }
            (_, 1) => layout.minimize(key).unwrap(),
            (_, 2) => layout.restore(key).unwrap(),
            (_, 3) => layout.move_before(key, None).unwrap(),
            (_, 4) => layout
                .place(key, Placement::Floating(Rect::new(0, 0, 30, 30).unwrap()))
                .unwrap(),
            (Some(PanelState::Visible(_)), 5) => layout.activate(key).unwrap(),
            _ => layout.place(key, CENTER).unwrap(),
        }
        let shown: BTreeSet<_> = layout
            .iter()
            .filter(|(_, s)| !s.is_minimized())
            .map(|(k, _)| k)
            .collect();
        assert_eq!(shown.len(), layout.visible().len());
        assert_eq!(shown, layout.visible().map(|(k, _)| k).collect());
        assert_eq!(
            layout.active(),
            layout.visible().next_back().map(|(k, _)| k)
        );
        assert_eq!(
            layout.len(),
            layout.iter().map(|(k, _)| k).collect::<BTreeSet<_>>().len()
        );
    }
}

#[test]
fn rectangles_require_positive_dimensions() {
    assert!(Rect::new(0, 0, 0, 1).is_err());
    assert!(Rect::new(0, 0, 1, 0).is_err());
}

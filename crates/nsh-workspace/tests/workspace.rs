//! Exercise the published surface without depending on a renderer.
use nsh_workspace::{
    DockSide, Layout, PanelId, PanelState, Placement, Rect, RestoreError, Workspace, dock,
};

const CENTER: Placement = Placement::Docked(DockSide::Center);
fn id(key: &str) -> PanelId {
    PanelId::new(key).unwrap()
}
fn frame() -> Rect {
    Rect::new(50, 24, 360, 180).unwrap()
}

#[test]
fn changing_hosts_preserves_a_non_clone_session_until_close() {
    #[derive(Debug)]
    struct Draft(String);
    let mut desk = Workspace::default();
    let key = id("draft");
    desk.open(key.clone(), Draft("typed".into()), CENTER)
        .unwrap();
    desk.float(&key, frame()).unwrap();
    assert_eq!(desk.tabs(DockSide::Center).count(), 0);
    desk.session_mut(&key)
        .unwrap()
        .0
        .push_str(" while floating");
    desk.minimize(&key).unwrap();
    assert!(desk.windows().next().is_none());
    assert_eq!(desk.minimized().collect::<Vec<_>>(), [&key]);
    assert_eq!(desk.layout().active(), None);
    let rejected = desk
        .open(key.clone(), Draft("new".into()), CENTER)
        .unwrap_err();
    assert_eq!(rejected.0, "new");
    desk.restore(&key).unwrap();
    assert_eq!(desk.windows().next(), Some((&key, frame())));
    desk.dock(&key, DockSide::Bottom).unwrap();
    assert_eq!(desk.tabs(DockSide::Bottom).next(), Some(&key));
    assert_eq!(desk.close(&key).unwrap().0, "typed while floating");
    assert!(desk.close(&key).is_none());
    assert!(desk.layout().is_empty());
    assert_eq!(desk.sessions().ids().len(), 0);
}

#[test]
fn activating_floats_does_not_change_tab_order_or_selection() {
    let mut desk = Workspace::new();
    let [a, b, c, d] = ["a", "b", "c", "d"].map(id);
    for key in [&a, &b, &c, &d] {
        desk.open(key.clone(), (), CENTER).unwrap();
    }
    desk.float(&c, frame()).unwrap();
    desk.float(&d, frame()).unwrap();
    desk.activate(&c).unwrap();
    assert_eq!(desk.windows().map(|(k, _)| k).collect::<Vec<_>>(), [&d, &c]);
    assert_eq!(dock::selected(desk.layout(), DockSide::Center), Some(&b));
    desk.reorder(&b, Some(&a)).unwrap();
    assert_eq!(desk.tabs(DockSide::Center).collect::<Vec<_>>(), [&b, &a]);
    assert_eq!(desk.layout().active(), Some(&c));
    desk.minimize(&c).unwrap();
    assert_eq!(desk.layout().active(), Some(&d));
    desk.close(&d).unwrap();
    assert_eq!(desk.layout().active(), Some(&b));
}

#[test]
fn snapshot_restore_is_atomic_and_never_revives_closed_panels() {
    let mut desk = Workspace::new();
    let a = id("a");
    let b = id("b");
    desk.open(a.clone(), 7, CENTER).unwrap();
    let first = desk.layout().clone();
    desk.open(b.clone(), 42, CENTER).unwrap();
    desk.minimize(&a).unwrap();
    let second = desk.layout().clone();
    assert_eq!(
        desk.restore_layout(first),
        Err(RestoreError::Missing(b.clone()))
    );
    assert_eq!(desk.layout(), &second);
    desk.close(&b).unwrap();
    let current = desk.layout().clone();
    assert_eq!(desk.restore_layout(second), Err(RestoreError::Unknown(b)));
    assert_eq!(desk.layout(), &current);
    let mut other = Layout::new();
    other
        .insert(a.clone(), Placement::Floating(frame()))
        .unwrap();
    desk.restore_layout(other).unwrap();
    assert_eq!(
        desk.layout().state(&a),
        Some(PanelState::Visible(Placement::Floating(frame())))
    );
    assert_eq!(desk.session(&a), Some(&7));
}

#[cfg(feature = "serde")]
#[test]
fn serialized_snapshots_exclude_session_values_and_keep_newer_edits() {
    let mut desk = Workspace::new();
    let a = id("editor");
    desk.open(
        a.clone(),
        String::from("private unsaved text"),
        Placement::Floating(frame()),
    )
    .unwrap();
    desk.minimize(&a).unwrap();
    let json = serde_json::to_string(desk.layout()).unwrap();
    assert!(!json.contains("private"));
    desk.dock(&a, DockSide::Center).unwrap();
    desk.session_mut(&a).unwrap().push('!');
    desk.restore_layout(serde_json::from_str(&json).unwrap())
        .unwrap();
    assert_eq!(desk.minimized().next(), Some(&a));
    desk.restore(&a).unwrap();
    assert_eq!(desk.windows().next(), Some((&a, frame())));
    assert_eq!(desk.session(&a).unwrap(), "private unsaved text!");
}

//! Shared contracts exercised without a rendering backend.
use nsh_workspace::{
    Axis, CloseError, CloseIntent, ClosePolicy, Direction, DockSide, LayoutError, PanelAction,
    PanelId, PanelPolicy, Placement, Rect, RestoreError, RestoreMode, Workspace,
    float::{Arrangement, SnapTarget},
};

#[derive(Debug)]
struct Draft(String);
fn id(key: &str) -> PanelId {
    PanelId::new(key).unwrap()
}
fn frame(x: i32) -> Rect {
    Rect::new(x, 4, 50, 60).unwrap()
}
fn desk() -> Workspace<Draft> {
    let mut desk = Workspace::new();
    for name in ["a", "b", "c", "d"] {
        desk.open(
            id(name),
            Draft(format!("draft-{name}")),
            Placement::Docked(DockSide::Center),
        )
        .unwrap();
    }
    desk
}

#[test]
fn floating_layers_and_viewport_changes_do_not_rewrite_focus_or_wake_hidden_windows() {
    let mut w = desk();
    let [a, b, c, d] = ["a", "b", "c", "d"].map(id);
    for key in [&a, &b, &c, &d] {
        w.float(key, frame(800)).unwrap();
    }
    w.set_always_on_top(&b, true).unwrap();
    w.set_always_on_top(&c, true).unwrap();
    w.minimize(&d).unwrap();
    w.activate(&a).unwrap();
    w.refit(frame(0));
    assert_eq!(
        w.windows().collect::<Vec<_>>(),
        [(&a, frame(0)), (&b, frame(0)), (&c, frame(0))]
    );
    assert_eq!(w.layout().active(), Some(&a));
    assert_eq!(w.minimized().next(), Some(&d));
    assert_eq!(w.layout().last_floating(&d), Some(frame(0)));
    assert!(w.undo());
    assert_eq!(w.layout().last_floating(&d), Some(frame(0)));
    w.snap(&b, SnapTarget::Right).unwrap();
    assert!(!w.layout().is_always_on_top(&b));
    w.detach(&b, frame(700)).unwrap();
    assert_eq!(w.layout().last_floating(&b), Some(frame(0)));
}

#[test]
fn live_gestures_coalesce_cancel_and_never_undo_typed_data() {
    let mut w = desk();
    let a = id("a");
    w.set_history_limit(2);
    let initial = w.layout().clone();
    assert!(w.begin_edit());
    assert!(!w.begin_edit());
    for x in 0..100 {
        w.float(&a, frame(x)).unwrap();
    }
    w.session_mut(&a).unwrap().0.push('!');
    assert!(!w.undo());
    assert!(w.cancel_edit());
    assert_eq!(&initial, w.layout());
    assert!(!w.can_undo());
    assert!(w.begin_edit());
    for x in 0..100 {
        w.float(&a, frame(x)).unwrap();
    }
    assert!(w.commit_edit());
    assert!(w.undo());
    assert_eq!(&initial, w.layout());
    assert!(!w.undo());
    assert!(w.redo());
    assert_eq!(w.layout().last_floating(&a), Some(frame(99)));
    assert_eq!(w.session(&a).unwrap().0, "draft-a!");
    w.minimize(&a).unwrap();
    w.restore(&a).unwrap();
    assert!(w.undo());
    assert!(w.undo());
    assert!(!w.undo());
    w.maximize(&a).unwrap();
    assert!(!w.redo());
    assert!(w.begin_edit());
    w.close(&a).unwrap();
    assert!(!w.cancel_edit());
    assert!(!w.undo());
    assert!(w.session(&a).is_none());
}

#[test]
fn failed_policy_edits_leave_layout_history_and_session_untouched() {
    use PanelAction::*;
    let mut w = desk();
    let [a, b] = ["a", "b"].map(id);
    let mut saved = w.layout().clone();
    saved.place(&a, Placement::Floating(frame(0))).unwrap();
    w.set_policy(
        &a,
        PanelPolicy::default()
            .deny(Move)
            .deny(Minimize)
            .deny(Maximize)
            .with_close(ClosePolicy::Confirm),
    )
    .unwrap();
    let before = w.layout().clone();
    assert_eq!(
        w.float(&a, frame(0)),
        Err(LayoutError::Denied(a.clone(), Move))
    );
    assert!(w.reorder(&b, Some(&a)).is_err());
    assert!(w.split(&a, &b, Axis::Vertical).is_err());
    assert!(w.minimize_all().is_err());
    assert!(w.arrange(Arrangement::Columns, frame(0)).is_err());
    assert!(w.maximize(&a).is_err());
    assert!(matches!(
        w.restore_with(saved, RestoreMode::BestEffort),
        Err(RestoreError::Rejected(_))
    ));
    assert_eq!(&before, w.layout());
    assert!(!w.can_undo());
    assert!(w.close(&a).is_none());
    assert!(matches!(
        w.try_close(&a, CloseIntent::Request),
        Err(CloseError::ConfirmationRequired(_))
    ));
    assert_eq!(
        w.try_close(&a, CloseIntent::Confirmed).unwrap().0,
        "draft-a"
    );
    w.set_policy(&b, PanelPolicy::default().with_close(ClosePolicy::Deny))
        .unwrap();
    assert!(matches!(
        w.try_close(&b, CloseIntent::Confirmed),
        Err(CloseError::Denied(_))
    ));
}

#[test]
fn resize_and_pin_are_distinct_from_move_and_restore_cannot_bypass_minimize_policy() {
    let mut w = desk();
    let a = id("a");
    w.float(&a, frame(0)).unwrap();
    w.minimize(&a).unwrap();
    w.set_policy(
        &a,
        PanelPolicy::default()
            .deny(PanelAction::Resize)
            .deny(PanelAction::Pin)
            .deny(PanelAction::Minimize),
    )
    .unwrap();
    w.restore(&a).unwrap();
    assert!(!w.undo());
    w.float(&a, frame(10)).unwrap();
    assert!(w.float(&a, Rect::new(10, 4, 70, 60).unwrap()).is_err());
    assert!(w.set_always_on_top(&a, true).is_err());
    assert_eq!(w.layout().last_floating(&a), Some(frame(10)));
}

#[test]
fn mru_does_not_oscillate_and_tab_cycle_stays_in_the_active_leaf() {
    use Direction::*;
    let mut w = desk();
    let [a, b, c, d] = ["a", "b", "c", "d"].map(id);
    w.remember_focus(&a, Some("hostname")).unwrap();
    w.minimize(&b).unwrap();
    assert_eq!(w.cycle(Next), Some(&c));
    assert_eq!(w.cycle(Next), Some(&a));
    assert_eq!(w.focus_target().unwrap().child, Some("hostname"));
    assert_eq!(w.cycle(Previous), Some(&c));
    w.end_cycle();
    assert_eq!(w.cycle(Next), Some(&a));
    w.split(&d, &a, Axis::Horizontal).unwrap();
    w.activate(&a).unwrap();
    assert_eq!(w.cycle_tab(Next), Some(&c));
    assert_eq!(w.cycle_tab(Next), Some(&a));
    w.float(&a, frame(10)).unwrap();
    assert_eq!(w.cycle_tab(Next), None);
    assert_eq!(w.focus_target().unwrap().child, Some("hostname"));
    w.close(&a);
    w.open(a, Draft("new".into()), Placement::Docked(DockSide::Right))
        .unwrap();
    assert_eq!(w.focus_target().unwrap().child, None);
}

#[test]
fn presets_and_restore_modes_reconcile_only_layout_not_membership() {
    let mut w = desk();
    let [a, b, c, d, e] = ["a", "b", "c", "d", "e"].map(id);
    w.split(&c, &a, Axis::Horizontal).unwrap();
    w.split(&d, &c, Axis::Vertical).unwrap();
    w.save_preset("work");
    w.open(
        e.clone(),
        Draft("added".into()),
        Placement::Floating(frame(5)),
    )
    .unwrap();
    w.set_always_on_top(&e, true).unwrap();
    w.minimize(&e).unwrap();
    w.float(&a, frame(10)).unwrap();
    assert_eq!(
        w.load_preset("work", RestoreMode::Strict),
        Err(RestoreError::Missing(e.clone()))
    );
    assert_eq!(
        w.load_preset("work", RestoreMode::Merge).unwrap().added,
        std::slice::from_ref(&e)
    );
    w.close(&c);
    w.minimize(&a).unwrap();
    w.session_mut(&b).unwrap().0.push('!');
    let before = w.layout().clone();
    assert_eq!(
        w.load_preset("work", RestoreMode::Merge),
        Err(RestoreError::Unknown(c.clone()))
    );
    let report = w.load_preset("work", RestoreMode::BestEffort).unwrap();
    assert_eq!(report.ignored, [c]);
    assert_eq!(report.added, std::slice::from_ref(&e));
    assert_eq!(w.minimized().next(), Some(&e));
    assert!(w.layout().is_always_on_top(&e));
    assert_eq!(w.layout().active(), Some(&d));
    assert_eq!(w.session(&b).unwrap().0, "draft-b!");
    assert!(w.undo());
    assert_eq!(w.layout(), &before);
}

#[cfg(feature = "serde")]
#[test]
fn v2_restores_a_zoomed_dock_and_rejects_inconsistent_window_metadata() {
    use serde_json::json;
    let mut w = desk();
    let [a, b] = ["a", "b"].map(id);
    w.float(&a, frame(60)).unwrap();
    w.dock(&a, DockSide::Right).unwrap();
    w.remember_focus(&a, Some("private-field")).unwrap();
    w.maximize(&a).unwrap();
    w.minimize(&a).unwrap();
    w.restore(&a).unwrap();
    let value = serde_json::to_value(w.layout()).unwrap();
    assert!(!value.to_string().contains("draft-"));
    assert!(!value.to_string().contains("private-field"));
    let mut other = desk();
    other
        .restore_layout(serde_json::from_value(value.clone()).unwrap())
        .unwrap();
    assert_eq!(other.layout().maximized(), Some(&a));
    other.unmaximize(&a).unwrap();
    assert_eq!(other.tabs(DockSide::Right).next(), Some(&a));
    other.detach(&a, frame(0)).unwrap();
    assert_eq!(other.windows().next(), Some((&a, frame(60))));
    for (key, invalid) in [
        ("maximized", json!(["stale"])),
        ("maximized", json!(["a", "a"])),
        ("topmost", json!([b])),
        ("detached", json!([["missing", frame(2)]])),
    ] {
        let mut data = value.clone();
        data["windows"][key] = invalid;
        assert!(serde_json::from_value::<nsh_workspace::Layout>(data).is_err());
    }
}

#[cfg(feature = "nsh")]
#[test]
fn native_tree_edits_cannot_evade_live_policy() {
    use nsh_workspace::dock;
    let mut w = desk();
    let [a, b] = ["a", "b"].map(id);
    w.set_policy(&a, PanelPolicy::default().deny(PanelAction::Move))
        .unwrap();
    let before = w.layout().clone();
    let mut proposed = before.clone();
    proposed.split(&a, &b, Axis::Horizontal).unwrap();
    let native = dock::dock_area_layout(&proposed);
    assert!(w.apply_dock_area_layout(&native).is_err());
    assert_eq!(w.layout(), &before);
    assert!(!w.can_undo());
}

#[test]
fn new_windows_keep_their_own_activation_order_during_merge() {
    let mut w = desk();
    w.minimize_all().unwrap();
    w.save_preset("hidden");
    for name in ["e", "f", "g"] {
        w.open(
            id(name),
            Draft(String::new()),
            Placement::Floating(frame(10)),
        )
        .unwrap();
    }
    w.activate(&id("f")).unwrap();
    w.restore(&id("a")).unwrap();
    let report = w.load_preset("hidden", RestoreMode::Merge).unwrap();
    assert_eq!(report.added, ["e", "f", "g"].map(id));
    assert_eq!(
        w.windows().map(|(id, _)| id.as_str()).collect::<Vec<_>>(),
        ["e", "g", "f"]
    );
    assert_eq!(w.layout().active(), Some(&id("f")));
}

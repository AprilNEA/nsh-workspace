//! Run with `cargo run -p nsh-workspace --example workbench --no-default-features`.
use nsh_workspace::{
    Axis, CloseError, CloseIntent, ClosePolicy, Direction, DockSide, PanelAction, PanelId,
    PanelPolicy, Placement, Rect, RestoreMode, Workspace, float::Arrangement,
};

#[derive(Debug)]
enum Session {
    Selection(u64),
    Editor(String),
    Stream,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut workbench = Workspace::new();
    let [resources, editor, logs, metrics] = ["resources", "editor", "logs", "metrics"]
        .map(|key| PanelId::new(key).expect("static key"));
    for (id, session, side) in [
        (&resources, Session::Selection(42), DockSide::Left),
        (&editor, Session::Editor("node".into()), DockSide::Center),
        (&logs, Session::Stream, DockSide::Center),
        (&metrics, Session::Stream, DockSide::Center),
    ] {
        workbench
            .open(id.clone(), session, Placement::Docked(side))
            .expect("unique ID");
    }
    workbench.split(&logs, &editor, Axis::Vertical)?;
    workbench.split(&metrics, &editor, Axis::Horizontal)?;
    workbench.set_split_sizes(DockSide::Center, &[], vec![None, Some(180)])?;
    workbench.set_policy(
        &editor,
        PanelPolicy::default().with_close(ClosePolicy::Confirm),
    )?;
    workbench.remember_focus(&editor, Some("hostname"))?;
    workbench.activate(&editor)?;
    workbench.save_preset("inspect");
    workbench.arrange(Arrangement::Tile, Rect::new(0, 0, 1200, 800)?)?;
    workbench.save_preset("compare");
    if let Some(Session::Editor(hostname)) = workbench.session_mut(&editor) {
        hostname.push_str("-01");
    }
    assert!(matches!(
        workbench.try_close(&editor, CloseIntent::Request),
        Err(CloseError::ConfirmationRequired(_))
    ));
    workbench.cycle(Direction::Next);
    workbench.end_cycle();
    assert!(workbench.undo());
    assert_eq!(workbench.focus_target().unwrap().child, Some("hostname"));
    workbench.close(&metrics);
    let events = PanelId::new("events")?;
    workbench
        .open(
            events.clone(),
            Session::Stream,
            Placement::Docked(DockSide::Bottom),
        )
        .unwrap();
    let report = workbench.load_preset("inspect", RestoreMode::BestEffort)?;
    assert_eq!(report.ignored, [metrics]);
    assert_eq!(report.added, [events]);
    workbench.set_policy(&resources, PanelPolicy::default().deny(PanelAction::Move))?;
    assert!(
        workbench
            .load_preset("compare", RestoreMode::BestEffort)
            .is_err()
    );
    assert!(matches!(
        workbench.session(&resources),
        Some(Session::Selection(42))
    ));
    assert!(matches!(workbench.session(&editor), Some(Session::Editor(name)) if name == "node-01"));
    println!("Workbench: split, tile, undo and reconcile preserved selection, draft and focus.");
    Ok(())
}

//! Run with `cargo run -p nsh-workspace --example round_trip`.
use nsh_workspace::{DockSide, PanelId, Placement, Rect, Workspace, float};

#[derive(Debug, PartialEq)]
enum Session {
    Selection(Vec<u64>),
    Draft(String),
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut desk = Workspace::new();
    let hosts = PanelId::new("hosts")?;
    let editor = PanelId::new("create-host")?;
    desk.open(
        hosts.clone(),
        Session::Selection(vec![42, 81]),
        Placement::Docked(DockSide::Center),
    )
    .unwrap();
    desk.open(
        editor.clone(),
        Session::Draft("worker-".into()),
        Placement::Docked(DockSide::Right),
    )
    .unwrap();
    let viewport = Rect::new(0, 0, 1024, 720)?;
    let initial = Rect::new(40, 30, 440, 320)?;
    desk.float(&editor, initial)?;
    let moved = float::drag(initial, 80, 40, viewport);
    desk.float(&editor, moved)?;
    if let Some(Session::Draft(name)) = desk.session_mut(&editor) {
        name.push_str("01");
    }
    desk.minimize(&editor)?;
    assert_eq!(desk.layout().active(), Some(&hosts));
    assert_eq!(desk.minimized().next(), Some(&editor));
    desk.restore(&editor)?;
    assert_eq!(desk.windows().next(), Some((&editor, moved)));
    desk.dock(&editor, DockSide::Right)?;
    assert_eq!(
        desk.session(&editor),
        Some(&Session::Draft("worker-01".into()))
    );
    assert_eq!(
        desk.session(&hosts),
        Some(&Session::Selection(vec![42, 81]))
    );
    println!("Dock → float → move → minimize → restore → dock: draft and selection preserved.");
    Ok(())
}

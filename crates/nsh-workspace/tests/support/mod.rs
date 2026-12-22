//! A small host fixture, not a styled app. All state lives above both renderers.
use nsh_base::{
    button,
    dock::{DockAreaLayout, DockPanel, DockTab},
    input,
};
use nsh_core::prelude::*;
use nsh_workspace::{DockSide, PanelId, Placement, Rect, Workspace, dock_area, floating_panels};

type Desk = Signal<Workspace<Signal<String>>>;

fn id() -> PanelId {
    PanelId::new("notes").unwrap()
}

fn editor(desk: Desk, host: &'static str) -> impl IntoElement {
    let draft = desk.with_untracked(|w| *w.session(&id()).unwrap());
    view().flex_1().test_id(host).child(
        input()
            .test_id("draft")
            .label("Notes")
            .h_10()
            .value(move || draft.get())
            .on_change(move |text: &str| draft.set(text.to_owned())),
    )
}

fn action(label: &'static str, f: impl Fn() + 'static) -> impl IntoElement {
    button().on_press(f).h_9().px_2().child(text(label))
}

/// Build the same NSH surface for engine and platform tests.
pub(super) fn fixture() -> impl IntoElement {
    let mut initial = Workspace::new();
    initial
        .open(
            PanelId::new("files").unwrap(),
            signal(String::new()),
            Placement::Docked(DockSide::Center),
        )
        .unwrap();
    initial
        .open(
            id(),
            signal(String::new()),
            Placement::Docked(DockSide::Center),
        )
        .unwrap();
    let desk = signal(initial);
    let controls = view()
        .flex_row()
        .child(action("Float", move || {
            desk.update(|w| {
                w.float(&id(), Rect::new(24, 48, 280, 140).unwrap())
                    .unwrap()
            });
        }))
        .child(action("Minimize", move || {
            desk.update(|w| w.minimize(&id()).unwrap());
        }))
        .child(action("Restore", move || {
            desk.update(|w| w.restore(&id()).unwrap());
        }))
        .child(action("Dock", move || {
            desk.update(|w| w.dock(&id(), DockSide::Center).unwrap());
        }))
        .child(action("Split", move || {
            desk.update(|w| {
                w.split(
                    &id(),
                    &PanelId::new("files").unwrap(),
                    nsh_workspace::Axis::Horizontal,
                )
                .unwrap()
            });
        }))
        .child(action("Zoom", move || {
            desk.update(|w| w.maximize(&id()).unwrap());
        }))
        .child(action("Unzoom", move || {
            desk.update(|w| w.unmaximize(&id()).unwrap());
        }));
    let area = dock_area(desk.read_only())
        .flex_1()
        .tab_bar_style(|s| s.flex_row().h_8())
        .render_tab(|tab: &DockTab| {
            text(tab.panel.to_string())
                .test_id(&format!("tab-{}", tab.panel))
                .px_3()
                .h_8()
        })
        .render_panel(move |panel: &DockPanel| {
            if panel.id.as_str() == "notes" {
                editor(desk, "in-dock").into_element()
            } else {
                action("Float files", move || {
                    desk.update(|w| {
                        w.float(
                            &PanelId::new("files").unwrap(),
                            Rect::new(350, 48, 220, 140).unwrap(),
                        )
                        .unwrap()
                    });
                })
                .into_element()
            }
        })
        .on_layout_change(move |next: &DockAreaLayout| {
            desk.update(|w| w.apply_dock_area_layout(next).unwrap());
        });
    let viewport = signal(Rect::new(0, 0, 1, 1).unwrap());
    let floats = floating_panels(desk.read_only(), move |key| {
        if key.as_str() == "files" {
            return view().flex_1().test_id("floating-files").child(action(
                "Raise notes",
                move || {
                    desk.update(|w| {
                        w.restore(&id()).unwrap();
                        w.activate(&id()).unwrap();
                    });
                },
            ));
        }
        let dragged = key.clone();
        let key = key.clone();
        let handle = nsh_workspace::float::floating_drag_handle(
            move || {
                desk.with_untracked(|w| {
                    let Some(Placement::Floating(bounds)) =
                        w.layout().state(&key).map(|s| s.placement())
                    else {
                        panic!("drag handle must belong to a floating panel");
                    };
                    bounds
                })
            },
            move || viewport.get_untracked(),
            move |next| desk.update(|w| w.float(&dragged, next).unwrap()),
        );
        view()
            .flex_1()
            .child(handle.h_8().test_id("move-notes").child(text("Move notes")))
            .child(editor(desk, "in-float"))
    });
    let surface = view()
        .flex_1()
        .on_layout(move |bounds: &nsh_core::Bounds<Points>| {
            if let Ok(rect) = Rect::new(
                0,
                0,
                bounds.size.width.0 as u32,
                bounds.size.height.0 as u32,
            ) {
                viewport.set(rect);
            }
        });
    view()
        .flex_1()
        .child(controls)
        .child(
            surface
                .child(area)
                .child(floats)
                .child(nsh_workspace::maximized_panel(
                    desk.read_only(),
                    move |_| editor(desk, "in-zoom"),
                )),
        )
        .child(text(move || {
            desk.with(|w| match w.minimized().next() {
                Some(key) => format!("Minimized {key}"),
                None => format!("Active {}", w.layout().active().unwrap()),
            })
        }))
}

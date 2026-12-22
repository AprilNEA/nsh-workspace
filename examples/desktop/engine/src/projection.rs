//! Stable browser view model, independent of the durable snapshot schema.
use nsh_workspace::{DockNode, DockSide, Layout, Rect};
use serde_json::{Value, json};

pub(super) fn bounds(rect: Rect) -> [i64; 4] {
    [
        rect.x().into(),
        rect.y().into(),
        rect.width().into(),
        rect.height().into(),
    ]
}

fn project(layout: &Layout, node: &DockNode) -> Value {
    match node {
        DockNode::Tabs(tabs) => json!({
            "kind": "tabs", "tabs": tabs,
            "selected": tabs.first().and_then(|id| layout.selected(id)),
        }),
        DockNode::Split {
            axis,
            children,
            sizes,
        } => json!({
            "kind": "split", "axis": axis, "sizes": sizes,
            "children": children.iter().map(|node| project(layout, node)).collect::<Vec<_>>(),
        }),
    }
}

pub(super) fn regions(layout: &Layout) -> Vec<Value> {
    [
        DockSide::Center,
        DockSide::Left,
        DockSide::Right,
        DockSide::Bottom,
    ]
    .into_iter()
    .filter_map(|side| {
        let node = layout.root(side)?;
        let options = layout.region(side);
        Some(json!({"side": side, "root": project(layout, node),
                "size": options.size, "open": options.open, "collapsible": options.collapsible}))
    })
    .collect()
}

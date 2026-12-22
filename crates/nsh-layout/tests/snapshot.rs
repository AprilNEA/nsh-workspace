//! Compatibility fixture for the version-one snapshot.
#![cfg(feature = "serde")]
use nsh_layout::{Layout, PanelId};
use serde_json::{Value, json};

fn saved() -> Value {
    json!({"version":1, "panels":[
        ["docs", {"visible":{"docked":"center"}}],
        ["logs", {"minimized":{"floating":{"x":-20,"y":48,"width":600,"height":200}}}],
        ["files", {"visible":{"docked":"left"}}]
    ], "activation":["files","docs"]})
}

#[test]
fn preserves_both_orders_and_hidden_geometry() {
    let mut layout: Layout = serde_json::from_value(saved()).unwrap();
    let upgraded = serde_json::to_value(&layout).unwrap();
    assert_eq!(upgraded["version"], 2);
    assert_eq!(upgraded["panels"], saved()["panels"]);
    assert_eq!(upgraded["activation"], saved()["activation"]);
    assert_eq!(
        upgraded["roots"],
        json!([
            ["center", {"tabs":["docs"]}], ["left", {"tabs":["files"]}]
        ])
    );
    assert!(upgraded.get("windows").is_some());
    let logs = PanelId::new("logs").unwrap();
    layout.restore(&logs).unwrap();
    assert_eq!(layout.active(), Some(&logs));
    let bytes = serde_json::to_vec(&layout).unwrap();
    assert_eq!(serde_json::from_slice::<Layout>(&bytes).unwrap(), layout);
}

#[test]
fn malformed_snapshots_are_not_silently_repaired() {
    for invalid in [
        json!(["docs", "docs"]),
        json!(["docs"]),
        json!(["files", "logs", "docs"]),
        json!(["files", "unknown"]),
    ] {
        let mut value = saved();
        value["activation"] = invalid;
        assert!(serde_json::from_value::<Layout>(value).is_err());
    }
    for (path, invalid) in [
        ("/version", json!(3)),
        ("/panels/1/0", json!("docs")),
        ("/panels/1/0", json!("")),
        ("/panels/1/1/minimized/floating/width", json!(0)),
    ] {
        let mut value = saved();
        *value.pointer_mut(path).unwrap() = invalid;
        assert!(serde_json::from_value::<Layout>(value).is_err());
    }
}

fn saved_v2() -> Value {
    serde_json::to_value(serde_json::from_value::<Layout>(saved()).unwrap()).unwrap()
}

#[test]
fn v2_requires_complete_consistent_metadata() {
    let valid = saved_v2();
    let layout: Layout = serde_json::from_value(valid.clone()).unwrap();
    assert_eq!(serde_json::to_value(layout).unwrap(), valid);
    for field in [
        "roots",
        "regions",
        "windows",
        "activation",
        "panels",
        "version",
    ] {
        let mut value = valid.clone();
        value.as_object_mut().unwrap().remove(field);
        assert!(
            serde_json::from_value::<Layout>(value).is_err(),
            "missing {field}"
        );
    }
    for (path, invalid) in [
        ("/version", json!(1)),
        ("/version", json!(3)),
        ("/roots", json!([])),
        (
            "/roots",
            json!([["left", {"tabs":["docs"]}], ["center", {"tabs":["files"]}]]),
        ),
        (
            "/roots",
            json!([["center", {"tabs":["docs"]}], ["center", {"tabs":["files"]}]]),
        ),
        ("/roots/0/1/tabs", json!(["docs", "docs"])),
        ("/roots/0/1/tabs", json!(["logs", "docs"])),
        ("/roots/0/1/tabs", json!([])),
        ("/regions/0/size", json!(0)),
        ("/regions", json!([])),
        ("/windows/topmost", json!(["docs"])),
        ("/windows/maximized", json!(["unknown"])),
        ("/activation", json!(["docs", "docs"])),
        (
            "/roots/0/1",
            json!({"split":{"axis":"horizontal", "children":[{"tabs":["docs"]}], "sizes":[null]}}),
        ),
    ] {
        let mut value = valid.clone();
        *value.pointer_mut(path).unwrap() = invalid;
        assert!(
            serde_json::from_value::<Layout>(value).is_err(),
            "accepted {path}"
        );
    }
    for value in [
        {
            let mut value = valid.clone();
            value["extra"] = json!(true);
            value
        },
        {
            let mut value = valid.clone();
            value["regions"][0]["extra"] = json!(true);
            value
        },
        {
            let mut value = saved();
            value["extra"] = json!(true);
            value
        },
        {
            let mut value = saved();
            value["panels"][1][1]["minimized"]["floating"]["extra"] = json!(true);
            value
        },
    ] {
        assert!(serde_json::from_value::<Layout>(value).is_err());
    }
}

#[test]
fn v2_does_not_repair_tab_order_or_minimized_membership() {
    use nsh_layout::{DockSide, Placement};
    let mut layout = Layout::new();
    for name in ["a", "b"] {
        layout
            .insert(
                PanelId::new(name).unwrap(),
                Placement::Docked(DockSide::Center),
            )
            .unwrap();
    }
    layout.minimize(&PanelId::new("b").unwrap()).unwrap();
    let valid = serde_json::to_value(&layout).unwrap();
    assert_eq!(
        serde_json::from_value::<Layout>(valid.clone()).unwrap(),
        layout
    );
    for ids in [json!(["b", "a"]), json!(["a"])] {
        let mut invalid = valid.clone();
        invalid["roots"][0][1]["tabs"] = ids;
        assert!(serde_json::from_value::<Layout>(invalid).is_err());
    }
}

#[test]
fn deepest_accepted_tree_round_trips_with_default_json_limits() {
    use nsh_layout::{Axis, DockNode, DockSide, MAX_DOCK_DEPTH, Placement, RegionOptions};
    let mut layout = Layout::new();
    let first = PanelId::new("root").unwrap();
    layout
        .insert(first.clone(), Placement::Docked(DockSide::Center))
        .unwrap();
    let mut root = DockNode::Tabs(vec![first]);
    for index in 1..MAX_DOCK_DEPTH {
        let id = PanelId::new(format!("leaf-{index}")).unwrap();
        layout
            .insert(id.clone(), Placement::Docked(DockSide::Center))
            .unwrap();
        root = DockNode::Split {
            axis: Axis::Horizontal,
            children: vec![root, DockNode::Tabs(vec![id])],
            sizes: vec![Some(20), None],
        };
    }
    layout
        .replace_docks(vec![(DockSide::Center, root, RegionOptions::default())])
        .unwrap();
    let json = serde_json::to_string(&layout).unwrap();
    assert_eq!(serde_json::from_str::<Layout>(&json).unwrap(), layout);
}

#[test]
fn roots_have_canonical_region_order() {
    use nsh_layout::{DockNode, DockSide, Placement, RegionOptions};
    let mut layout = Layout::new();
    for (name, side) in [
        ("bottom", DockSide::Bottom),
        ("right", DockSide::Right),
        ("left", DockSide::Left),
        ("center", DockSide::Center),
    ] {
        layout
            .insert(PanelId::new(name).unwrap(), Placement::Docked(side))
            .unwrap();
    }
    let canonical = serde_json::to_value(&layout).unwrap();
    let sides: Vec<_> = canonical["roots"]
        .as_array()
        .unwrap()
        .iter()
        .map(|root| root[0].as_str().unwrap())
        .collect();
    assert_eq!(sides, ["center", "left", "right", "bottom"]);
    let mut reversed = canonical.clone();
    reversed["roots"].as_array_mut().unwrap().reverse();
    assert_eq!(
        serde_json::to_value(serde_json::from_value::<Layout>(reversed).unwrap()).unwrap(),
        canonical
    );
    layout
        .replace_docks(vec![
            (
                DockSide::Bottom,
                DockNode::Tabs(vec![PanelId::new("bottom").unwrap()]),
                RegionOptions::default(),
            ),
            (
                DockSide::Right,
                DockNode::Tabs(vec![PanelId::new("right").unwrap()]),
                RegionOptions::default(),
            ),
            (
                DockSide::Left,
                DockNode::Tabs(vec![PanelId::new("left").unwrap()]),
                RegionOptions::default(),
            ),
            (
                DockSide::Center,
                DockNode::Tabs(vec![PanelId::new("center").unwrap()]),
                RegionOptions::default(),
            ),
        ])
        .unwrap();
    assert_eq!(serde_json::to_value(&layout).unwrap(), canonical);
}

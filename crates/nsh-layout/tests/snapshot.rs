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
    assert_eq!(serde_json::to_value(&layout).unwrap(), saved());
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
        ("/version", json!(2)),
        ("/panels/1/0", json!("docs")),
        ("/panels/1/0", json!("")),
        ("/panels/1/1/minimized/floating/width", json!(0)),
    ] {
        let mut value = saved();
        *value.pointer_mut(path).unwrap() = invalid;
        assert!(serde_json::from_value::<Layout>(value).is_err());
    }
}

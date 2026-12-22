//! Behavioral coverage for the renderer-independent desktop bridge.

use desktop_engine::Desk;
use serde_json::{Value, json};

fn snapshot(desk: &Desk) -> Value {
    serde_json::from_str(&desk.snapshot()).unwrap()
}

#[test]
fn empty_snapshot_has_exact_shape() {
    assert_eq!(
        snapshot(&Desk::new()),
        json!({
            "active": null, "panels": [], "windows": [],
            "maximized": null, "focus": null, "regions": [],
            "canUndo": false, "canRedo": false,
            "selected": {"left": null, "right": null, "bottom": null, "center": null}
        })
    );
}

#[test]
fn sessions_survive_host_changes_and_reopening() {
    let mut desk = Desk::new();
    desk.open("editor", 10, 20, 300, 200);
    desk.edit("editor", "Draft 日本語 🦀");
    for side in ["left", "right", "bottom", "center"] {
        desk.dock("editor", side);
        let state = snapshot(&desk);
        assert_eq!(state["panels"][0]["side"], side);
        assert_eq!(state["panels"][0]["rect"], Value::Null);
        assert_eq!(state["selected"][side], "editor");
        assert_eq!(state["windows"], json!([]));
        assert_eq!(desk.text("editor"), "Draft 日本語 🦀");
    }
    desk.place("editor", 30, 40, 400, 250);
    desk.minimize("editor");
    assert_eq!(snapshot(&desk)["active"], Value::Null);
    assert_eq!(snapshot(&desk)["windows"], json!([]));
    assert_eq!(
        snapshot(&desk)["panels"][0]["rect"],
        json!([30, 40, 400, 250])
    );
    desk.activate("editor");
    assert_eq!(snapshot(&desk)["active"], Value::Null);
    desk.restore("editor");
    assert_eq!(snapshot(&desk)["active"], "editor");
    desk.minimize("editor");
    // Existing open ignores new geometry, even when it is invalid.
    desk.open("editor", -1, -1, 0, 0);
    assert_eq!(snapshot(&desk)["panels"][0]["minimized"], false);
    assert_eq!(
        snapshot(&desk)["panels"][0]["rect"],
        json!([30, 40, 400, 250])
    );
    assert_eq!(desk.text("editor"), "Draft 日本語 🦀");
    desk.close("editor");
    assert_eq!(desk.text("editor"), "");
    desk.open("editor", 0, 0, 1, 1);
    assert_eq!(desk.text("editor"), "");
}

#[test]
fn activation_changes_paint_order_not_global_order() {
    let mut desk = Desk::new();
    for id in ["z", "a", "m"] {
        desk.open(id, 0, 0, 20, 20);
    }
    desk.activate("z");
    let state = snapshot(&desk);
    assert_eq!(state["windows"], json!(["a", "m", "z"]));
    let ids: Vec<_> = state["panels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|panel| panel["id"].clone())
        .collect();
    assert_eq!(ids, vec![json!("z"), json!("a"), json!("m")]);
    desk.dock("z", "left");
    desk.dock("a", "left");
    assert_eq!(snapshot(&desk)["selected"]["left"], "a");
    desk.activate("z");
    assert_eq!(snapshot(&desk)["selected"]["left"], "z");
    desk.minimize("z");
    assert_eq!(snapshot(&desk)["selected"]["left"], "a");
    desk.open("a", 0, 0, 1, 1);
    assert_eq!(snapshot(&desk)["active"], "a");
}

#[test]
fn geometry_uses_fixed_start_and_viewport_constraints() {
    let mut desk = Desk::new();
    desk.open("window", 10, 10, 30, 20);
    desk.drag("window", 10, 10, 30, 20, 100, 100, 80, 60);
    assert_eq!(
        snapshot(&desk)["panels"][0]["rect"],
        json!([50, 40, 30, 20])
    );
    desk.drag("window", 10, 10, 30, 20, 5, 7, 80, 60);
    assert_eq!(
        snapshot(&desk)["panels"][0]["rect"],
        json!([15, 17, 30, 20])
    );
    desk.drag("window", -50, -50, 30, 20, 55, 55, 80, 60);
    assert_eq!(snapshot(&desk)["panels"][0]["rect"], json!([5, 5, 30, 20]));
    desk.resize("window", 10, 10, 30, 20, 100, 100, 15, 12, 80, 60);
    assert_eq!(
        snapshot(&desk)["panels"][0]["rect"],
        json!([10, 10, 70, 50])
    );
    desk.resize("window", 10, 10, 30, 20, -100, -100, 15, 12, 80, 60);
    assert_eq!(
        snapshot(&desk)["panels"][0]["rect"],
        json!([10, 10, 15, 12])
    );
    desk.resize(
        "window",
        i32::MAX,
        i32::MIN,
        u32::MAX,
        u32::MAX,
        i32::MAX,
        i32::MIN,
        u32::MAX,
        u32::MAX,
        1,
        1,
    );
    assert_eq!(snapshot(&desk)["panels"][0]["rect"], json!([0, 0, 1, 1]));
    desk.drag(
        "window",
        i32::MIN,
        i32::MAX,
        u32::MAX,
        u32::MAX,
        i32::MIN,
        i32::MAX,
        1,
        1,
    );
    assert_eq!(snapshot(&desk)["panels"][0]["rect"], json!([0, 0, 1, 1]));
}

#[test]
fn invalid_actions_are_noops() {
    let mut desk = Desk::new();
    desk.open("valid", 1, 2, 3, 4);
    let before = desk.snapshot();
    for id in ["", " spaced ", "line\nbreak", "unknown"] {
        desk.close(id);
        desk.activate(id);
        desk.minimize(id);
        desk.restore(id);
        desk.dock(id, "left");
        desk.place(id, 0, 0, 10, 10);
        desk.drag(id, 0, 0, 10, 10, 2, 2, 100, 100);
        desk.resize(id, 0, 0, 10, 10, 2, 2, 1, 1, 100, 100);
        desk.edit(id, "ignored");
        assert_eq!(desk.text(id), "");
    }
    desk.open("", 0, 0, 1, 1);
    desk.open("zero", 0, 0, 0, 1);
    desk.dock("valid", "top");
    desk.place("valid", 0, 0, 1, 0);
    desk.drag("valid", 0, 0, 1, 1, 2, 2, 0, 100);
    desk.resize("valid", 0, 0, 0, 1, 2, 2, 1, 1, 100, 100);
    assert_eq!(desk.snapshot(), before);
}

#[test]
fn save_load_preserves_sessions_and_rejects_invalid_layout_atomically() {
    let mut desk = Desk::new();
    desk.open("a", 1, 2, 30, 40);
    desk.open("b", 5, 6, 70, 80);
    desk.dock("a", "right");
    desk.minimize("b");
    desk.edit("a", "not in layout");
    let saved = desk.save();
    let expected = desk.snapshot();
    assert!(!saved.contains("not in layout"));
    desk.place("a", 0, 0, 10, 10);
    desk.restore("b");
    assert!(desk.load(&saved));
    assert_eq!(desk.snapshot(), expected);
    assert_eq!(desk.text("a"), "not in layout");
    let original: Value = serde_json::from_str(&saved).unwrap();
    let mut rejected = vec!["not JSON".to_owned(), "{}".to_owned()];
    for mutation in 0..7 {
        let mut value = original.clone();
        match mutation {
            0 => value["version"] = json!(999),
            1 => {
                value["panels"].as_array_mut().unwrap().pop();
            }
            2 => value["panels"][0][0] = json!("missing"),
            3 => {
                let first = value["panels"][0].clone();
                value["panels"].as_array_mut().unwrap().push(first);
            }
            4 => value["activation"] = json!([]),
            5 => value["activation"] = json!(["a", "a"]),
            6 => value["panels"][1][1]["minimized"]["floating"]["width"] = json!(0),
            _ => unreachable!(),
        }
        rejected.push(value.to_string());
    }
    for invalid in rejected {
        assert!(!desk.load(&invalid), "accepted {invalid}");
        assert_eq!(desk.snapshot(), expected);
        assert_eq!(desk.text("a"), "not in layout");
    }
    desk.close("b");
    let before = desk.snapshot();
    assert!(!desk.load(&saved));
    assert_eq!(desk.snapshot(), before);
}

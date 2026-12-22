//! Real NSH engine and base controls. No OS window, screenshot or IME is assumed.
#![cfg(all(feature = "nsh", not(target_arch = "wasm32")))]
mod support;

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root, Size};
use nsh_testing::Headless;

#[component]
fn Host() -> impl IntoElement {
    support::fixture()
}

fn start(width: f32) -> Headless {
    Headless::start(EngineConfig {
        viewport: Size::new(px(width), px(720.0)),
        ..EngineConfig::new(Root::of::<Host>())
    })
    .unwrap()
}

fn round_trip(width: f32) -> Result<(), String> {
    let mut app = start(width);
    app.wait_for("id:in-dock >> id:draft")?;
    app.type_text("id:draft", "worker")?;
    app.press("Float")?;
    app.wait_for("id:in-float >> id:draft")?;
    assert_eq!(app.screen().count("id:draft")?, 1);
    assert_eq!(app.screen().input_text("id:draft")?, Some("worker"));
    app.type_text("id:draft", "-01")?;
    app.press("Minimize")?;
    app.wait_for("Minimized notes")?;
    assert_eq!(app.screen().count("id:draft")?, 0);
    app.press("Restore")?;
    app.wait_for("id:in-float >> id:draft")?;
    assert_eq!(app.screen().input_text("id:draft")?, Some("worker-01"));
    app.press("Dock")?;
    app.wait_for("id:in-dock >> id:draft")?;
    assert_eq!(app.screen().count("id:draft")?, 1);
    assert_eq!(app.screen().input_text("id:draft")?, Some("worker-01"));
    Ok(())
}

#[test]
fn desktop_draft_survives_host_changes() -> Result<(), String> {
    round_trip(1024.0)
}

#[test]
fn compact_draft_survives_host_changes() -> Result<(), String> {
    round_trip(390.0)
}

#[test]
fn selecting_native_tabs_updates_the_workspace() -> Result<(), String> {
    let mut app = start(1024.0);
    app.wait_for("Active notes")?;
    app.type_text("id:draft", "draft-42")?;
    app.press("id:tab-files")?;
    app.wait_for("Active files")?;
    app.press("id:tab-notes")?;
    app.wait_for("Active notes")?;
    assert_eq!(app.screen().input_text("id:draft")?, Some("draft-42"));
    Ok(())
}

#[test]
fn moving_the_frame_and_restoring_it_keeps_its_bounds_and_text() -> Result<(), String> {
    let mut app = start(1024.0);
    app.wait_for("id:in-dock >> id:draft")?;
    app.press("Float")?;
    app.wait_for("id:in-float >> id:draft")?;
    app.type_text("id:draft", "flight notes")?;
    let before = app.screen().layout("id:draft")?.unwrap().bounds;
    app.drag(
        "id:move-notes",
        nsh_core::geometry::point(px(100.0), px(60.0)),
        Default::default(),
    )?;
    let after = app.screen().layout("id:draft")?.unwrap().bounds;
    assert!(after.origin.x > before.origin.x && after.origin.y > before.origin.y);
    assert_eq!(before.size, after.size);
    app.press("Minimize")?;
    app.wait_for("Minimized notes")?;
    app.press("Restore")?;
    app.wait_for("id:in-float >> id:draft")?;
    assert_eq!(app.screen().layout("id:draft")?.unwrap().bounds, after);
    assert_eq!(app.screen().input_text("id:draft")?, Some("flight notes"));
    Ok(())
}

#[test]
fn raising_and_moving_one_of_two_windows_keeps_both_views_mounted() -> Result<(), String> {
    let mut app = start(1024.0);
    app.wait_for("id:in-dock >> id:draft")?;
    app.press("Float")?;
    app.wait_for("id:in-float >> id:draft")?;
    app.type_text("id:draft", "keep both")?;
    let draft = app.screen().id("id:draft")?;
    app.press("Float files")?;
    app.wait_for("id:floating-files")?;
    app.wait_for("Active files")?;
    assert_eq!(app.screen().count("role:tab")?, 0);
    let files = app.screen().id("id:floating-files")?;
    let files_bounds = app.screen().layout("id:floating-files")?.unwrap().bounds;
    app.press("Raise notes")?;
    app.wait_for("Active notes")?;
    let before = app.screen().layout("id:draft")?.unwrap().bounds;
    app.drag(
        "id:move-notes",
        nsh_core::geometry::point(px(60.0), px(60.0)),
        Default::default(),
    )?;
    let after = app.screen().layout("id:draft")?.unwrap().bounds;
    assert!(after.origin.x > before.origin.x && after.origin.x < files_bounds.origin.x);
    assert_eq!(
        app.screen().layout("id:floating-files")?.unwrap().bounds,
        files_bounds
    );
    assert_eq!(app.screen().id("id:floating-files")?, files);
    assert_eq!(app.screen().id("id:draft")?, draft);
    assert_eq!(app.screen().input_text("id:draft")?, Some("keep both"));
    app.press("Dock")?;
    app.wait_for("id:in-dock >> id:draft")?;
    assert_eq!(app.screen().input_text("id:draft")?, Some("keep both"));
    assert_eq!(app.screen().id("id:floating-files")?, files);
    Ok(())
}

#[test]
fn zooming_a_split_reuses_one_session_and_restores_both_leaves() -> Result<(), String> {
    let mut app = start(1100.0);
    app.wait_for("id:in-dock >> id:draft")?;
    app.type_text("id:draft", "split")?;
    app.press("Split")?;
    app.wait_for("Float files")?;
    app.wait_for("id:in-dock >> id:draft")?;
    app.press("Zoom")?;
    app.wait_for("id:in-zoom >> id:draft")?;
    assert_eq!(app.screen().count("id:draft")?, 1);
    assert_eq!(app.screen().count("Float files")?, 0);
    app.type_text("id:draft", "-zoom")?;
    app.press("Unzoom")?;
    app.wait_for("Float files")?;
    app.wait_for("id:in-dock >> id:draft")?;
    assert_eq!(app.screen().count("id:draft")?, 1);
    assert_eq!(app.screen().input_text("id:draft")?, Some("split-zoom"));
    Ok(())
}

//! Renderer-independent WebAssembly bindings shared by the ESM adapter and offline desktop.

mod commands;
mod projection;

use nsh_workspace::{
    DockSide, Layout, LayoutError, PanelId, Placement, Rect, Workspace, dock, float,
};
use serde_json::json;
use wasm_bindgen::prelude::*;

/// Owns panel text sessions and their shared arrangement.
#[wasm_bindgen]
#[derive(Default)]
pub struct Desk {
    workspace: Workspace<String>,
}

#[wasm_bindgen]
impl Desk {
    /// Creates an empty desktop.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens an empty session, or restores and activates an existing session.
    /// Invalid IDs and zero dimensions for new panels are ignored.
    pub fn open(&mut self, id: &str, x: i32, y: i32, w: u32, h: u32) {
        let Ok(id) = PanelId::new(id) else { return };
        if self.workspace.session(&id).is_some() {
            if self.workspace.restore(&id).is_ok() {
                // Restore is a no-op for a visible panel; explicitly raise it too.
                let _ = self.workspace.activate(&id);
            }
        } else if let Ok(bounds) = Rect::new(x, y, w, h) {
            // Membership was checked above, so this cannot replace a live session.
            let _ = self
                .workspace
                .open(id, String::new(), Placement::Floating(bounds));
        }
    }

    /// Closes a session. Unknown or invalid IDs are ignored.
    pub fn close(&mut self, id: &str) {
        if let Ok(id) = PanelId::new(id) {
            self.workspace.close(&id);
        }
    }

    /// Activates a visible panel without restoring a minimized panel.
    pub fn activate(&mut self, id: &str) {
        self.change(id, Workspace::activate);
    }

    /// Hides a panel while preserving its session and placement.
    pub fn minimize(&mut self, id: &str) {
        self.change(id, Workspace::minimize);
    }

    /// Restores a minimized panel at its remembered placement.
    pub fn restore(&mut self, id: &str) {
        self.change(id, Workspace::restore);
    }

    /// Docks and activates a panel at left, right, bottom or center.
    /// Other side strings are ignored.
    pub fn dock(&mut self, id: &str, side: &str) {
        let Some(side) = commands::dock_side(side) else {
            return;
        };
        self.change(id, |workspace, id| workspace.dock(id, side));
    }

    /// Floats, restores and activates a panel at the supplied bounds.
    /// Zero dimensions are ignored; coordinates are surface-local.
    pub fn place(&mut self, id: &str, x: i32, y: i32, w: u32, h: u32) {
        if let Ok(bounds) = Rect::new(x, y, w, h) {
            self.change(id, |workspace, id| workspace.float(id, bounds));
        }
    }

    /// Moves from the gesture's fixed starting rectangle by cumulative deltas.
    /// Fits the result into a viewport with origin zero; zero extents are ignored.
    #[expect(
        clippy::too_many_arguments,
        reason = "The prescribed JavaScript bridge uses scalar gesture arguments"
    )]
    pub fn drag(
        &mut self,
        id: &str,
        x: i32,
        y: i32,
        w: u32,
        h: u32,
        dx: i32,
        dy: i32,
        vw: u32,
        vh: u32,
    ) {
        let (Ok(start), Ok(viewport)) = (Rect::new(x, y, w, h), Rect::new(0, 0, vw, vh)) else {
            return;
        };
        // Pass the original start to preserve cumulative motion at clamped edges.
        let bounds = float::fit(float::drag(start, dx, dy, viewport), viewport);
        self.change(id, |workspace, id| workspace.float(id, bounds));
    }

    /// Resizes right and bottom edges from a fixed starting rectangle.
    /// Minimum dimensions are bounded by the zero-origin viewport.
    #[expect(
        clippy::too_many_arguments,
        reason = "The prescribed JavaScript bridge uses scalar gesture arguments"
    )]
    pub fn resize(
        &mut self,
        id: &str,
        x: i32,
        y: i32,
        w: u32,
        h: u32,
        dx: i32,
        dy: i32,
        min_w: u32,
        min_h: u32,
        vw: u32,
        vh: u32,
    ) {
        let (Ok(start), Ok(viewport)) = (Rect::new(x, y, w, h), Rect::new(0, 0, vw, vh)) else {
            return;
        };
        let bounds = float::resize(start, (dx, dy), (min_w, min_h), viewport);
        self.change(id, |workspace, id| workspace.float(id, bounds));
    }

    /// Returns the session text, or an empty string for an unknown or invalid ID.
    pub fn text(&self, id: &str) -> String {
        self.workspace
            .sessions()
            .lookup(id)
            .map_or_else(String::new, |(_, text)| text.clone())
    }

    /// Replaces session text without changing placement or activation.
    pub fn edit(&mut self, id: &str, text: &str) {
        if let Ok(id) = PanelId::new(id)
            && let Some(session) = self.workspace.session_mut(&id)
        {
            text.clone_into(session);
        }
    }

    /// Returns a JSON string with global panel order, paint order and dock selection.
    pub fn snapshot(&self) -> String {
        let layout = self.workspace.layout();
        let panels: Vec<_> = layout
            .iter()
            .map(|(id, state)| {
                let (side, rect) = match state.placement() {
                    Placement::Docked(side) => (Some(side), None),
                    Placement::Floating(rect) => (
                        None,
                        Some((rect.x(), rect.y(), rect.width(), rect.height())),
                    ),
                };
                json!({"id": id, "minimized": state.is_minimized(), "side": side, "rect": rect,
                "lastRect": layout.last_floating(id).map(projection::bounds),
                "maximized": layout.is_maximized(id), "topmost": layout.is_always_on_top(id)})
            })
            .collect();
        let windows: Vec<_> = self
            .workspace
            .windows()
            .map(|(id, _)| id.as_str())
            .collect();
        let selected = |side| dock::selected(layout, side).map(PanelId::as_str);
        json!({
            "active": layout.active().map(PanelId::as_str),
            "maximized": layout.maximized(),
            "focus": self.workspace.focus_target().and_then(|target| target.child),
            "canUndo": self.workspace.can_undo(), "canRedo": self.workspace.can_redo(),
            "regions": projection::regions(layout),
            "panels": panels,
            "windows": windows,
            "selected": {
                "left": selected(DockSide::Left),
                "right": selected(DockSide::Right),
                "bottom": selected(DockSide::Bottom),
                "center": selected(DockSide::Center)
            }
        })
        .to_string()
    }

    /// Serializes only the versioned layout, never session text.
    pub fn save(&self) -> String {
        // Layout contains only strings and integers, whose JSON serialization cannot fail.
        serde_json::to_string(self.workspace.layout()).expect("layout is JSON-serializable")
    }

    /// Atomically loads a valid layout with exactly the current live session IDs.
    /// Returns false without mutation on malformed or incompatible input.
    pub fn load(&mut self, text: &str) -> bool {
        let Ok(layout) = serde_json::from_str::<Layout>(text) else {
            return false;
        };
        self.workspace.restore_layout(layout).is_ok()
    }
}

impl Desk {
    fn change(
        &mut self,
        id: &str,
        action: impl FnOnce(&mut Workspace<String>, &PanelId) -> Result<(), LayoutError>,
    ) -> bool {
        PanelId::new(id).is_ok_and(|id| action(&mut self.workspace, &id).is_ok())
    }
}

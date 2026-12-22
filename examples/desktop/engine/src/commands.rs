//! Scalars cross the WASM boundary. All transitions and validation live in Rust.
use crate::Desk;
use nsh_workspace::{
    Axis, CloseIntent, ClosePolicy, Direction, DockSide, Layout, PanelAction, PanelId, PanelPolicy,
    Rect, RegionOptions, RestoreMode, Workspace,
    float::{self, Arrangement, ResizeEdge, SnapTarget},
};
use serde_json::json;
use wasm_bindgen::prelude::*;

pub(super) fn dock_side(side: &str) -> Option<DockSide> {
    match side {
        "left" => Some(DockSide::Left),
        "right" => Some(DockSide::Right),
        "bottom" => Some(DockSide::Bottom),
        "center" => Some(DockSide::Center),
        _ => None,
    }
}

fn direction(reverse: bool) -> Direction {
    if reverse {
        Direction::Previous
    } else {
        Direction::Next
    }
}

#[wasm_bindgen]
impl Desk {
    /// Splits after a docked target along a horizontal or vertical axis.
    pub fn split(&mut self, id: &str, target: &str, axis: &str) -> bool {
        let axis = match axis {
            "horizontal" => Axis::Horizontal,
            "vertical" => Axis::Vertical,
            _ => return false,
        };
        let Ok(target) = PanelId::new(target) else {
            return false;
        };
        self.change(id, |w, id| w.split(id, &target, axis))
    }

    /// Updates split sizes from a JSON child-index path and a JSON list of points or null.
    pub fn set_split_sizes(&mut self, side: &str, path: &str, sizes: &str) -> bool {
        let (Some(side), Ok(path), Ok(sizes)) = (
            dock_side(side),
            serde_json::from_str::<Vec<usize>>(path),
            serde_json::from_str::<Vec<Option<u32>>>(sizes),
        ) else {
            return false;
        };
        self.workspace.set_split_sizes(side, &path, sizes).is_ok()
    }

    /// Updates edge region metadata as one undoable operation.
    pub fn set_region(&mut self, side: &str, size: u32, open: bool, collapsible: bool) -> bool {
        dock_side(side).is_some_and(|side| {
            self.workspace
                .set_region(
                    side,
                    RegionOptions {
                        size,
                        open,
                        collapsible,
                    },
                )
                .is_ok()
        })
    }

    /// Joins a docked target's current group, collapsing any vacated split.
    pub fn join(&mut self, id: &str, target: &str) -> bool {
        let Ok(target) = PanelId::new(target) else {
            return false;
        };
        self.change(id, |w, id| w.join(id, &target))
    }

    /// Reorders a tab within a group. Omit the target to move to the end.
    pub fn reorder(&mut self, id: &str, before: Option<String>) -> bool {
        let (Ok(id), Ok(before)) = (PanelId::new(id), before.map(PanelId::new).transpose()) else {
            return false;
        };
        self.workspace.reorder(&id, before.as_ref()).is_ok()
    }

    /// Fills the surface until another panel is activated, preserving the original slot.
    pub fn maximize(&mut self, id: &str) -> bool {
        self.change(id, Workspace::maximize)
    }

    /// Leaves zoom without converting docked panels to floating ones.
    pub fn unmaximize(&mut self, id: &str) -> bool {
        self.change(id, Workspace::unmaximize)
    }

    /// Moves a floating frame into or out of the topmost layer.
    pub fn pin(&mut self, id: &str, enabled: bool) -> bool {
        self.change(id, |w, id| w.set_always_on_top(id, enabled))
    }

    /// Fits remembered and live rectangles without changing activation or visibility.
    pub fn refit(&mut self, width: u32, height: u32) -> bool {
        let Ok(viewport) = Rect::new(0, 0, width, height) else {
            return false;
        };
        self.workspace.refit(viewport);
        true
    }

    /// Arranges visible panels in one operation. Supports cascade, tile, columns and rows.
    pub fn arrange(&mut self, mode: &str, width: u32, height: u32) -> bool {
        let Ok(viewport) = Rect::new(0, 0, width, height) else {
            return false;
        };
        let mode = match mode {
            "cascade" => Arrangement::Cascade,
            "tile" => Arrangement::Tile,
            "columns" => Arrangement::Columns,
            "rows" => Arrangement::Rows,
            _ => return false,
        };
        self.workspace.arrange(mode, viewport).is_ok()
    }

    /// Returns a JSON snap preview or `null` for a miss. No panel is moved.
    pub fn snap_preview(&self, x: i32, y: i32, width: u32, height: u32, threshold: u32) -> String {
        let Ok(viewport) = Rect::new(0, 0, width, height) else {
            return "null".into();
        };
        let Some(target) = float::snap((x, y), viewport, threshold) else {
            return "null".into();
        };
        let name = match target {
            SnapTarget::Left => "left",
            SnapTarget::Right => "right",
            SnapTarget::Bottom => "bottom",
            SnapTarget::Maximize => "maximize",
        };
        json!({"target":name,"rect":crate::projection::bounds(target.preview(viewport))})
            .to_string()
    }

    /// Resizes from a fixed start using one compass edge and cumulative deltas.
    #[expect(
        clippy::too_many_arguments,
        reason = "The scalar JS interface avoids allocations during pointer moves"
    )]
    pub fn resize_edge(
        &mut self,
        id: &str,
        edge: &str,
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
    ) -> bool {
        let (Ok(start), Ok(viewport)) = (Rect::new(x, y, w, h), Rect::new(0, 0, vw, vh)) else {
            return false;
        };
        let edge = match edge {
            "n" => ResizeEdge::North,
            "ne" => ResizeEdge::NorthEast,
            "e" => ResizeEdge::East,
            "se" => ResizeEdge::SouthEast,
            "s" => ResizeEdge::South,
            "sw" => ResizeEdge::SouthWest,
            "w" => ResizeEdge::West,
            "nw" => ResizeEdge::NorthWest,
            _ => return false,
        };
        let bounds = float::resize_from(start, edge, (dx, dy), (min_w, min_h), viewport);
        self.change(id, |w, id| w.float(id, bounds))
    }

    /// Groups all minimizations into a single undo step.
    pub fn minimize_all(&mut self) -> bool {
        self.workspace.minimize_all().is_ok()
    }
    /// Traverses a frozen most-recent-first list of visible panels.
    pub fn cycle(&mut self, reverse: bool) -> bool {
        self.workspace.cycle(direction(reverse)).is_some()
    }
    /// Releases the switcher when its modifier is released.
    pub fn end_cycle(&mut self) {
        self.workspace.end_cycle();
    }
    /// Cycles inside the active tab group only.
    pub fn cycle_tab(&mut self, reverse: bool) -> bool {
        self.workspace.cycle_tab(direction(reverse)).is_some()
    }
    /// Remembers an application control name outside persisted layouts.
    pub fn remember_focus(&mut self, id: &str, child: Option<String>) -> bool {
        self.change(id, |w, id| w.remember_focus(id, child.as_deref()))
    }
    /// Begins a live preview batch. Nested batches are rejected.
    pub fn begin_edit(&mut self) -> bool {
        self.workspace.begin_edit()
    }
    /// Commits the previews as a single step.
    pub fn commit_edit(&mut self) -> bool {
        self.workspace.commit_edit()
    }
    /// Restores the starting layout without discarding any text edits.
    pub fn cancel_edit(&mut self) -> bool {
        self.workspace.cancel_edit()
    }
    /// Restores the previous layout if available.
    pub fn undo(&mut self) -> bool {
        self.workspace.undo()
    }
    /// Reapplies an undone layout if available.
    pub fn redo(&mut self) -> bool {
        self.workspace.redo()
    }
    /// Reconciles stale IDs with the live application. Invalid snapshots remain errors.
    pub fn merge(&mut self, saved: &str) -> bool {
        self.reconcile(saved).is_some()
    }
    /// Returns a JSON report with ignored and added IDs, or undefined on failure.
    pub fn reconcile(&mut self, saved: &str) -> Option<String> {
        let layout = serde_json::from_str::<Layout>(saved).ok()?;
        let report = self
            .workspace
            .restore_with(layout, RestoreMode::BestEffort)
            .ok()?;
        Some(json!({"ignored":report.ignored,"added":report.added}).to_string())
    }
    /// Stores a layout under a name for the lifetime of this engine.
    pub fn save_preset(&mut self, name: &str) {
        self.workspace.save_preset(name);
    }
    /// Recalls a named layout without resurrecting closed sessions.
    pub fn load_preset(&mut self, name: &str) -> bool {
        self.workspace
            .load_preset(name, RestoreMode::BestEffort)
            .is_ok()
    }
    /// Sets live policy from a close mode and a JSON list of restricted operations.
    pub fn set_policy(&mut self, id: &str, close: &str, denied: &str) -> bool {
        let close = match close {
            "allow" => ClosePolicy::Allow,
            "deny" => ClosePolicy::Deny,
            "confirm" => ClosePolicy::Confirm,
            _ => return false,
        };
        let Ok(actions) = serde_json::from_str::<Vec<String>>(denied) else {
            return false;
        };
        let mut policy = PanelPolicy::default().with_close(close);
        for action in actions {
            policy = policy.deny(match action.as_str() {
                "move" => PanelAction::Move,
                "resize" => PanelAction::Resize,
                "dock" => PanelAction::Dock,
                "float" => PanelAction::Float,
                "maximize" => PanelAction::Maximize,
                "minimize" => PanelAction::Minimize,
                "pin" => PanelAction::Pin,
                _ => return false,
            });
        }
        self.change(id, |w, id| w.set_policy(id, policy))
    }
    /// Releases a session after application confirmation. A denied close still fails.
    pub fn confirm_close(&mut self, id: &str) -> bool {
        PanelId::new(id).is_ok_and(|id| {
            self.workspace
                .try_close(&id, CloseIntent::Confirmed)
                .is_ok()
        })
    }
}

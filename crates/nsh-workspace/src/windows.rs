//! Surface commands independent of any particular window manager or renderer.
use crate::{
    DockSide, Layout, LayoutError, PanelId, Placement, Rect, Workspace,
    float::{self, Arrangement, SnapTarget},
};

impl<T> Workspace<T> {
    /// Floats or raises a panel. A missing key or restricted move fails atomically.
    pub fn float(&mut self, id: &PanelId, bounds: Rect) -> Result<(), LayoutError> {
        // Drag previews are frequent. A batch already owns the rollback checkpoint.
        if self.policies.is_empty() && self.history_in_progress() {
            float::float(&mut self.layout, id, bounds)?;
            self.focus.end_cycle();
            return Ok(());
        }
        self.edit(|layout| float::float(layout, id, bounds))
    }

    /// Floats at the remembered bounds or `fallback` if never floated. Subject to move policy.
    pub fn detach(&mut self, id: &PanelId, fallback: Rect) -> Result<(), LayoutError> {
        self.float(id, self.layout.last_floating(id).unwrap_or(fallback))
    }

    /// Zooms a visible panel without moving it. Fails for missing, hidden or protected panels.
    pub fn maximize(&mut self, id: &PanelId) -> Result<(), LayoutError> {
        self.edit(|layout| layout.maximize(id))
    }

    /// Leaves zoom, preserving the original placement. Fails for missing keys.
    pub fn unmaximize(&mut self, id: &PanelId) -> Result<(), LayoutError> {
        self.edit(|layout| layout.unmaximize(id))
    }

    /// Changes the paint layer. Only registered floating panels that allow pinning qualify.
    pub fn set_always_on_top(&mut self, id: &PanelId, enabled: bool) -> Result<(), LayoutError> {
        self.edit(|layout| layout.set_always_on_top(id, enabled))
    }

    /// Commits an accepted snap preview through the normal dock and zoom policies.
    pub fn snap(&mut self, id: &PanelId, target: SnapTarget) -> Result<(), LayoutError> {
        match target {
            SnapTarget::Left => self.dock(id, DockSide::Left),
            SnapTarget::Right => self.dock(id, DockSide::Right),
            SnapTarget::Bottom => self.dock(id, DockSide::Bottom),
            SnapTarget::Maximize => self.maximize(id),
        }
    }

    /// Hides all visible panels as one undo step. One denial aborts the entire edit.
    pub fn minimize_all(&mut self) -> Result<(), LayoutError> {
        self.edit(|layout| {
            while let Some(id) = layout.active().cloned() {
                layout.minimize(&id)?;
            }
            Ok(())
        })
    }

    /// Arranges all visible panels, including dock tabs, as floating frames in one
    /// edit. Preserves activation order, leaves minimized panels alone, and fails
    /// without changes if any of the resulting moves are restricted.
    pub fn arrange(&mut self, mode: Arrangement, viewport: Rect) -> Result<(), LayoutError> {
        self.edit(|layout| {
            let keys: Vec<_> = layout.visible().map(|(id, _)| id.clone()).collect();
            let bounds = float::arrange(keys.len(), mode, viewport);
            for (id, rect) in keys.iter().zip(bounds) {
                layout.place(id, Placement::Floating(rect))?;
            }
            Ok(())
        })
    }

    /// Fits all live, hidden and remembered bounds to a changed surface, including
    /// undo checkpoints. This host constraint is independent of user move/resize
    /// permissions, never raises a panel, and does not consume an undo step.
    pub fn refit(&mut self, viewport: Rect) {
        let fit =
            |layout: &mut Layout| layout.map_floating_bounds(|rect| float::fit(rect, viewport));
        fit(&mut self.layout);
        self.history.for_each_mut(fit);
    }
}

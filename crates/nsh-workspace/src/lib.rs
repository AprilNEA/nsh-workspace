#![doc = include_str!("../README.md")]

mod focus;
mod history;
mod policy;
mod restore;
#[cfg(feature = "nsh")]
mod surface;
mod windows;

pub use focus::{Direction, FocusTarget};
pub use nsh_dock as dock;
pub use nsh_float as float;
pub use nsh_layout::{
    Axis, DockNode, DockSide, InvalidPanelId, InvalidSize, Layout, LayoutError, PanelId,
    PanelState, Placement, Rect, RegionOptions,
};
pub use nsh_panel::{ClosePolicy, PanelAction, PanelPolicy, Panels};
pub use policy::{CloseError, CloseIntent};
pub use restore::{RestoreError, RestoreMode, RestoreReport};
#[cfg(feature = "nsh")]
pub use surface::{dock_area, floating_panels, maximized_panel};

use std::collections::BTreeMap;

/// Live panel sessions and their single shared layout.
///
/// `T` is an application value, such as an enum of editor and inspector sessions.
/// In reactive apps, keep expensive state in long-lived handles. Moving a panel
/// never clones its session. The workspace is not itself a persistence format.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Workspace<T> {
    sessions: Panels<T>,
    layout: Layout,
    policies: BTreeMap<PanelId, PanelPolicy>,
    history: history::History,
    presets: BTreeMap<String, Layout>,
    focus: focus::Focus,
}

impl<T> Default for Workspace<T> {
    fn default() -> Self {
        Self {
            sessions: Panels::new(),
            layout: Layout::new(),
            policies: BTreeMap::new(),
            history: history::History::default(),
            presets: BTreeMap::new(),
            focus: focus::Focus::default(),
        }
    }
}

impl<T> Workspace<T> {
    /// An empty workspace with room for 32 layout edits.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a session, activates the panel and starts a fresh history epoch.
    ///
    /// # Errors
    /// Returns the unused session on duplicate ID. The existing panel is untouched.
    pub fn open(&mut self, id: PanelId, session: T, placement: Placement) -> Result<(), T> {
        self.sessions.open(id.clone(), session)?;
        // Membership is private and changed only by open, close, or a checked restore.
        self.layout
            .insert(id, placement)
            .expect("new session has no previous placement");
        self.reset_edits();
        Ok(())
    }

    /// Requests an immediate close. Returns `None` if missing, denied or awaiting
    /// confirmation. Use [`Self::try_close`] for a typed outcome.
    pub fn close(&mut self, id: &PanelId) -> Option<T> {
        self.try_close(id, CloseIntent::Request).ok()
    }

    /// Read-only access to all sessions, including minimized ones.
    pub fn sessions(&self) -> &Panels<T> {
        &self.sessions
    }

    /// Gets a session without changing activation.
    pub fn session(&self, id: &PanelId) -> Option<&T> {
        self.sessions.get(id)
    }

    /// Edits application state without changing layout.
    pub fn session_mut(&mut self, id: &PanelId) -> Option<&mut T> {
        self.sessions.get_mut(id)
    }

    /// The current layout. Clone or serialize this value, not the live sessions.
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Docks, restores and selects a panel. Unknown or restricted moves fail atomically.
    pub fn dock(&mut self, id: &PanelId, side: DockSide) -> Result<(), LayoutError> {
        self.edit(|layout| dock::dock(layout, id, side))
    }

    /// Moves `id` to a new leaf after `target`, or rejects an invalid or restricted edit.
    pub fn split(&mut self, id: &PanelId, target: &PanelId, axis: Axis) -> Result<(), LayoutError> {
        self.edit(|layout| layout.split(id, target, axis))
    }

    /// Joins the target tab group, or rejects an invalid or restricted edit.
    pub fn join(&mut self, id: &PanelId, target: &PanelId) -> Result<(), LayoutError> {
        self.edit(|layout| layout.join(id, target))
    }

    /// Updates edge drawer behavior and extent, rejecting invalid options.
    pub fn set_region(
        &mut self,
        side: DockSide,
        options: RegionOptions,
    ) -> Result<(), LayoutError> {
        self.edit(|layout| layout.set_region(side, options))
    }

    /// Updates a split's child extents in logical points (`None` means automatic).
    /// An empty path addresses the root. Invalid paths or sizes fail atomically.
    pub fn set_split_sizes(
        &mut self,
        side: DockSide,
        path: &[usize],
        sizes: Vec<Option<u32>>,
    ) -> Result<(), LayoutError> {
        self.edit(|layout| layout.set_split_sizes(side, path, sizes))
    }

    /// Selects a visible tab or raises a floating panel. Missing or minimized IDs fail.
    /// Focus-only changes do not consume an undo step.
    pub fn activate(&mut self, id: &PanelId) -> Result<(), LayoutError> {
        self.layout.activate(id)?;
        self.focus.end_cycle();
        Ok(())
    }

    /// Hides a panel without releasing its session, unless absent or restricted.
    pub fn minimize(&mut self, id: &PanelId) -> Result<(), LayoutError> {
        self.edit(|layout| layout.minimize(id))
    }

    /// Shows a minimized panel at its previous placement. Fails for missing keys.
    pub fn restore(&mut self, id: &PanelId) -> Result<(), LayoutError> {
        self.edit(|layout| layout.restore(id))
    }

    /// All minimized sessions in tab order, suitable for a taskbar or switcher.
    pub fn minimized(&self) -> impl DoubleEndedIterator<Item = &PanelId> {
        self.layout
            .iter()
            .filter_map(|(id, state)| state.is_minimized().then_some(id))
    }

    /// Visible windows in paint order, frontmost last, before any zoom overlay.
    pub fn windows(&self) -> impl DoubleEndedIterator<Item = (&PanelId, Rect)> {
        float::windows(&self.layout)
    }

    /// Visible tabs across a region, in stable tab order.
    pub fn tabs(&self, side: DockSide) -> impl DoubleEndedIterator<Item = &PanelId> {
        dock::tabs(&self.layout, side)
    }

    /// Reorders a visible tab within its group, without changing focus.
    ///
    /// # Errors
    /// Both IDs must be visible tabs in the same group and the move must be allowed.
    pub fn reorder(
        &mut self,
        id: &PanelId,
        before: Option<&PanelId>,
    ) -> Result<(), dock::ReorderError> {
        self.edit(|layout| dock::reorder(layout, id, before))
    }

    // Only private, membership-preserving commands may use this entry point.
    fn edit<E: From<LayoutError>>(
        &mut self,
        change: impl FnOnce(&mut Layout) -> Result<(), E>,
    ) -> Result<(), E> {
        let mut next = self.layout.clone();
        change(&mut next)?;
        self.accept(next)?;
        Ok(())
    }

    fn accept(&mut self, next: Layout) -> Result<(), LayoutError> {
        if self.layout != next {
            self.check_permissions(&next)?;
            self.focus.end_cycle();
            self.history
                .record(std::mem::replace(&mut self.layout, next));
        }
        Ok(())
    }
}

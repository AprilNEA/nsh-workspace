#![doc = include_str!("../README.md")]

#[cfg(feature = "nsh")]
mod surface;
#[cfg(feature = "nsh")]
pub use surface::{dock_area, floating_panels};

pub use nsh_dock as dock;
pub use nsh_float as float;
pub use nsh_layout::{
    DockSide, InvalidPanelId, InvalidSize, Layout, LayoutError, PanelId, PanelState, Placement,
    Rect,
};
pub use nsh_panel::Panels;

/// An incompatible snapshot. No live sessions or layout entries have changed.
#[derive(Debug, Clone, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum RestoreError {
    /// A saved ID has no live session.
    #[error("no session registered for saved panel `{0}`")]
    Unknown(PanelId),
    /// A live session would have no placement in this snapshot.
    #[error("layout omits open panel `{0}`")]
    Missing(PanelId),
}

/// Live panel sessions and their single shared layout.
///
/// `T` is an application value, such as an enum of editor and inspector sessions.
/// In reactive apps, keep expensive state in long-lived handles. Moving a panel
/// never clones its session. The workspace is not itself a persistence format.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Workspace<T> {
    sessions: Panels<T>,
    layout: Layout,
}

impl<T> Default for Workspace<T> {
    fn default() -> Self {
        Self {
            sessions: Panels::new(),
            layout: Layout::new(),
        }
    }
}

impl<T> Workspace<T> {
    /// An empty workspace.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a new session at `placement` and activates the panel.
    ///
    /// # Errors
    /// Returns the unused session on duplicate ID. The existing panel is untouched.
    pub fn open(&mut self, id: PanelId, session: T, placement: Placement) -> Result<(), T> {
        self.sessions.open(id.clone(), session)?;
        // Membership is private and changed only by open, close, or a checked restore.
        self.layout
            .insert(id, placement)
            .expect("new session has no previous placement");
        Ok(())
    }

    /// Closes the session and returns it to the caller. A view unmount is not a close.
    pub fn close(&mut self, id: &PanelId) -> Option<T> {
        self.layout.remove(id)?;
        self.sessions.close(id)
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

    /// Replaces only the arrangement. The application decides which sessions to reopen.
    ///
    /// # Errors
    /// Rejects the whole snapshot if its keys differ from the live session keys.
    pub fn restore_layout(&mut self, next: Layout) -> Result<(), RestoreError> {
        for (key, _) in next.iter() {
            if self.session(key).is_none() {
                return Err(RestoreError::Unknown(key.clone()));
            }
        }
        for key in self.sessions.ids() {
            if next.state(key).is_none() {
                return Err(RestoreError::Missing(key.clone()));
            }
        }
        self.layout = next;
        Ok(())
    }

    /// Docks, restores and selects the panel in the specified region.
    ///
    /// # Errors
    /// Returns [`LayoutError::Unknown`] for an unregistered ID.
    pub fn dock(&mut self, id: &PanelId, side: DockSide) -> Result<(), LayoutError> {
        dock::dock(&mut self.layout, id, side)
    }

    /// Floats a panel or updates its bounds, restoring and raising it as necessary.
    ///
    /// # Errors
    /// Returns [`LayoutError::Unknown`] for an unregistered ID.
    pub fn float(&mut self, id: &PanelId, bounds: Rect) -> Result<(), LayoutError> {
        float::float(&mut self.layout, id, bounds)
    }

    /// Selects a tab or raises a floating panel.
    ///
    /// # Errors
    /// Fails for missing or minimized panels. Restore a minimized panel first.
    pub fn activate(&mut self, id: &PanelId) -> Result<(), LayoutError> {
        self.layout.activate(id)
    }

    /// Hides the panel without releasing its session or previous placement.
    ///
    /// # Errors
    /// Returns [`LayoutError::Unknown`] for an unregistered ID.
    pub fn minimize(&mut self, id: &PanelId) -> Result<(), LayoutError> {
        self.layout.minimize(id)
    }

    /// Shows a minimized panel at its previous placement and activates it.
    ///
    /// # Errors
    /// Returns [`LayoutError::Unknown`] for an unregistered ID.
    pub fn restore(&mut self, id: &PanelId) -> Result<(), LayoutError> {
        self.layout.restore(id)
    }

    /// All minimized sessions in tab order, suitable for a taskbar or switcher.
    pub fn minimized(&self) -> impl DoubleEndedIterator<Item = &PanelId> {
        self.layout
            .iter()
            .filter_map(|(id, state)| state.is_minimized().then_some(id))
    }

    /// Visible windows in paint order, frontmost last.
    pub fn windows(&self) -> impl DoubleEndedIterator<Item = (&PanelId, Rect)> {
        float::windows(&self.layout)
    }

    /// Visible tabs in a region, in stable tab order.
    pub fn tabs(&self, side: DockSide) -> impl DoubleEndedIterator<Item = &PanelId> {
        dock::tabs(&self.layout, side)
    }

    /// Reorders a visible tab without changing which tab is active.
    ///
    /// # Errors
    /// Both IDs must be visible tabs in the same region.
    pub fn reorder(
        &mut self,
        id: &PanelId,
        before: Option<&PanelId>,
    ) -> Result<(), dock::ReorderError> {
        dock::reorder(&mut self.layout, id, before)
    }
}

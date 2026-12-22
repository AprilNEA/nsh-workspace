#![doc = include_str!("../README.md")]

mod docks;
mod placement;
#[cfg(feature = "serde")]
mod snapshot;
mod window;

use std::collections::{BTreeMap, btree_map::Entry};
use thiserror::Error;

pub use docks::{Axis, DockNode, MAX_DOCK_DEPTH, RegionOptions};
pub use nsh_panel::{InvalidPanelId, PanelId};
pub use placement::{DockSide, InvalidSize, PanelState, Placement, Rect};
use window::WindowState;

/// A rejected layout edit. No edit is applied on failure.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum LayoutError {
    /// A different panel already owns the key.
    #[error("panel `{0}` already exists")]
    Duplicate(PanelId),
    /// No panel with this key is registered.
    #[error("unknown panel `{0}`")]
    Unknown(PanelId),
    /// A hidden panel must be restored before activation.
    #[error("panel `{0}` is minimized")]
    Minimized(PanelId),
    /// The operation requires a docked target.
    #[error("panel `{0}` is not docked")]
    NotDocked(PanelId),
    /// The operation requires a floating panel.
    #[error("panel `{0}` is not floating")]
    NotFloating(PanelId),
    /// The panel's capabilities prohibit this action.
    #[error("panel `{0}` denies action {1}")]
    Denied(PanelId, nsh_panel::PanelAction),
    /// The proposed dock structure or dimensions are invalid.
    #[error("invalid dock tree: {0}")]
    InvalidDock(&'static str),
}

/// An in-app arrangement with independent tab and activation order.
///
/// Each key belongs to exactly one placement. The tab order includes minimized
/// panels so they return to their original slots. Activation order includes
/// only visible panels and also determines the stacking order of floating panels.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Layout {
    states: BTreeMap<PanelId, PanelState>,
    order: Vec<PanelId>,
    activation: Vec<PanelId>,
    roots: Vec<(DockSide, DockNode)>,
    regions: [RegionOptions; 4],
    windows: WindowState,
}

impl Layout {
    /// Starts with no panels and no active panel.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of registered panels, including minimized panels.
    pub fn len(&self) -> usize {
        self.order.len()
    }

    /// True only if there are no registered panels.
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// Placement and visibility for an existing panel.
    pub fn state(&self, id: &PanelId) -> Option<PanelState> {
        self.states.get(id).copied()
    }

    /// The most recently activated visible panel, or `None` if none remain.
    pub fn active(&self) -> Option<&PanelId> {
        self.activation.last()
    }

    /// Every registered panel in stable tab order, including minimized panels.
    pub fn iter(
        &self,
    ) -> impl DoubleEndedIterator<Item = (&PanelId, PanelState)> + ExactSizeIterator {
        self.order.iter().map(|id| (id, self.states[id]))
    }

    /// All non-minimized panels from least to most recently activated.
    pub fn visible(
        &self,
    ) -> impl DoubleEndedIterator<Item = (&PanelId, Placement)> + ExactSizeIterator {
        self.activation
            .iter()
            .map(|id| (id, self.states[id].placement()))
    }

    /// Appends a visible panel and activates it.
    ///
    /// # Errors
    /// Returns [`LayoutError::Duplicate`] for an existing key.
    pub fn insert(&mut self, id: PanelId, placement: Placement) -> Result<(), LayoutError> {
        match self.states.entry(id.clone()) {
            Entry::Occupied(slot) => Err(LayoutError::Duplicate(slot.key().clone())),
            Entry::Vacant(slot) => {
                self.order.push(slot.key().clone());
                slot.insert(PanelState::Visible(placement));
                if let Placement::Docked(side) = placement {
                    self.attach_dock(&id, side);
                }
                self.activation.push(id);
                Ok(())
            }
        }
    }

    /// Removes a panel, returning its previous state. Repeated removal is a no-op.
    pub fn remove(&mut self, id: &PanelId) -> Option<PanelState> {
        let state = self.states.remove(id)?;
        self.order.retain(|key| key != id);
        self.activation.retain(|key| key != id);
        self.detach_dock(id);
        self.windows.remove(id);
        Some(state)
    }

    /// Moves a panel and brings it to the front. Restores it if minimized.
    ///
    /// # Errors
    /// Returns [`LayoutError::Unknown`] for a missing key.
    pub fn place(&mut self, id: &PanelId, placement: Placement) -> Result<(), LayoutError> {
        let old_placement = self.registered(id)?.placement();
        if old_placement != placement {
            self.detach_dock(id);
            if let Placement::Docked(side) = placement {
                self.attach_dock(id, side);
            }
        }
        self.states
            .insert(id.clone(), PanelState::Visible(placement));
        self.windows.placed(id, old_placement, placement);
        self.raise(id);
        Ok(())
    }

    /// Selects a visible panel without changing its position in the tab strip.
    ///
    /// # Errors
    /// Fails if the panel is missing or minimized.
    pub fn activate(&mut self, id: &PanelId) -> Result<(), LayoutError> {
        match self.registered(id)? {
            PanelState::Minimized(_) => Err(LayoutError::Minimized(id.clone())),
            PanelState::Visible(_) => {
                self.raise(id);
                Ok(())
            }
        }
    }

    fn raise(&mut self, id: &PanelId) {
        if self.active() != Some(id) {
            self.activation.retain(|key| key != id);
            self.activation.push(id.clone());
        }
    }

    /// Removes the panel from activation order, remembering its placement.
    /// Minimizing an already minimized panel does nothing.
    ///
    /// # Errors
    /// Returns [`LayoutError::Unknown`] for a missing key.
    pub fn minimize(&mut self, id: &PanelId) -> Result<(), LayoutError> {
        let state = self
            .states
            .get_mut(id)
            .ok_or_else(|| LayoutError::Unknown(id.clone()))?;
        if let PanelState::Visible(place) = *state {
            *state = PanelState::Minimized(place);
            self.activation.retain(|key| key != id);
        }
        Ok(())
    }

    /// Restores and activates a minimized panel. A visible panel is unchanged.
    ///
    /// # Errors
    /// Returns [`LayoutError::Unknown`] for a missing key.
    pub fn restore(&mut self, id: &PanelId) -> Result<(), LayoutError> {
        if let PanelState::Minimized(place) = self.registered(id)? {
            self.states.insert(id.clone(), PanelState::Visible(place));
            self.raise(id);
        }
        Ok(())
    }

    /// Moves `id` before another panel in tab order, or to the end with `None`.
    /// This has no effect on activation, placement or visibility.
    ///
    /// # Errors
    /// Returns [`LayoutError::Unknown`] if either key is absent.
    pub fn move_before(
        &mut self,
        id: &PanelId,
        before: Option<&PanelId>,
    ) -> Result<(), LayoutError> {
        let index = |key: &PanelId| {
            self.order
                .iter()
                .position(|k| k == key)
                .ok_or_else(|| LayoutError::Unknown(key.clone()))
        };
        let from = index(id)?;
        let to = before.map(index).transpose()?.unwrap_or(self.order.len());
        if from < to {
            self.order[from..to].rotate_left(1);
        } else if to < from {
            self.order[to..=from].rotate_right(1);
        }
        self.reorder_docks();
        Ok(())
    }

    fn registered(&self, id: &PanelId) -> Result<PanelState, LayoutError> {
        self.state(id)
            .ok_or_else(|| LayoutError::Unknown(id.clone()))
    }
}

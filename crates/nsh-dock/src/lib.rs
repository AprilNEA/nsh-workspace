#![doc = include_str!("../README.md")]

pub use nsh_layout::{DockSide, Layout, LayoutError, PanelId, PanelState, Placement};

#[cfg(feature = "nsh")]
mod adapter;
#[cfg(feature = "nsh")]
pub use adapter::{DockAreaChangeError, apply_dock_area_layout, dock_area_layout};

/// An invalid request to reorder a docked tab.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ReorderError {
    /// The panel is absent, floating, or minimized rather than a visible tab.
    #[error("panel {0} is not a visible docked tab")]
    NotDocked(PanelId),
    /// The target belongs to another dock group.
    #[error("panel {0} belongs to another dock group")]
    DifferentSide(PanelId),
    /// The underlying layout rejected the operation.
    #[error(transparent)]
    Layout(#[from] LayoutError),
}

/// Moves a registered panel to `side`, restores it, and activates it.
///
/// Its stable ID and tab-order position are retained. An unknown ID produces
/// the underlying layout error without inserting a new panel.
pub fn dock(layout: &mut Layout, id: &PanelId, side: DockSide) -> Result<(), LayoutError> {
    layout.place(id, Placement::Docked(side))
}

/// Visible tabs at `side` in stable layout order, excluding minimized panels.
///
/// Activation changes selection, not this order. The iterator is reversible.
pub fn tabs(layout: &Layout, side: DockSide) -> impl DoubleEndedIterator<Item = &PanelId> {
    layout.iter().filter_map(move |(id, state)| {
        (state == PanelState::Visible(Placement::Docked(side))).then_some(id)
    })
}

/// The most recently activated visible tab at `side`, or `None` if empty.
pub fn selected(layout: &Layout, side: DockSide) -> Option<&PanelId> {
    layout
        .visible()
        .rev()
        .find_map(|(id, placement)| (placement == Placement::Docked(side)).then_some(id))
}

/// Moves a visible tab before another tab in the same dock group.
///
/// `None` moves the tab after the group's last visible tab. Reordering does not
/// activate or restore a panel. Other panels retain their relative order;
/// their absolute positions in the layout's global order may shift.
/// Moving a tab before itself is a no-op. Invalid requests leave `layout` intact.
pub fn reorder(
    layout: &mut Layout,
    id: &PanelId,
    before: Option<&PanelId>,
) -> Result<(), ReorderError> {
    let side = visible_side(layout, id)?;
    if let Some(target) = before {
        if visible_side(layout, target)? != side {
            return Err(ReorderError::DifferentSide(target.clone()));
        }
        if target == id {
            return Ok(());
        }
        layout.move_before(id, Some(target))?;
    } else {
        let last = tabs(layout, side).next_back().cloned();
        if last.as_ref() == Some(id) {
            return Ok(());
        }
        let after = last.and_then(|last| {
            let mut iter = layout.iter();
            iter.find(|(candidate, _)| *candidate == &last);
            iter.next().map(|(candidate, _)| candidate.clone())
        });
        layout.move_before(id, after.as_ref())?;
    }
    Ok(())
}

fn visible_side(layout: &Layout, id: &PanelId) -> Result<DockSide, ReorderError> {
    match layout.state(id) {
        Some(PanelState::Visible(Placement::Docked(side))) => Ok(side),
        _ => Err(ReorderError::NotDocked(id.clone())),
    }
}

#![doc = include_str!("../README.md")]

pub use nsh_layout::{
    Axis, DockNode, DockSide, Layout, LayoutError, PanelId, PanelState, Placement, RegionOptions,
};

#[cfg(feature = "nsh")]
mod adapter;
#[cfg(feature = "nsh")]
pub use adapter::{DockAreaChangeError, apply_dock_area_layout, dock_area_layout};

const SIDES: [DockSide; 4] = [
    DockSide::Center,
    DockSide::Left,
    DockSide::Right,
    DockSide::Bottom,
];

/// An invalid request to reorder a docked tab.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ReorderError {
    /// The panel is absent, floating, or minimized rather than a visible tab.
    #[error("panel {0} is not a visible docked tab")]
    NotDocked(PanelId),
    /// The target belongs to another dock group (even in the same region).
    #[error("panel {0} belongs to another dock group")]
    DifferentSide(PanelId),
    /// The underlying layout rejected the operation.
    #[error(transparent)]
    Layout(#[from] LayoutError),
}

/// Moves a registered panel to `side`, restores it, and activates it.
///
/// Its stable ID and session are retained. An unknown ID produces the underlying
/// layout error without inserting a new panel.
pub fn dock(layout: &mut Layout, id: &PanelId, side: DockSide) -> Result<(), LayoutError> {
    layout.place(id, Placement::Docked(side))
}

/// Visible tabs at `side` in stable layout order, excluding minimized panels.
///
/// This compatibility API aggregates every group in the region. Activation
/// changes selection, not this order. The iterator is reversible.
pub fn tabs(layout: &Layout, side: DockSide) -> impl DoubleEndedIterator<Item = &PanelId> {
    layout.iter().filter_map(move |(id, state)| {
        (state == PanelState::Visible(Placement::Docked(side))).then_some(id)
    })
}

/// The most recently activated visible tab at `side`, or `None` if empty.
///
/// This compatibility API aggregates all groups; use [`selected_in_group`] to
/// obtain the independent selection of a particular group.
pub fn selected(layout: &Layout, side: DockSide) -> Option<&PanelId> {
    layout
        .visible()
        .rev()
        .find_map(|(id, placement)| (placement == Placement::Docked(side)).then_some(id))
}

/// Visible tabs in the actual tree group containing `id`, in tree tab order.
///
/// `id` may be minimized. Unknown and floating IDs yield an empty iterator.
/// Minimized peers remain in the model but are excluded from this view.
pub fn group_tabs<'a>(
    layout: &'a Layout,
    id: &PanelId,
) -> impl DoubleEndedIterator<Item = &'a PanelId> {
    layout.group(id).unwrap_or(&[]).iter().filter(|id| {
        matches!(
            layout.state(id),
            Some(PanelState::Visible(Placement::Docked(_)))
        )
    })
}

/// The most recently activated visible member of `id`'s actual tree group.
///
/// Selection is read from reverse MRU order, not layout order or group position.
/// The anchor may be minimized; an entirely minimized group returns `None`.
pub fn selected_in_group<'a>(layout: &'a Layout, id: &PanelId) -> Option<&'a PanelId> {
    let group = layout.group(id)?;
    layout.visible().rev().find_map(|(id, placement)| {
        (matches!(placement, Placement::Docked(_)) && group.contains(id)).then_some(id)
    })
}

/// Selects a visible docked member without changing tree or tab order.
///
/// Unknown, floating, and minimized members are rejected without restoring them.
pub fn select(layout: &mut Layout, id: &PanelId) -> Result<(), ReorderError> {
    visible_side(layout, id)?;
    layout.activate(id)?;
    Ok(())
}

/// Moves a visible tab before a visible peer in the same actual tree group.
///
/// `None` moves the tab after the group's last visible tab. Reordering does not
/// activate or restore a panel. Hidden peers keep their slots within the group;
/// unrelated panels keep their global ordering slots. A peer in another split
/// group is rejected even when both groups share a region. Moving before itself
/// is a no-op. All invalid requests leave the complete layout intact.
pub fn reorder(
    layout: &mut Layout,
    id: &PanelId,
    before: Option<&PanelId>,
) -> Result<(), ReorderError> {
    visible_side(layout, id)?;
    let group = layout
        .group(id)
        .ok_or_else(|| ReorderError::NotDocked(id.clone()))?;
    if let Some(target) = before {
        visible_side(layout, target)?;
        if !group.contains(target) {
            return Err(ReorderError::DifferentSide(target.clone()));
        }
        if target == id {
            return Ok(());
        }
    }
    let mut visible: Vec<_> = group_tabs(layout, id).cloned().collect();
    let position = visible
        .iter()
        .position(|candidate| candidate == id)
        .ok_or_else(|| ReorderError::NotDocked(id.clone()))?;
    let moving = visible.remove(position);
    let index = before
        .and_then(|target| visible.iter().position(|candidate| candidate == target))
        .unwrap_or(visible.len());
    visible.insert(index, moving);
    let mut replacements = visible.into_iter();
    let order: Vec<_> = group
        .iter()
        .map(|candidate| {
            if matches!(
                layout.state(candidate),
                Some(PanelState::Visible(Placement::Docked(_)))
            ) {
                replacements
                    .next()
                    .expect("one replacement for every visible member")
            } else {
                candidate.clone()
            }
        })
        .collect();
    if order == group {
        return Ok(());
    }
    let roots = SIDES
        .into_iter()
        .filter_map(|side| {
            layout.root(side).map(|root| {
                let mut root = root.clone();
                replace_group(&mut root, id, &order);
                (side, root, layout.region(side))
            })
        })
        .collect();
    let mut next = layout.clone();
    next.replace_docks(roots)?;
    *layout = next;
    Ok(())
}

fn replace_group(node: &mut DockNode, id: &PanelId, order: &[PanelId]) {
    match node {
        DockNode::Tabs(ids) if ids.contains(id) => *ids = order.to_vec(),
        DockNode::Split { children, .. } => {
            for node in children {
                replace_group(node, id, order);
            }
        }
        _ => {}
    }
}

fn visible_side(layout: &Layout, id: &PanelId) -> Result<DockSide, ReorderError> {
    match layout.state(id) {
        Some(PanelState::Visible(Placement::Docked(side))) => Ok(side),
        _ => Err(ReorderError::NotDocked(id.clone())),
    }
}

/// A bounded, renderer-independent view of one group's visible tabs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TabWindow<'a> {
    /// The visible keys in this window, in group order.
    pub panels: Vec<&'a PanelId>,
    /// Zero-based offset among visible group members.
    pub start: usize,
    /// Total number of visible group members, including those outside the window.
    pub total: usize,
    /// Independent group selection (it may be outside an exact page).
    pub selected: Option<&'a PanelId>,
}

impl TabWindow<'_> {
    /// Number of visible group members before this window.
    pub fn overflow_before(&self) -> usize {
        self.start
    }
    /// Number of visible group members after this window.
    pub fn overflow_after(&self) -> usize {
        self.total
            .saturating_sub(self.start.saturating_add(self.panels.len()))
    }
}

/// Returns a bounded sliding window, keeping the group selection in view.
///
/// The requested offset is clamped to the last full window, then moved only as
/// needed to include the selected tab. Zero capacity yields no panels and does
/// not panic. Neither this helper nor [`tab_page`] mutates or activates anything.
pub fn tab_window<'a>(
    layout: &'a Layout,
    id: &PanelId,
    start: usize,
    capacity: usize,
) -> TabWindow<'a> {
    let panels: Vec<_> = group_tabs(layout, id).collect();
    let selected = selected_in_group(layout, id);
    let mut start = start.min(panels.len().saturating_sub(capacity));
    if capacity > 0
        && let Some(index) =
            selected.and_then(|selected| panels.iter().position(|id| *id == selected))
    {
        if index < start {
            start = index;
        } else if index >= start.saturating_add(capacity) {
            start = index + 1 - capacity;
        }
    }
    window(panels, selected, start, capacity)
}

/// Returns an exact zero-based overflow page without moving it to selection.
///
/// Out-of-range pages clamp to the last page. Zero capacity yields an empty view.
/// Saturating arithmetic handles arbitrarily large page and capacity requests.
pub fn tab_page<'a>(
    layout: &'a Layout,
    id: &PanelId,
    page: usize,
    capacity: usize,
) -> TabWindow<'a> {
    let panels: Vec<_> = group_tabs(layout, id).collect();
    let last = panels
        .len()
        .saturating_sub(1)
        .checked_div(capacity)
        .unwrap_or(0);
    let start = page.min(last).saturating_mul(capacity);
    window(panels, selected_in_group(layout, id), start, capacity)
}

fn window<'a>(
    panels: Vec<&'a PanelId>,
    selected: Option<&'a PanelId>,
    start: usize,
    capacity: usize,
) -> TabWindow<'a> {
    let total = panels.len();
    TabWindow {
        panels: panels.into_iter().skip(start).take(capacity).collect(),
        start,
        total,
        selected,
    }
}

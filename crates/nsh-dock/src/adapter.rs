//! Data-only interoperability with Native Shell's existing docking algebra.

use std::collections::BTreeSet;

use nsh_base::dock::{DockAreaLayout, DockNode, DockPlacement, DockRegion};
use nsh_core::geometry::{Axis, px};
use nsh_layout::{DockSide, Layout, LayoutError, PanelId, PanelState, Placement};

use crate::{selected, tabs};

const SIDES: [DockSide; 4] = [
    DockSide::Center,
    DockSide::Left,
    DockSide::Right,
    DockSide::Bottom,
];

/// A Native Shell layout change that cannot be represented without data loss.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum DockAreaChangeError {
    /// The layout has multiple groups, nested splits, or constrained split sizes.
    #[error("only one flat tab group per region is supported")]
    UnsupportedStructure,
    /// Region size, closed state, or collapse policy cannot be stored in `Layout`.
    #[error("custom region size, closed state, and collapse policy are unsupported")]
    UnsupportedRegion,
    /// A nonempty tab group selected an index outside its panels.
    #[error("active tab index {0} is outside its group")]
    InvalidSelection(usize),
    /// A key is unknown, floating, minimized, or duplicated.
    #[error("panel key {0:?} is not a unique visible docked panel")]
    InvalidPanel(String),
    /// A currently visible docked panel was omitted from the change.
    #[error("the change omits a visible docked panel")]
    MissingPanel,
    /// The layout rejected a mutation.
    #[error(transparent)]
    Layout(#[from] LayoutError),
}

/// Projects visible docked panels into NSH 0.10.1's existing DockArea data.
///
/// Each region has at most one tab group. The center has NSH's required split
/// root; an empty center is an empty split, and empty edge regions are absent.
/// Keys are copied verbatim from stable [`PanelId`]s, never from positions.
/// Node IDs are left unassigned; NSH owns container identity and normalization.
/// Floating and minimized panels remain in `layout` but are not projected.
pub fn dock_area_layout(layout: &Layout) -> DockAreaLayout {
    let mut area = DockAreaLayout::new(DockNode::Split {
        id: None,
        axis: Axis::Horizontal,
        children: tab_node(layout, DockSide::Center).into_iter().collect(),
        sizes: Vec::new(),
    });
    for (side, placement) in [
        (DockSide::Left, DockPlacement::Left),
        (DockSide::Right, DockPlacement::Right),
        (DockSide::Bottom, DockPlacement::Bottom),
    ] {
        if let Some(node) = tab_node(layout, side) {
            area = area.with_dock(placement, DockRegion::new(node));
        }
    }
    area
}

fn tab_node(layout: &Layout, side: DockSide) -> Option<DockNode> {
    let panels: Vec<_> = tabs(layout, side)
        .map(|id| nsh_base::dock::PanelId::from(id.as_str().to_owned()))
        .collect();
    if panels.is_empty() {
        return None;
    }
    let active_index = selected(layout, side)
        .and_then(|active| panels.iter().position(|id| id.as_ref() == active.as_str()))
        .unwrap_or(0);
    Some(DockNode::Tabs {
        id: None,
        panels,
        active_index,
    })
}

/// Applies a representable DockArea change atomically to the existing layout.
///
/// Supports tab reordering, selection, and moving visible docked panels between
/// regions. The change must contain exactly the current visible docked keys.
/// Floating and minimized states are never restored, removed, or overwritten.
/// At most one flat tab group per region is accepted (the center may wrap it in
/// one unconstrained horizontal split). Nested or multiple groups, constrained
/// sizes, custom region state, invalid keys, and omissions are errors, not lossy
/// conversions. Default region metadata from NSH normalization is accepted.
///
/// Unchanged projections are no-ops, including activation order. If several
/// selections change, activation is applied in center/left/right/bottom order;
/// the last changed region becomes globally active. Container node IDs belong
/// to NSH and are not persisted by `Layout`.
pub fn apply_dock_area_layout(
    layout: &mut Layout,
    area: &DockAreaLayout,
) -> Result<(), DockAreaChangeError> {
    let mut groups = Vec::with_capacity(4);
    groups.push(read_group(&area.center, true)?);
    for region in [&area.left, &area.right, &area.bottom] {
        if let Some(region) = region {
            if region.size.is_some_and(|size| size != px(200.0))
                || region.open == Some(false)
                || region.collapsible == Some(false)
            {
                return Err(DockAreaChangeError::UnsupportedRegion);
            }
            groups.push(read_group(&region.layout, false)?);
        } else {
            groups.push((Vec::new(), None));
        }
    }

    let expected: BTreeSet<_> = layout
        .iter()
        .filter_map(|(id, state)| match state {
            PanelState::Visible(Placement::Docked(_)) => Some(id.as_str()),
            _ => None,
        })
        .collect();
    let mut seen = BTreeSet::new();
    for (panels, _) in &groups {
        for id in panels {
            if !expected.contains(id.as_str()) || !seen.insert(id.as_str()) {
                return Err(DockAreaChangeError::InvalidPanel(id.to_string()));
            }
        }
    }
    if seen != expected {
        return Err(DockAreaChangeError::MissingPanel);
    }

    // Work on a clone so every error leaves the caller's complete layout intact.
    let mut next = layout.clone();
    for (side, (panels, _)) in SIDES.into_iter().zip(&groups) {
        for id in panels {
            if next.state(id) != Some(PanelState::Visible(Placement::Docked(side))) {
                next.place(id, Placement::Docked(side))?;
            }
        }
    }

    // Replace each group's global slots, preserving every unrelated slot and
    // the interleaving of groups rather than flattening the whole workspace.
    let mut positions = [0; 4];
    let order: Vec<_> = next
        .iter()
        .map(|(id, state)| {
            if let PanelState::Visible(Placement::Docked(side)) = state {
                let index = side_index(side);
                let replacement = groups[index].0[positions[index]].clone();
                positions[index] += 1;
                replacement
            } else {
                id.clone()
            }
        })
        .collect();
    let mut before = None;
    for id in order.iter().rev() {
        next.move_before(id, before)?;
        before = Some(id);
    }
    for (side, (_, active)) in SIDES.into_iter().zip(&groups) {
        if let Some(active) = active
            && selected(&next, side) != Some(active)
        {
            next.activate(active)?;
        }
    }
    *layout = next;
    Ok(())
}

fn side_index(side: DockSide) -> usize {
    match side {
        DockSide::Center => 0,
        DockSide::Left => 1,
        DockSide::Right => 2,
        DockSide::Bottom => 3,
    }
}

type Group = (Vec<PanelId>, Option<PanelId>);

fn read_group(node: &DockNode, center: bool) -> Result<Group, DockAreaChangeError> {
    let node = match node {
        DockNode::Split {
            axis,
            children,
            sizes,
            ..
        } if center
            && *axis == Axis::Horizontal
            && children.len() <= 1
            && sizes.len() <= children.len()
            && sizes.iter().all(Option::is_none) =>
        {
            let Some(child) = children.first() else {
                return Ok((Vec::new(), None));
            };
            child
        }
        node => node,
    };
    let DockNode::Tabs {
        panels,
        active_index,
        ..
    } = node
    else {
        return Err(DockAreaChangeError::UnsupportedStructure);
    };
    if (!panels.is_empty() && *active_index >= panels.len())
        || (panels.is_empty() && *active_index != 0)
    {
        return Err(DockAreaChangeError::InvalidSelection(*active_index));
    }
    let panels: Vec<_> = panels
        .iter()
        .map(|id| {
            PanelId::new(id.as_str()).map_err(|_| DockAreaChangeError::InvalidPanel(id.to_string()))
        })
        .collect::<Result<_, _>>()?;
    let active = panels.get(*active_index).cloned();
    Ok((panels, active))
}

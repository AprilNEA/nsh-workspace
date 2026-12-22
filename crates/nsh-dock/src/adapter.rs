//! Data-only interoperability with Native Shell's existing docking algebra.

use std::collections::BTreeSet;

use nsh_base::dock::{DockAreaLayout, DockNode, DockPlacement, DockRegion, PaneTree, RootKind};
use nsh_core::geometry::{Axis, Points, px};
use nsh_layout::{Axis as LayoutAxis, DockNode as LayoutNode, MAX_DOCK_DEPTH, RegionOptions};

use crate::{DockSide, Layout, LayoutError, PanelId, PanelState, Placement, selected_in_group};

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
    /// A node is empty, too deep, malformed, or cannot retain hidden topology.
    #[error("invalid dock tree structure or ambiguous hidden-tree merge")]
    UnsupportedStructure,
    /// A region size is invalid.
    #[error("invalid dock region options")]
    UnsupportedRegion,
    /// A tab group selected an index outside its panels.
    #[error("active tab index {0} is outside its group")]
    InvalidSelection(usize),
    /// A key is unknown, floating, minimized, or duplicated.
    #[error("panel key {0:?} is not a unique visible docked panel")]
    InvalidPanel(String),
    /// A visible docked panel was omitted.
    #[error("the change omits a visible docked panel")]
    MissingPanel,
    /// A split size is not a positive representable logical point value.
    #[error("invalid split size")]
    InvalidSize,
    /// The layout rejected a mutation.
    #[error(transparent)]
    Layout(#[from] LayoutError),
}

/// Projects visible docked members into NSH 0.10.1, excluding minimized keys.
///
/// Empty groups/subtrees disappear only from the projection, never the model.
/// Surviving split children retain their matching sizes. Floating and minimized
/// members produce no native tabs or controls. Group selection follows reverse
/// visible MRU order. A tabs-only center gets NSH's required split wrapper.
/// Container IDs belong to NSH and are not persisted by this adapter.
pub fn dock_area_layout(layout: &Layout) -> DockAreaLayout {
    let center = layout
        .root(DockSide::Center)
        .and_then(|node| project(layout, node));
    let center = match center {
        Some(node @ DockNode::Split { .. }) => node,
        node => {
            let sizes = vec![None; usize::from(node.is_some())];
            DockNode::Split {
                id: None,
                axis: Axis::Horizontal,
                children: node.into_iter().collect(),
                sizes,
            }
        }
    };
    let mut area = DockAreaLayout::new(center);
    for (side, placement) in [
        (DockSide::Left, DockPlacement::Left),
        (DockSide::Right, DockPlacement::Right),
        (DockSide::Bottom, DockPlacement::Bottom),
    ] {
        if let Some(node) = layout.root(side).and_then(|node| project(layout, node)) {
            let options = layout.region(side);
            let mut region = DockRegion::new(node);
            region.size = Some(px(options.size as f32));
            region.open = Some(options.open);
            region.collapsible = Some(options.collapsible);
            area = area.with_dock(placement, region);
        }
    }
    area
}

fn project(layout: &Layout, node: &LayoutNode) -> Option<DockNode> {
    match node {
        LayoutNode::Tabs(ids) => {
            let panels: Vec<_> = ids
                .iter()
                .filter(|id| is_visible(layout, id))
                .map(|id| nsh_base::dock::PanelId::from(id.as_str().to_owned()))
                .collect();
            if panels.is_empty() {
                return None;
            }
            let active = ids.first().and_then(|id| selected_in_group(layout, id));
            let active_index = active
                .and_then(|active| panels.iter().position(|id| id.as_str() == active.as_str()))
                .unwrap_or(0);
            Some(DockNode::Tabs {
                id: None,
                panels,
                active_index,
            })
        }
        LayoutNode::Split {
            axis,
            children,
            sizes,
        } => {
            let (children, sizes): (Vec<_>, Vec<_>) = children
                .iter()
                .zip(sizes)
                .filter_map(|(node, size)| {
                    project(layout, node).map(|node| (node, size.map(|size| px(size as f32))))
                })
                .unzip();
            if children.is_empty() {
                return None;
            }
            Some(DockNode::Split {
                id: None,
                axis: match axis {
                    LayoutAxis::Horizontal => Axis::Horizontal,
                    LayoutAxis::Vertical => Axis::Vertical,
                },
                children,
                sizes,
            })
        }
    }
}

/// Applies a visible DockArea proposal atomically, merging hidden model members.
///
/// The input must contain exactly the current visible docked keys, once each.
/// Minimized/floating/unknown keys, omissions, empty nodes, bad selections and
/// mismatched size arrays are rejected. Only the empty root center split is
/// allowed. Positive finite sizes round to integer logical points, half up;
/// values rounding to zero or beyond `u32::MAX` are errors, never saturated.
/// Validate raw proposals before NSH normalization can repair malformed data.
///
/// Nested splits, sizes, region options and cross-region visible moves are
/// supported. Hidden members, hidden-only groups and their sizes never disappear.
/// Unchanged/selection-only normalized round trips retain the original full tree.
/// Reordering in mixed groups retains hidden slots. Ambiguous structural edits
/// to a region with hidden-only leaves, or splitting/moving a mixed group away
/// from its hidden anchors, are rejected instead of guessing hidden placement.
/// Use explicit model operations to restructure such hidden groups first.
///
/// Floating state, minimized placement, unrelated order slots and unchanged
/// activation history remain intact. Changed selections activate in region then
/// depth-first group order. Missing edge metadata and center options are retained.
pub fn apply_dock_area_layout(
    layout: &mut Layout,
    area: &DockAreaLayout,
) -> Result<(), DockAreaChangeError> {
    let mut selections = Vec::new();
    let mut roots = Vec::new();
    if let Some(root) = read_node(&area.center, true, 0, &mut selections)? {
        roots.push((DockSide::Center, root, layout.region(DockSide::Center)));
    }
    for (side, region) in [
        (DockSide::Left, &area.left),
        (DockSide::Right, &area.right),
        (DockSide::Bottom, &area.bottom),
    ] {
        if let Some(region) = region {
            let options = RegionOptions {
                size: region
                    .size
                    .map(points)
                    .transpose()
                    .map_err(|_| DockAreaChangeError::UnsupportedRegion)?
                    .unwrap_or(200),
                open: region.open.unwrap_or(true),
                collapsible: region.collapsible.unwrap_or(true),
            };
            let root = read_node(&region.layout, false, 0, &mut selections)?
                .ok_or(DockAreaChangeError::UnsupportedStructure)?;
            roots.push((side, root, options));
        }
    }
    let expected: BTreeSet<_> = layout
        .iter()
        .filter_map(|(id, state)| {
            matches!(state, PanelState::Visible(Placement::Docked(_))).then_some(id)
        })
        .collect();
    let mut seen = BTreeSet::new();
    for (_, root, _) in &roots {
        validate_keys(root, &expected, &mut seen)?;
    }
    if seen != expected {
        return Err(DockAreaChangeError::MissingPanel);
    }

    merge_hidden(layout, &mut roots)?;
    // NSH keeps a split center even after its last split is joined into tabs.
    // A constrained singleton cannot be represented by the portable tree and
    // must reach Layout validation rather than silently dropping its size.
    if let Some((_, root, _)) = roots
        .iter_mut()
        .find(|(side, _, _)| *side == DockSide::Center)
        && let LayoutNode::Split {
            children, sizes, ..
        } = root
        && children.len() == 1
        && sizes == &[None]
        && matches!(&children[0], LayoutNode::Tabs(_))
    {
        *root = children.remove(0);
    }
    let mut next = layout.clone();
    next.replace_docks(roots)?;
    for active in selections {
        if selected_in_group(&next, &active) != Some(&active) {
            next.activate(&active)?;
        }
    }
    *layout = next;
    Ok(())
}

type Roots = Vec<(DockSide, LayoutNode, RegionOptions)>;

fn is_visible(layout: &Layout, id: &PanelId) -> bool {
    matches!(
        layout.state(id),
        Some(PanelState::Visible(Placement::Docked(_)))
    )
}

// A native canonical signature ignores selected indices, node IDs and tab order,
// but retains split axes, group membership and sizes. Native normalization only
// touches a projection generated from a validated model / validated raw proposal.
fn signature(node: &DockNode, side: DockSide) -> Result<LayoutNode, DockAreaChangeError> {
    let kind = if side == DockSide::Center {
        RootKind::Split
    } else {
        RootKind::Any
    };
    let node = PaneTree::from_node(node, kind).to_node();
    let mut node = read_node(&node, false, 0, &mut Vec::new())?
        .ok_or(DockAreaChangeError::UnsupportedStructure)?;
    sort_groups(&mut node);
    Ok(node)
}

fn sort_groups(node: &mut LayoutNode) {
    match node {
        LayoutNode::Tabs(ids) => ids.sort(),
        LayoutNode::Split { children, .. } => {
            for node in children {
                sort_groups(node);
            }
        }
    }
}

fn native(node: &LayoutNode) -> DockNode {
    match node {
        LayoutNode::Tabs(ids) => DockNode::Tabs {
            id: None,
            panels: ids
                .iter()
                .map(|id| nsh_base::dock::PanelId::from(id.as_str().to_owned()))
                .collect(),
            active_index: 0,
        },
        LayoutNode::Split {
            axis,
            children,
            sizes,
        } => DockNode::Split {
            id: None,
            axis: match axis {
                LayoutAxis::Horizontal => Axis::Horizontal,
                LayoutAxis::Vertical => Axis::Vertical,
            },
            children: children.iter().map(native).collect(),
            sizes: sizes
                .iter()
                .map(|size| size.map(|size| px(size as f32)))
                .collect(),
        },
    }
}

fn merge_hidden(layout: &Layout, roots: &mut Roots) -> Result<(), DockAreaChangeError> {
    for side in SIDES {
        let Some(old) = layout.root(side) else {
            continue;
        };
        let projected = project(layout, old);
        let candidate = roots
            .iter_mut()
            .find(|(candidate, _, _)| *candidate == side);
        match (projected, candidate) {
            (None, None) => roots.push((side, old.clone(), layout.region(side))),
            (None, Some(_)) => return Err(DockAreaChangeError::UnsupportedStructure),
            (Some(projected), Some((_, new, _))) => {
                let canonical = signature(&native(new), side)?;
                let mut raw_new = new.clone();
                sort_groups(&mut raw_new);
                let mut raw_old = read_node(&projected, false, 0, &mut Vec::new())?
                    .ok_or(DockAreaChangeError::UnsupportedStructure)?;
                sort_groups(&mut raw_old);
                if signature(&projected, side)? == canonical
                    && (raw_new == raw_old || raw_new == canonical)
                {
                    let mut restored = old.clone();
                    restore_orders(layout, &mut restored, new)?;
                    *new = restored;
                } else if has_hidden_only_group(layout, old) {
                    return Err(DockAreaChangeError::UnsupportedStructure);
                } else {
                    inject_mixed_groups(layout, old, new)?;
                }
            }
            (Some(_), None) => {
                if has_hidden(layout, old) {
                    return Err(DockAreaChangeError::UnsupportedStructure);
                }
            }
        }
    }
    Ok(())
}

fn has_hidden(layout: &Layout, node: &LayoutNode) -> bool {
    match node {
        LayoutNode::Tabs(ids) => ids.iter().any(|id| !is_visible(layout, id)),
        LayoutNode::Split { children, .. } => children.iter().any(|node| has_hidden(layout, node)),
    }
}

fn has_hidden_only_group(layout: &Layout, node: &LayoutNode) -> bool {
    match node {
        LayoutNode::Tabs(ids) => ids.iter().all(|id| !is_visible(layout, id)),
        LayoutNode::Split { children, .. } => children
            .iter()
            .any(|node| has_hidden_only_group(layout, node)),
    }
}

fn leaf_mut<'a>(node: &'a mut LayoutNode, anchor: &PanelId) -> Option<&'a mut Vec<PanelId>> {
    match node {
        LayoutNode::Tabs(ids) => ids.contains(anchor).then_some(ids),
        LayoutNode::Split { children, .. } => {
            children.iter_mut().find_map(|node| leaf_mut(node, anchor))
        }
    }
}

fn leaf<'a>(node: &'a LayoutNode, anchor: &PanelId) -> Option<&'a [PanelId]> {
    match node {
        LayoutNode::Tabs(ids) => ids.contains(anchor).then_some(ids.as_slice()),
        LayoutNode::Split { children, .. } => children.iter().find_map(|node| leaf(node, anchor)),
    }
}

fn restore_orders(
    layout: &Layout,
    old: &mut LayoutNode,
    new: &LayoutNode,
) -> Result<(), DockAreaChangeError> {
    match old {
        LayoutNode::Tabs(ids) => {
            if let Some(anchor) = ids.iter().find(|id| is_visible(layout, id)) {
                let visible = leaf(new, anchor).ok_or(DockAreaChangeError::UnsupportedStructure)?;
                let mut visible = visible.iter();
                for id in ids.iter_mut().filter(|id| is_visible(layout, id)) {
                    *id = visible
                        .next()
                        .ok_or(DockAreaChangeError::UnsupportedStructure)?
                        .clone();
                }
            }
        }
        LayoutNode::Split { children, .. } => {
            for node in children {
                restore_orders(layout, node, new)?;
            }
        }
    }
    Ok(())
}

fn inject_mixed_groups(
    layout: &Layout,
    old: &LayoutNode,
    new: &mut LayoutNode,
) -> Result<(), DockAreaChangeError> {
    match old {
        LayoutNode::Tabs(ids) if ids.iter().any(|id| !is_visible(layout, id)) => {
            let anchor = ids
                .iter()
                .find(|id| is_visible(layout, id))
                .ok_or(DockAreaChangeError::UnsupportedStructure)?;
            let target = leaf_mut(new, anchor).ok_or(DockAreaChangeError::UnsupportedStructure)?;
            if ids
                .iter()
                .filter(|id| is_visible(layout, id))
                .any(|id| !target.contains(id))
            {
                return Err(DockAreaChangeError::UnsupportedStructure);
            }
            for (position, id) in ids
                .iter()
                .enumerate()
                .filter(|(_, id)| !is_visible(layout, id))
            {
                target.insert(position.min(target.len()), id.clone());
            }
        }
        LayoutNode::Split { children, .. } => {
            for node in children {
                inject_mixed_groups(layout, node, new)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn points(value: Points) -> Result<u32, DockAreaChangeError> {
    let value = f64::from(value.as_f32());
    let rounded = value.round();
    if !value.is_finite() || value <= 0.0 || rounded < 1.0 || rounded > f64::from(u32::MAX) {
        return Err(DockAreaChangeError::InvalidSize);
    }
    Ok(rounded as u32)
}

fn read_node(
    node: &DockNode,
    empty_center: bool,
    depth: usize,
    selections: &mut Vec<PanelId>,
) -> Result<Option<LayoutNode>, DockAreaChangeError> {
    if depth > MAX_DOCK_DEPTH {
        return Err(DockAreaChangeError::UnsupportedStructure);
    }
    match node {
        DockNode::Tabs {
            panels,
            active_index,
            ..
        } => {
            if panels.is_empty() {
                return Err(DockAreaChangeError::UnsupportedStructure);
            }
            if *active_index >= panels.len() {
                return Err(DockAreaChangeError::InvalidSelection(*active_index));
            }
            let ids: Vec<_> = panels
                .iter()
                .map(|id| {
                    PanelId::new(id.as_str())
                        .map_err(|_| DockAreaChangeError::InvalidPanel(id.to_string()))
                })
                .collect::<Result<_, _>>()?;
            selections.push(ids[*active_index].clone());
            Ok(Some(LayoutNode::Tabs(ids)))
        }
        DockNode::Split {
            axis,
            children,
            sizes,
            ..
        } => {
            if sizes.len() != children.len() {
                return Err(DockAreaChangeError::UnsupportedStructure);
            }
            if children.is_empty() {
                return if empty_center {
                    Ok(None)
                } else {
                    Err(DockAreaChangeError::UnsupportedStructure)
                };
            }
            let sizes = sizes
                .iter()
                .map(|size| size.map(points).transpose())
                .collect::<Result<_, _>>()?;
            let children = children
                .iter()
                .map(|node| {
                    read_node(node, false, depth + 1, selections)?
                        .ok_or(DockAreaChangeError::UnsupportedStructure)
                })
                .collect::<Result<_, _>>()?;
            Ok(Some(LayoutNode::Split {
                axis: match axis {
                    Axis::Horizontal => LayoutAxis::Horizontal,
                    Axis::Vertical => LayoutAxis::Vertical,
                },
                children,
                sizes,
            }))
        }
    }
}

fn validate_keys<'a>(
    node: &'a LayoutNode,
    expected: &BTreeSet<&PanelId>,
    seen: &mut BTreeSet<&'a PanelId>,
) -> Result<(), DockAreaChangeError> {
    match node {
        LayoutNode::Tabs(ids) => {
            for id in ids {
                if !expected.contains(id) || !seen.insert(id) {
                    return Err(DockAreaChangeError::InvalidPanel(id.to_string()));
                }
            }
        }
        LayoutNode::Split { children, .. } => {
            for node in children {
                validate_keys(node, expected, seen)?;
            }
        }
    }
    Ok(())
}

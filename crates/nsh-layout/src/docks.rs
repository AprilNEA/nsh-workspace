//! Portable dock trees and atomic structural edits.
use crate::{DockSide, Layout, LayoutError, PanelId, PanelState, Placement};
use std::collections::BTreeSet;

/// Maximum accepted dock-tree depth, including its root.
pub const MAX_DOCK_DEPTH: usize = 32;

/// Direction in which split children are laid out.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum Axis {
    /// Children run from left to right.
    Horizontal,
    /// Children run from top to bottom.
    Vertical,
}

/// A nonempty tab group or a split containing at least two children.
/// Minimized docked panels remain in their original tab group.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case", deny_unknown_fields)
)]
pub enum DockNode {
    /// Panel keys in tab-strip order.
    Tabs(Vec<PanelId>),
    /// Children and matching positive logical-point sizes; `None` is automatic.
    Split {
        /// Direction of the split.
        axis: Axis,
        /// Ordered child nodes.
        children: Vec<DockNode>,
        /// One size per child.
        sizes: Vec<Option<u32>>,
    },
}

impl DockNode {
    /// Whether this subtree contains the panel key.
    pub fn contains(&self, id: &PanelId) -> bool {
        self.group(id).is_some()
    }

    fn group(&self, id: &PanelId) -> Option<&[PanelId]> {
        match self {
            Self::Tabs(ids) => ids.contains(id).then_some(ids.as_slice()),
            Self::Split { children, .. } => children.iter().find_map(|node| node.group(id)),
        }
    }

    fn group_mut(&mut self, id: Option<&PanelId>) -> Option<&mut Vec<PanelId>> {
        match self {
            Self::Tabs(ids) => id.is_none_or(|id| ids.contains(id)).then_some(ids),
            Self::Split { children, .. } => children.iter_mut().find_map(|node| node.group_mut(id)),
        }
    }

    fn remove(self, id: &PanelId) -> Option<Self> {
        match self {
            Self::Tabs(mut ids) => {
                ids.retain(|key| key != id);
                (!ids.is_empty()).then_some(Self::Tabs(ids))
            }
            Self::Split {
                axis,
                children,
                sizes,
            } => {
                let (mut children, sizes): (Vec<_>, Vec<_>) = children
                    .into_iter()
                    .zip(sizes)
                    .filter_map(|(node, size)| node.remove(id).map(|node| (node, size)))
                    .unzip();
                match children.len() {
                    0 => None,
                    1 => children.pop(),
                    _ => Some(Self::Split {
                        axis,
                        children,
                        sizes,
                    }),
                }
            }
        }
    }

    fn split_after(&mut self, id: &PanelId, target: &PanelId, axis: Axis) -> bool {
        match self {
            Self::Tabs(ids) if ids.contains(target) => {
                *self = Self::Split {
                    axis,
                    children: vec![self.clone(), Self::Tabs(vec![id.clone()])],
                    sizes: vec![None, None],
                };
                true
            }
            Self::Tabs(_) => false,
            Self::Split { children, .. } => children
                .iter_mut()
                .any(|node| node.split_after(id, target, axis)),
        }
    }

    fn validate(&self, depth: usize, keys: &mut BTreeSet<PanelId>) -> Result<(), LayoutError> {
        if depth > MAX_DOCK_DEPTH {
            return Err(LayoutError::InvalidDock("dock tree exceeds maximum depth"));
        }
        match self {
            Self::Tabs(ids) => {
                if ids.is_empty() {
                    return Err(LayoutError::InvalidDock("empty tab group"));
                }
                for id in ids {
                    if !keys.insert(id.clone()) {
                        return Err(LayoutError::Duplicate(id.clone()));
                    }
                }
            }
            Self::Split {
                children, sizes, ..
            } => {
                if children.len() < 2 {
                    return Err(LayoutError::InvalidDock(
                        "split needs at least two children",
                    ));
                }
                if sizes.len() != children.len() || sizes.contains(&Some(0)) {
                    return Err(LayoutError::InvalidDock("invalid split sizes"));
                }
                for node in children {
                    node.validate(depth + 1, keys)?;
                }
            }
        }
        Ok(())
    }

    fn groups(&self, groups: &mut Vec<Vec<PanelId>>) {
        match self {
            Self::Tabs(ids) => groups.push(ids.clone()),
            Self::Split { children, .. } => children.iter().for_each(|node| node.groups(groups)),
        }
    }

    fn reorder(&mut self, order: &[PanelId]) {
        match self {
            Self::Tabs(ids) => ids.sort_by_key(|id| order.iter().position(|key| key == id)),
            Self::Split { children, .. } => {
                children.iter_mut().for_each(|node| node.reorder(order))
            }
        }
    }
}

/// Persistent options for a region, even when it has no docked panels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct RegionOptions {
    /// Positive extent in logical points.
    pub size: u32,
    /// Whether the region is expanded.
    pub open: bool,
    /// Whether the host permits collapsing the region.
    pub collapsible: bool,
}

impl Default for RegionOptions {
    fn default() -> Self {
        Self {
            size: 200,
            open: true,
            collapsible: true,
        }
    }
}

pub(crate) const SIDES: [DockSide; 4] = [
    DockSide::Center,
    DockSide::Left,
    DockSide::Right,
    DockSide::Bottom,
];
fn side_index(side: DockSide) -> usize {
    SIDES
        .iter()
        .position(|s| *s == side)
        .expect("known dock side")
}

impl Layout {
    /// Root of a region, including minimized panels; empty regions have no root.
    pub fn root(&self, side: DockSide) -> Option<&DockNode> {
        self.roots
            .iter()
            .find(|(s, _)| *s == side)
            .map(|(_, node)| node)
    }

    /// Persistent options for this region.
    pub fn region(&self, side: DockSide) -> RegionOptions {
        self.regions[side_index(side)]
    }

    /// Sets region options without changing panel placement or visibility.
    ///
    /// # Errors
    /// Rejects a zero extent without modifying the layout.
    pub fn set_region(
        &mut self,
        side: DockSide,
        options: RegionOptions,
    ) -> Result<(), LayoutError> {
        if options.size == 0 {
            return Err(LayoutError::InvalidDock("region size must be positive"));
        }
        self.regions[side_index(side)] = options;
        Ok(())
    }

    /// The tab group containing this docked key, including minimized keys.
    pub fn group(&self, id: &PanelId) -> Option<&[PanelId]> {
        self.roots.iter().find_map(|(_, node)| node.group(id))
    }

    /// The most recently activated visible key in the given panel's tab group.
    pub fn selected(&self, id: &PanelId) -> Option<&PanelId> {
        let group = self.group(id)?;
        self.activation.iter().rev().find(|key| group.contains(key))
    }

    /// Moves a visible panel into the visible docked target's tab group.
    ///
    /// # Errors
    /// Rejects missing/minimized keys or a floating target. Failed edits are atomic.
    pub fn join(&mut self, id: &PanelId, target: &PanelId) -> Result<(), LayoutError> {
        self.edit_group(id, target, None)
    }

    /// Moves a visible panel into a new leaf after the visible target's group.
    ///
    /// # Errors
    /// Rejects missing/minimized keys, floating targets, or excessive tree depth.
    pub fn split(&mut self, id: &PanelId, target: &PanelId, axis: Axis) -> Result<(), LayoutError> {
        self.edit_group(id, target, Some(axis))
    }

    fn edit_group(
        &mut self,
        id: &PanelId,
        target: &PanelId,
        axis: Option<Axis>,
    ) -> Result<(), LayoutError> {
        let old = self.registered(id)?;
        if old.is_minimized() {
            return Err(LayoutError::Minimized(id.clone()));
        }
        let target_state = self.registered(target)?;
        if target_state.is_minimized() {
            return Err(LayoutError::Minimized(target.clone()));
        }
        let Placement::Docked(side) = target_state.placement() else {
            return Err(LayoutError::NotDocked(target.clone()));
        };
        if id == target {
            return Ok(());
        }
        let mut next = self.clone();
        next.detach_dock(id);
        let root = &mut next
            .roots
            .iter_mut()
            .find(|(s, _)| *s == side)
            .expect("target root")
            .1;
        if let Some(axis) = axis {
            root.split_after(id, target, axis);
        } else {
            root.group_mut(Some(target))
                .expect("target group")
                .push(id.clone());
        }
        let place = Placement::Docked(side);
        next.states.insert(id.clone(), PanelState::Visible(place));
        if old.placement() != place {
            next.windows.placed(id, old.placement(), place);
        }
        next.sync_group_order();
        next.validate_docks()?;
        next.raise(id);
        *self = next;
        Ok(())
    }

    /// Replaces all dock roots atomically, including every minimized docked key.
    /// Regions omitted from `roots` retain their options and become empty.
    /// Tab order changes only at slots belonging to each supplied group.
    ///
    /// # Errors
    /// Rejects duplicate sides/keys, missing or extra docked keys, empty nodes,
    /// nonpositive or mismatched sizes, and depth beyond [`MAX_DOCK_DEPTH`].
    pub fn replace_docks(
        &mut self,
        roots: Vec<(DockSide, DockNode, RegionOptions)>,
    ) -> Result<(), LayoutError> {
        let mut next = self.clone();
        next.roots.clear();
        for (side, node, options) in roots {
            if next.root(side).is_some() {
                return Err(LayoutError::InvalidDock("duplicate dock region"));
            }
            next.set_region(side, options)?;
            next.roots.push((side, node));
        }
        next.canonicalize_roots();
        next.validate_docks()?;
        for (side, root) in &next.roots {
            let mut groups = Vec::new();
            root.groups(&mut groups);
            for id in groups.into_iter().flatten() {
                let old = next.states[&id];
                let place = Placement::Docked(*side);
                if old.placement() != place {
                    next.windows.placed(&id, old.placement(), place);
                }
                next.states.insert(
                    id,
                    if old.is_minimized() {
                        PanelState::Minimized(place)
                    } else {
                        PanelState::Visible(place)
                    },
                );
            }
        }
        next.sync_group_order();
        *self = next;
        Ok(())
    }

    /// Adjusts one split's sizes. `path` indexes split children from the root;
    /// an empty path selects the root split. Sizes use positive logical points.
    ///
    /// # Errors
    /// Rejects nonexistent paths, tab leaves, wrong lengths, and zero sizes.
    pub fn set_split_sizes(
        &mut self,
        side: DockSide,
        path: &[usize],
        sizes: Vec<Option<u32>>,
    ) -> Result<(), LayoutError> {
        let mut node = self
            .roots
            .iter_mut()
            .find(|(s, _)| *s == side)
            .map(|(_, node)| node)
            .ok_or(LayoutError::InvalidDock("missing dock region"))?;
        for index in path {
            let DockNode::Split { children, .. } = node else {
                return Err(LayoutError::InvalidDock("path is not a split"));
            };
            node = children
                .get_mut(*index)
                .ok_or(LayoutError::InvalidDock("invalid split path"))?;
        }
        let DockNode::Split {
            children,
            sizes: current,
            ..
        } = node
        else {
            return Err(LayoutError::InvalidDock("path is not a split"));
        };
        if sizes.len() != children.len() || sizes.contains(&Some(0)) {
            return Err(LayoutError::InvalidDock("invalid split sizes"));
        }
        *current = sizes;
        Ok(())
    }

    pub(crate) fn validate_docks(&self) -> Result<(), LayoutError> {
        let mut keys = BTreeSet::new();
        let mut sides = Vec::new();
        for (side, root) in &self.roots {
            if sides.contains(side) {
                return Err(LayoutError::InvalidDock("duplicate dock region"));
            }
            sides.push(*side);
            root.validate(1, &mut keys)?;
        }
        let expected: BTreeSet<_> = self
            .states
            .iter()
            .filter(|(_, state)| matches!(state.placement(), Placement::Docked(_)))
            .map(|(id, _)| id.clone())
            .collect();
        if keys != expected {
            return Err(LayoutError::InvalidDock(
                "tree keys must equal all docked panel keys",
            ));
        }
        if self.regions.iter().any(|options| options.size == 0) {
            return Err(LayoutError::InvalidDock("region size must be positive"));
        }
        Ok(())
    }

    #[cfg(feature = "serde")]
    pub(crate) fn validate_snapshot_docks(&self) -> Result<(), LayoutError> {
        self.validate_docks()?;
        for (side, root) in &self.roots {
            let mut groups = Vec::new();
            root.groups(&mut groups);
            for group in groups {
                if group
                    .iter()
                    .any(|id| self.states[id].placement() != Placement::Docked(*side))
                {
                    return Err(LayoutError::InvalidDock(
                        "tree region disagrees with placement",
                    ));
                }
                let ordered: Vec<_> = self
                    .order
                    .iter()
                    .filter(|id| group.contains(id))
                    .cloned()
                    .collect();
                if ordered != group {
                    return Err(LayoutError::InvalidDock(
                        "tree tab order disagrees with panel order",
                    ));
                }
            }
        }
        Ok(())
    }

    pub(crate) fn detach_dock(&mut self, id: &PanelId) {
        self.roots = std::mem::take(&mut self.roots)
            .into_iter()
            .filter_map(|(side, node)| node.remove(id).map(|node| (side, node)))
            .collect();
    }

    pub(crate) fn attach_dock(&mut self, id: &PanelId, side: DockSide) {
        let selected = self
            .activation
            .iter()
            .rev()
            .find(|id| self.root(side).is_some_and(|root| root.contains(id)))
            .cloned();
        if let Some((_, root)) = self.roots.iter_mut().find(|(s, _)| *s == side) {
            root.group_mut(selected.as_ref())
                .expect("nonempty root")
                .push(id.clone());
        } else {
            self.roots.push((side, DockNode::Tabs(vec![id.clone()])));
        }
        self.canonicalize_roots();
        self.reorder_docks();
    }

    pub(crate) fn canonicalize_roots(&mut self) {
        self.roots.sort_by_key(|(side, _)| side_index(*side));
    }

    pub(crate) fn reorder_docks(&mut self) {
        for (_, root) in &mut self.roots {
            root.reorder(&self.order);
        }
    }

    fn sync_group_order(&mut self) {
        let mut groups = Vec::new();
        for (_, root) in &self.roots {
            root.groups(&mut groups);
        }
        for group in groups {
            let mut ids = group.iter();
            for slot in &mut self.order {
                if group.contains(slot) {
                    *slot = ids.next().expect("same key set").clone();
                }
            }
        }
    }
}

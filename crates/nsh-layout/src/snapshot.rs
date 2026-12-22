//! Persist only layout metadata. Validate every index before accepting it.
use crate::{
    DockNode, DockSide, Layout, PanelId, PanelState, Placement, RegionOptions, window::WindowState,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct V1 {
    version: u32,
    panels: Vec<(PanelId, PanelState)>,
    activation: Vec<PanelId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct V2 {
    version: u32,
    panels: Vec<(PanelId, PanelState)>,
    activation: Vec<PanelId>,
    roots: Vec<(DockSide, DockNode)>,
    regions: [RegionOptions; 4],
    windows: WindowState,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Snapshot {
    V2(V2),
    V1(V1),
}

#[derive(Serialize)]
struct Saved<'a> {
    version: u32,
    panels: Vec<(&'a PanelId, PanelState)>,
    activation: &'a [PanelId],
    roots: &'a [(DockSide, DockNode)],
    regions: &'a [RegionOptions; 4],
    windows: &'a WindowState,
}

impl Serialize for Layout {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Saved {
            version: 2,
            panels: self.iter().collect(),
            activation: &self.activation,
            roots: &self.roots,
            regions: &self.regions,
            windows: &self.windows,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Layout {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let snapshot = Snapshot::deserialize(deserializer)?;
        let mut layout = Layout::new();
        let (panels, activation, legacy) = match snapshot {
            Snapshot::V1(snapshot) => {
                if snapshot.version != 1 {
                    return Err(D::Error::custom("unsupported layout version"));
                }
                (snapshot.panels, snapshot.activation, true)
            }
            Snapshot::V2(snapshot) => {
                if snapshot.version != 2 {
                    return Err(D::Error::custom("unsupported layout version"));
                }
                layout.roots = snapshot.roots;
                layout.regions = snapshot.regions;
                layout.windows = snapshot.windows;
                (snapshot.panels, snapshot.activation, false)
            }
        };
        let mut visible = BTreeSet::new();
        for (id, state) in panels {
            if layout.states.insert(id.clone(), state).is_some() {
                return Err(D::Error::custom("duplicate panel ID"));
            }
            if !state.is_minimized() {
                visible.insert(id.clone());
            }
            layout.order.push(id);
        }
        for id in activation {
            let key = visible
                .take(&id)
                .ok_or_else(|| D::Error::custom("invalid activation order"))?;
            layout.activation.push(key);
        }
        if !visible.is_empty() {
            return Err(D::Error::custom("activation order omits a visible panel"));
        }
        if legacy {
            for side in crate::docks::SIDES {
                let ids: Vec<_> = layout
                    .iter()
                    .filter(|(_, state)| state.placement() == Placement::Docked(side))
                    .map(|(id, _)| id.clone())
                    .collect();
                if !ids.is_empty() {
                    layout.roots.push((side, DockNode::Tabs(ids)));
                }
            }
        }
        layout.validate_snapshot_docks().map_err(D::Error::custom)?;
        layout.windows.validate(&layout).map_err(D::Error::custom)?;
        layout.canonicalize_roots();
        Ok(layout)
    }
}

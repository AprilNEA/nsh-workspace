//! Persist only the layout. Validate every index when rebuilding it.
use crate::{Layout, PanelId, PanelState};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use std::collections::BTreeSet;

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot<I, A> {
    version: u32,
    panels: Vec<(I, PanelState)>,
    activation: A,
}

impl Serialize for Layout {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Snapshot {
            version: VERSION,
            panels: self.iter().collect(),
            activation: &self.activation,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Layout {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let snapshot = Snapshot::<PanelId, Vec<PanelId>>::deserialize(deserializer)?;
        if snapshot.version != VERSION {
            return Err(D::Error::custom("unsupported layout version"));
        }
        let mut layout = Layout::new();
        let mut visible = BTreeSet::new();
        for (id, state) in snapshot.panels {
            if layout.states.insert(id.clone(), state).is_some() {
                return Err(D::Error::custom("duplicate panel ID"));
            }
            if !state.is_minimized() {
                visible.insert(id.clone());
            }
            layout.order.push(id);
        }
        for id in snapshot.activation {
            let key = visible
                .take(&id)
                .ok_or_else(|| D::Error::custom("invalid activation order"))?;
            layout.activation.push(key);
        }
        if !visible.is_empty() {
            return Err(D::Error::custom("activation order omits a visible panel"));
        }
        Ok(layout)
    }
}

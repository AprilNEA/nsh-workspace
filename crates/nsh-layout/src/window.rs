//! Window presentation augments placement; zoom never destroys a dock slot.
use crate::{Layout, LayoutError, PanelId, PanelState, Placement, Rect};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub(crate) struct WindowState {
    #[cfg_attr(feature = "serde", serde(deserialize_with = "unique_ids"))]
    maximized: BTreeSet<PanelId>,
    #[cfg_attr(feature = "serde", serde(deserialize_with = "unique_ids"))]
    topmost: BTreeSet<PanelId>,
    // Only detached history is stored here. Live floating bounds are in Placement.
    #[cfg_attr(feature = "serde", serde(with = "saved_bounds"))]
    detached: BTreeMap<PanelId, Rect>,
}

impl WindowState {
    pub(crate) fn remove(&mut self, id: &PanelId) {
        self.maximized.remove(id);
        self.topmost.remove(id);
        self.detached.remove(id);
    }

    pub(crate) fn placed(&mut self, id: &PanelId, old: Placement, new: Placement) {
        self.maximized.remove(id);
        match new {
            Placement::Docked(_) => {
                self.topmost.remove(id);
                if let Placement::Floating(bounds) = old {
                    self.detached.insert(id.clone(), bounds);
                }
            }
            Placement::Floating(_) => {
                self.detached.remove(id);
            }
        }
    }

    #[cfg(feature = "serde")]
    pub(crate) fn validate(&self, layout: &Layout) -> Result<(), &'static str> {
        if self.maximized.iter().any(|id| layout.state(id).is_none()) {
            return Err("unknown maximized panel");
        }
        if self.topmost.iter().any(|id| {
            !matches!(
                layout.state(id).map(PanelState::placement),
                Some(Placement::Floating(_))
            )
        }) {
            return Err("only floating panels can be topmost");
        }
        if self.detached.keys().any(|id| {
            !matches!(
                layout.state(id).map(PanelState::placement),
                Some(Placement::Docked(_))
            )
        }) {
            return Err("only docked panels can retain detached bounds");
        }
        Ok(())
    }
}

impl Layout {
    /// Zooms a visible panel without disturbing its position, group or floating bounds.
    ///
    /// # Errors
    /// Unknown and minimized panels cannot be activated.
    pub fn maximize(&mut self, id: &PanelId) -> Result<(), LayoutError> {
        self.activate(id)?;
        self.windows.maximized.insert(id.clone());
        Ok(())
    }

    /// Clears zoom without changing activation or restoring a minimized panel.
    ///
    /// # Errors
    /// Fails if the panel is not registered.
    pub fn unmaximize(&mut self, id: &PanelId) -> Result<(), LayoutError> {
        self.registered(id)?;
        self.windows.maximized.remove(id);
        Ok(())
    }

    /// Whether the panel should fill the surface when active, even after a restore.
    pub fn is_maximized(&self, id: &PanelId) -> bool {
        self.windows.maximized.contains(id)
    }

    /// The single panel covering the surface now, if any. Render it instead of
    /// the normal hosts; switching away exposes the underlying arrangement.
    pub fn maximized(&self) -> Option<&PanelId> {
        self.active().filter(|id| self.is_maximized(id))
    }

    /// Selects the floating paint layer without affecting focus or activation order.
    ///
    /// # Errors
    /// Fails for absent or docked panels.
    pub fn set_always_on_top(&mut self, id: &PanelId, enabled: bool) -> Result<(), LayoutError> {
        if !matches!(self.registered(id)?.placement(), Placement::Floating(_)) {
            return Err(LayoutError::NotFloating(id.clone()));
        }
        if enabled {
            self.windows.topmost.insert(id.clone());
        } else {
            self.windows.topmost.remove(id);
        }
        Ok(())
    }

    /// True for a floating window in the upper paint layer, including while minimized.
    pub fn is_always_on_top(&self, id: &PanelId) -> bool {
        self.windows.topmost.contains(id)
    }

    /// Current floating bounds or the last bounds before docking, if known.
    pub fn last_floating(&self, id: &PanelId) -> Option<Rect> {
        match self.state(id)?.placement() {
            Placement::Floating(rect) => Some(rect),
            Placement::Docked(_) => self.windows.detached.get(id).copied(),
        }
    }

    /// Updates all current and remembered floating bounds without changing any
    /// stacking, group, visibility or zoom state. Useful for fitting a viewport.
    pub fn map_floating_bounds(&mut self, mut map: impl FnMut(Rect) -> Rect) {
        for state in self.states.values_mut() {
            if let Placement::Floating(rect) = state.placement() {
                let placement = Placement::Floating(map(rect));
                *state = if state.is_minimized() {
                    PanelState::Minimized(placement)
                } else {
                    PanelState::Visible(placement)
                };
            }
        }
        for rect in self.windows.detached.values_mut() {
            *rect = map(*rect);
        }
    }

    /// Appends panels absent from a saved layout, preserving both live orders.
    /// New dock tabs join the destination region's selected group. The saved
    /// visible panels retain activation priority over all additions.
    pub fn import_missing(&mut self, source: &Self) {
        let mut additions: Vec<_> = source
            .activation
            .iter()
            .filter(|id| !self.states.contains_key(*id))
            .cloned()
            .collect();
        let saved_count = self.activation.len();
        for (id, state) in source.iter() {
            if self.states.contains_key(id) {
                continue;
            }
            self.insert(id.clone(), state.placement())
                .expect("key was checked absent");
            if state.is_minimized() {
                self.minimize(id).expect("just inserted panel");
            }
            if source.is_maximized(id) {
                self.windows.maximized.insert(id.clone());
            }
            if source.is_always_on_top(id) {
                self.windows.topmost.insert(id.clone());
            }
            if let Some(rect) = source.windows.detached.get(id) {
                self.windows.detached.insert(id.clone(), *rect);
            }
        }
        self.activation.truncate(saved_count);
        additions.append(&mut self.activation);
        self.activation = additions;
    }
}

#[cfg(feature = "serde")]
fn unique_ids<'de, D: serde::Deserializer<'de>>(decoder: D) -> Result<BTreeSet<PanelId>, D::Error> {
    use serde::{Deserialize, de::Error};
    let values = Vec::<PanelId>::deserialize(decoder)?;
    let count = values.len();
    let ids = BTreeSet::from_iter(values);
    if ids.len() != count {
        return Err(D::Error::custom("duplicate window ID"));
    }
    Ok(ids)
}

#[cfg(feature = "serde")]
mod saved_bounds {
    use super::{BTreeMap, PanelId, Rect};
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub(super) fn serialize<S: Serializer>(
        bounds: &BTreeMap<PanelId, Rect>,
        encoder: S,
    ) -> Result<S::Ok, S::Error> {
        encoder.collect_seq(bounds.iter())
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        decoder: D,
    ) -> Result<BTreeMap<PanelId, Rect>, D::Error> {
        let values = Vec::<(PanelId, Rect)>::deserialize(decoder)?;
        let count = values.len();
        let bounds = BTreeMap::from_iter(values);
        if bounds.len() != count {
            return Err(D::Error::custom("duplicate remembered bounds"));
        }
        Ok(bounds)
    }
}

//! Reconcile identities after decoding a structurally valid layout.
use crate::{Layout, LayoutError, PanelId, Workspace};

/// How to handle saved keys that no longer match the live application.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum RestoreMode {
    /// Require exactly the live set of panels.
    #[default]
    Strict,
    /// Keep current additions, but reject references to closed or unknown panels.
    Merge,
    /// Also discard obsolete entries. An unrelated snapshot is a no-op.
    BestEffort,
}

/// Differences between a valid snapshot and the current sessions.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[must_use]
pub struct RestoreReport {
    /// Obsolete keys discarded in snapshot order.
    pub ignored: Vec<PanelId>,
    /// Live panels not in the snapshot, in current tab order.
    pub added: Vec<PanelId>,
}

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
    /// The application did not register this preset.
    #[error("unknown layout preset `{0}`")]
    UnknownPreset(String),
    /// The reconciled arrangement is not permitted.
    #[error(transparent)]
    Rejected(#[from] LayoutError),
}

impl<T> Workspace<T> {
    /// Restores an exact set of keys without replacing sessions.
    ///
    /// # Errors
    /// Mismatched keys and policy violations reject the entire change.
    pub fn restore_layout(&mut self, next: Layout) -> Result<(), RestoreError> {
        self.restore_with(next, RestoreMode::Strict).map(|_| ())
    }

    /// Restores a validated arrangement and reports identity differences. The
    /// snapshot determines shared groups and focus. New dock tabs are appended
    /// to the default group of their current side, below saved panels in MRU.
    ///
    /// # Errors
    /// Disallowed membership differences and policy violations are atomic errors.
    pub fn restore_with(
        &mut self,
        mut next: Layout,
        mode: RestoreMode,
    ) -> Result<RestoreReport, RestoreError> {
        let mut report = RestoreReport::default();
        for (id, _) in next.iter() {
            if self.session(id).is_none() {
                if mode != RestoreMode::BestEffort {
                    return Err(RestoreError::Unknown(id.clone()));
                }
                report.ignored.push(id.clone());
            }
        }
        for id in &report.ignored {
            next.remove(id);
        }
        for (id, _) in self.layout.iter() {
            if next.state(id).is_none() {
                if mode == RestoreMode::Strict {
                    return Err(RestoreError::Missing(id.clone()));
                }
                report.added.push(id.clone());
            }
        }
        if next.is_empty() && !report.added.is_empty() {
            return Ok(report);
        }
        if !report.added.is_empty() {
            next.import_missing(&self.layout);
        }
        self.accept(next)?;
        Ok(report)
    }

    /// Saves or replaces a named arrangement in memory. This does not copy sessions.
    pub fn save_preset(&mut self, name: impl Into<String>) {
        self.presets.insert(name.into(), self.layout.clone());
    }

    /// Named layouts in lexical order. Serialize individual values to persist them.
    pub fn presets(&self) -> impl ExactSizeIterator<Item = (&str, &Layout)> {
        self.presets
            .iter()
            .map(|(name, layout)| (name.as_str(), layout))
    }

    /// Removes a preset without affecting the current arrangement.
    pub fn remove_preset(&mut self, name: &str) -> Option<Layout> {
        self.presets.remove(name)
    }

    /// Applies a named layout as one undo step.
    ///
    /// # Errors
    /// Fails for unknown names or if [`Self::restore_with`] rejects the saved layout.
    pub fn load_preset(
        &mut self,
        name: &str,
        mode: RestoreMode,
    ) -> Result<RestoreReport, RestoreError> {
        let layout = self
            .presets
            .get(name)
            .ok_or_else(|| RestoreError::UnknownPreset(name.to_owned()))?;
        self.restore_with(layout.clone(), mode)
    }
}

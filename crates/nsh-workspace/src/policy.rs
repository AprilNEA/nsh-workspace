//! Check the effect of edits, not just the UI action that initiated them.
use crate::{
    ClosePolicy, DockNode, DockSide, Layout, LayoutError, PanelAction, PanelId, PanelPolicy,
    Placement, Workspace,
};

/// The host's response to a possible confirmation requirement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CloseIntent {
    /// Ask without discarding unsaved changes.
    Request,
    /// The host has confirmed discarding the current session.
    Confirmed,
}

/// Why the workspace kept a session alive.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum CloseError {
    /// No session exists for this key.
    #[error("unknown panel `{0}`")]
    Unknown(PanelId),
    /// The application must prompt before trying again.
    #[error("closing `{0}` requires confirmation")]
    ConfirmationRequired(PanelId),
    /// Confirmation cannot override the policy.
    #[error("closing `{0}` is disabled")]
    Denied(PanelId),
}

// A fixed tab keeps its ordinal and split path. Other tabs can still join after it.
fn slot(layout: &Layout, side: DockSide, id: &PanelId) -> Vec<usize> {
    fn find(node: &DockNode, id: &PanelId, path: &mut Vec<usize>) -> bool {
        match node {
            DockNode::Tabs(ids) => {
                let Some(pos) = ids.iter().position(|key| key == id) else {
                    return false;
                };
                path.push(pos);
                true
            }
            DockNode::Split { children, .. } => {
                for (index, child) in children.iter().enumerate() {
                    path.push(index);
                    if find(child, id, path) {
                        return true;
                    }
                    path.pop();
                }
                false
            }
        }
    }
    let mut path = Vec::new();
    if let Some(node) = layout.root(side) {
        find(node, id, &mut path);
    }
    path
}

impl<T> Workspace<T> {
    /// Effective session policy. Rules are never restored from a snapshot.
    pub fn policy(&self, id: &PanelId) -> Option<PanelPolicy> {
        self.session(id)
            .map(|_| self.policies.get(id).copied().unwrap_or_default())
    }

    /// Sets live rules and invalidates outdated layout history if they changed.
    /// To pin a tab in place deny [`PanelAction::Move`]; deny close separately.
    ///
    /// # Errors
    /// Returns [`LayoutError::Unknown`] if the session is absent.
    pub fn set_policy(&mut self, id: &PanelId, policy: PanelPolicy) -> Result<(), LayoutError> {
        let current = self
            .policy(id)
            .ok_or_else(|| LayoutError::Unknown(id.clone()))?;
        if current != policy {
            if policy == PanelPolicy::default() {
                self.policies.remove(id);
            } else {
                self.policies.insert(id.clone(), policy);
            }
            self.reset_edits();
        }
        Ok(())
    }

    /// Closes the current session and returns ownership. No other operation releases it.
    ///
    /// # Errors
    /// Unknown, protected or unconfirmed sessions are untouched. Recheck the live
    /// session in the application before confirming an asynchronous prompt.
    pub fn try_close(&mut self, id: &PanelId, intent: CloseIntent) -> Result<T, CloseError> {
        let policy = self
            .policy(id)
            .ok_or_else(|| CloseError::Unknown(id.clone()))?;
        match (policy.close(), intent) {
            (ClosePolicy::Deny, _) => return Err(CloseError::Denied(id.clone())),
            (ClosePolicy::Confirm, CloseIntent::Request) => {
                return Err(CloseError::ConfirmationRequired(id.clone()));
            }
            _ => {}
        }
        let session = self
            .sessions
            .close(id)
            .ok_or_else(|| CloseError::Unknown(id.clone()))?;
        self.layout.remove(id);
        self.policies.remove(id);
        self.focus.forget(id);
        self.reset_edits();
        Ok(session)
    }

    pub(super) fn check_permissions(&self, next: &Layout) -> Result<(), LayoutError> {
        use PanelAction::*;
        for (id, policy) in &self.policies {
            let require = |action| {
                if policy.allows(action) {
                    Ok(())
                } else {
                    Err(LayoutError::Denied(id.clone(), action))
                }
            };
            let before = self
                .layout
                .state(id)
                .ok_or_else(|| LayoutError::Unknown(id.clone()))?;
            let after = next
                .state(id)
                .ok_or_else(|| LayoutError::Unknown(id.clone()))?;
            if !before.is_minimized() && after.is_minimized() {
                require(Minimize)?;
            }
            if !self.layout.is_maximized(id) && next.is_maximized(id) {
                require(Maximize)?;
            }
            if self.layout.is_always_on_top(id) != next.is_always_on_top(id) {
                require(Pin)?;
            }
            match (before.placement(), after.placement()) {
                (Placement::Floating(a), Placement::Floating(b)) => {
                    if (a.x(), a.y()) != (b.x(), b.y()) {
                        require(Move)?;
                    }
                    if (a.width(), a.height()) != (b.width(), b.height()) {
                        require(Resize)?;
                    }
                }
                (Placement::Docked(side), Placement::Docked(other)) if side == other => {
                    if (!policy.allows(Move) || !policy.allows(Dock))
                        && slot(&self.layout, side, id) != slot(next, side, id)
                    {
                        require(Move)?;
                        require(Dock)?;
                    }
                }
                (_, Placement::Docked(_)) => {
                    require(Move)?;
                    require(Dock)?;
                }
                (_, Placement::Floating(_)) => {
                    require(Move)?;
                    require(Float)?;
                }
            }
        }
        Ok(())
    }
}

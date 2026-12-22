//! Application-owned capabilities. A layout must never grant itself permissions.
use std::fmt;

/// How the host should handle a request to close a session.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ClosePolicy {
    /// The session can be released immediately.
    #[default]
    Allow,
    /// Ask the user before releasing the session, e.g. for an unsaved document.
    Confirm,
    /// Keep the session open even if the caller offers confirmation.
    Deny,
}

/// An operation that can be restricted independently for each live panel.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum PanelAction {
    /// Change hosts, position or tab order.
    Move,
    /// Create or change a dock placement.
    Dock,
    /// Detach from a dock.
    Float,
    /// Change floating dimensions.
    Resize,
    /// Hide without releasing the session.
    Minimize,
    /// Fill the surface without changing the underlying placement.
    Maximize,
    /// Keep a window above other windows or pin a tab in place.
    Pin,
}

impl fmt::Display for PanelAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Move => "move",
            Self::Dock => "dock",
            Self::Float => "float",
            Self::Resize => "resize",
            Self::Minimize => "minimize",
            Self::Maximize => "maximize",
            Self::Pin => "pin",
        })
    }
}

/// Per-session rules. Defaults permit all actions and immediate close.
///
/// Set the policy from live application state, not from a saved layout.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PanelPolicy {
    denied: u16,
    close: ClosePolicy,
}

impl PanelPolicy {
    /// Returns a policy with the given close requirement.
    #[must_use]
    pub const fn with_close(mut self, close: ClosePolicy) -> Self {
        self.close = close;
        self
    }

    /// Disables an operation on this panel.
    #[must_use]
    pub const fn deny(mut self, action: PanelAction) -> Self {
        self.denied |= 1 << action as u16;
        self
    }

    /// Explicitly enables an operation again.
    #[must_use]
    pub const fn allow(mut self, action: PanelAction) -> Self {
        self.denied &= !(1 << action as u16);
        self
    }

    /// Whether an operation is permitted. Cross-host moves also require `Move`.
    pub const fn allows(self, action: PanelAction) -> bool {
        self.denied & (1 << action as u16) == 0
    }

    /// Returns the current close requirement.
    pub const fn close(self) -> ClosePolicy {
        self.close
    }
}

//! Logical focus only. The application resolves a child token after mounting a view.
use crate::{LayoutError, PanelId, Workspace};
use std::collections::BTreeMap;

/// Direction within a visible tab group or a most-recent-first switcher.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    /// Advance, wrapping at the end.
    Next,
    /// Go back, wrapping at the beginning.
    Previous,
}

/// A stable panel key and optional application-defined child identifier.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FocusTarget<'a> {
    /// The active panel to focus after mounting.
    pub panel: &'a PanelId,
    /// Last known control within it, not an OS handle or a serialized selector.
    pub child: Option<&'a str>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct Focus {
    children: BTreeMap<PanelId, String>,
    ring: Vec<PanelId>,
}

impl Focus {
    pub(super) fn end_cycle(&mut self) {
        self.ring.clear();
    }
    pub(super) fn forget(&mut self, id: &PanelId) {
        self.children.remove(id);
    }
}

fn adjacent<'a>(
    ids: &'a [PanelId],
    current: &PanelId,
    direction: Direction,
) -> Option<&'a PanelId> {
    let index = ids.iter().position(|id| id == current)?;
    match direction {
        Direction::Next => ids.get(index + 1).or_else(|| ids.first()),
        Direction::Previous => ids[..index].last().or_else(|| ids.last()),
    }
}

impl<T> Workspace<T> {
    /// Remembers a logical focus token for a live panel. `None` clears it.
    ///
    /// # Errors
    /// Fails if the session is absent. Tokens are never saved with layouts.
    pub fn remember_focus(&mut self, id: &PanelId, child: Option<&str>) -> Result<(), LayoutError> {
        if self.session(id).is_none() {
            return Err(LayoutError::Unknown(id.clone()));
        }
        if let Some(child) = child {
            self.focus.children.insert(id.clone(), child.to_owned());
        } else {
            self.focus.forget(id);
        }
        Ok(())
    }

    /// Returns a focus hint, not a request to override an ongoing IME composition.
    pub fn focus_target(&self) -> Option<FocusTarget<'_>> {
        let panel = self.layout.active()?;
        Some(FocusTarget {
            panel,
            child: self.focus.children.get(panel).map(String::as_str),
        })
    }

    /// Cycles through a frozen MRU list, skipping minimized panels. Call
    /// [`Self::end_cycle`] on modifier release to start a fresh list next time.
    pub fn cycle(&mut self, direction: Direction) -> Option<&PanelId> {
        let current = self.layout.active()?;
        if self.focus.ring.is_empty() {
            self.focus
                .ring
                .extend(self.layout.visible().rev().map(|(id, _)| id.clone()));
        }
        let target = adjacent(&self.focus.ring, current, direction)?;
        self.layout.activate(target).ok()?;
        self.layout.active()
    }

    /// Releases the switcher list. Normal activation or layout changes also end it.
    pub fn end_cycle(&mut self) {
        self.focus.end_cycle();
    }

    /// Selects a neighboring visible tab in the active leaf. Returns `None` for a window.
    pub fn cycle_tab(&mut self, direction: Direction) -> Option<&PanelId> {
        let active = self.layout.active()?;
        let ids: Vec<_> = self
            .layout
            .group(active)?
            .iter()
            .filter(|id| self.layout.state(id).is_some_and(|s| !s.is_minimized()))
            .cloned()
            .collect();
        self.activate(adjacent(&ids, active, direction)?).ok()?;
        self.layout.active()
    }
}

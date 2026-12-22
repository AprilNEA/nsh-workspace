//! History contains layouts, never sessions. Changing membership starts a new epoch.
use crate::{Layout, Workspace};
use std::collections::VecDeque;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct History {
    limit: usize,
    past: VecDeque<Layout>,
    future: Vec<Layout>,
    start: Option<Layout>,
}

impl Default for History {
    fn default() -> Self {
        Self {
            limit: 32,
            past: VecDeque::new(),
            future: Vec::new(),
            start: None,
        }
    }
}

impl History {
    pub(super) fn record(&mut self, previous: Layout) {
        if self.start.is_some() {
            return;
        }
        self.future.clear();
        if self.limit > 0 {
            if self.past.len() == self.limit {
                self.past.pop_front();
            }
            self.past.push_back(previous);
        }
    }

    pub(super) fn for_each_mut(&mut self, f: impl FnMut(&mut Layout)) {
        self.past
            .iter_mut()
            .chain(&mut self.future)
            .chain(&mut self.start)
            .for_each(f);
    }
}

impl<T> Workspace<T> {
    pub(super) fn history_in_progress(&self) -> bool {
        self.history.start.is_some()
    }

    pub(super) fn reset_edits(&mut self) {
        self.history.past.clear();
        self.history.future.clear();
        self.history.start = None;
        self.focus.end_cycle();
    }

    /// Changes the undo budget, clearing previous history and ending any batch.
    /// Use zero to disable undo while keeping gesture cancellation available.
    pub fn set_history_limit(&mut self, limit: usize) {
        self.history.limit = limit;
        self.reset_edits();
    }

    /// Begins a group of live edits. Returns false instead of nesting batches.
    /// Changing membership or policy discards the checkpoint, retaining live edits.
    pub fn begin_edit(&mut self) -> bool {
        if self.history.start.is_some() {
            return false;
        }
        self.history.start = Some(self.layout.clone());
        true
    }

    /// Ends an active batch as one undo step. No-op batches preserve redo.
    pub fn commit_edit(&mut self) -> bool {
        let Some(before) = self.history.start.take() else {
            return false;
        };
        if self.layout != before {
            self.history.record(before);
        }
        true
    }

    /// Abandons an active batch, preserving application edits and prior history.
    pub fn cancel_edit(&mut self) -> bool {
        let Some(before) = self.history.start.take() else {
            return false;
        };
        self.layout = before;
        self.focus.end_cycle();
        true
    }

    /// True when a previous arrangement can be restored now.
    pub fn can_undo(&self) -> bool {
        self.history.start.is_none()
            && self
                .history
                .past
                .back()
                .is_some_and(|next| self.check_permissions(next).is_ok())
    }

    /// True when an undone arrangement can be reapplied now.
    pub fn can_redo(&self) -> bool {
        self.history.start.is_none()
            && self
                .history
                .future
                .last()
                .is_some_and(|next| self.check_permissions(next).is_ok())
    }

    /// Restores one layout, never changing sessions. Unavailable during a batch.
    pub fn undo(&mut self) -> bool {
        if !self.can_undo() {
            return false;
        }
        let Some(previous) = self.history.past.pop_back() else {
            return false;
        };
        self.history
            .future
            .push(std::mem::replace(&mut self.layout, previous));
        self.focus.end_cycle();
        true
    }

    /// Reapplies one layout. A new layout edit invalidates this branch.
    pub fn redo(&mut self) -> bool {
        if !self.can_redo() {
            return false;
        }
        let Some(next) = self.history.future.pop() else {
            return false;
        };
        self.history
            .past
            .push_back(std::mem::replace(&mut self.layout, next));
        self.focus.end_cycle();
        true
    }
}

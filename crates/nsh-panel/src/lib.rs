#![doc = include_str!("../README.md")]

mod policy;
pub use policy::{ClosePolicy, PanelAction, PanelPolicy};

use std::{
    borrow::Borrow,
    collections::{BTreeMap, btree_map::Entry},
    fmt,
    str::FromStr,
    sync::Arc,
};
use thiserror::Error;

/// An immutable application key, independent of a panel's title or position.
/// Clones share one allocation. Equality is case-sensitive and uses the exact key.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "String"))]
pub struct PanelId(Arc<str>);

#[cfg(feature = "serde")]
impl serde::Serialize for PanelId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// The key is empty, has surrounding whitespace or contains a control character.
#[derive(Clone, Copy, Debug, Error, Eq, PartialEq)]
#[error("panel IDs must be nonempty with no surrounding whitespace or control characters")]
pub struct InvalidPanelId;

impl PanelId {
    /// Creates a key without normalizing or trimming it.
    ///
    /// # Errors
    /// Returns [`InvalidPanelId`] for an ambiguous or empty key.
    pub fn new(key: impl AsRef<str>) -> Result<Self, InvalidPanelId> {
        let key = key.as_ref();
        if key.is_empty() || key.trim() != key || key.chars().any(char::is_control) {
            return Err(InvalidPanelId);
        }
        Ok(Self(Arc::from(key)))
    }

    /// The key as supplied by the caller.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PanelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Borrow<str> for PanelId {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl FromStr for PanelId {
    type Err = InvalidPanelId;
    fn from_str(key: &str) -> Result<Self, Self::Err> {
        Self::new(key)
    }
}

impl TryFrom<String> for PanelId {
    type Error = InvalidPanelId;
    fn try_from(key: String) -> Result<Self, Self::Error> {
        Self::new(key)
    }
}

/// Live sessions keyed by panel ID. Deliberately not serializable.
///
/// Use an application enum for different kinds of panels. Nothing requires `T`
/// to implement `Clone`, `Default`, `Send` or a rendering trait.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Panels<T>(BTreeMap<PanelId, T>);

impl<T> Default for Panels<T> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<T> Panels<T> {
    /// Starts with no live sessions.
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens a session. Existing sessions are never replaced.
    ///
    /// # Errors
    /// Returns the unused session to the caller if the key is already open.
    pub fn open(&mut self, id: PanelId, session: T) -> Result<(), T> {
        match self.0.entry(id) {
            Entry::Occupied(_) => Err(session),
            Entry::Vacant(slot) => {
                slot.insert(session);
                Ok(())
            }
        }
    }

    /// Reads a session without changing activation or placement.
    pub fn get(&self, id: &PanelId) -> Option<&T> {
        self.0.get(id)
    }

    /// Edits a session in place, even while the corresponding view is absent.
    pub fn get_mut(&mut self, id: &PanelId) -> Option<&mut T> {
        self.0.get_mut(id)
    }

    /// Returns the key and session for an external renderer key, without allocating.
    pub fn lookup(&self, key: &str) -> Option<(&PanelId, &T)> {
        self.0.get_key_value(key)
    }

    /// Removes the session, returning ownership to the caller.
    pub fn close(&mut self, id: &PanelId) -> Option<T> {
        self.0.remove(id)
    }

    /// Registered keys in lexical order, independent of visibility.
    pub fn ids(&self) -> impl ExactSizeIterator<Item = &PanelId> {
        self.0.keys()
    }
}

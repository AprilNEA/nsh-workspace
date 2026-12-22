use std::num::NonZeroU32;
use thiserror::Error;

/// A rectangle must have positive width and height.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[error("width and height must both be positive")]
pub struct InvalidSize;

/// Logical points relative to a single application surface, not screen pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct Rect {
    x: i32,
    y: i32,
    width: NonZeroU32,
    height: NonZeroU32,
}

impl Rect {
    /// Creates a rectangle. Negative origins are allowed before fitting to a viewport.
    ///
    /// # Errors
    /// Returns [`InvalidSize`] if either extent is zero.
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Result<Self, InvalidSize> {
        match (NonZeroU32::new(width), NonZeroU32::new(height)) {
            (Some(width), Some(height)) => Ok(Self {
                x,
                y,
                width,
                height,
            }),
            _ => Err(InvalidSize),
        }
    }

    /// Left edge.
    pub const fn x(self) -> i32 {
        self.x
    }

    /// Top edge.
    pub const fn y(self) -> i32 {
        self.y
    }

    /// Horizontal extent.
    pub const fn width(self) -> u32 {
        self.width.get()
    }

    /// Vertical extent.
    pub const fn height(self) -> u32 {
        self.height.get()
    }
}

/// The center and the three edge regions supported by NSH DockArea.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum DockSide {
    /// Main content.
    #[default]
    Center,
    /// Leading physical edge.
    Left,
    /// Trailing physical edge.
    Right,
    /// Below the main content.
    Bottom,
}

/// Where a panel lives when it is shown.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case", deny_unknown_fields)
)]
pub enum Placement {
    /// A tab in a region.
    Docked(DockSide),
    /// An overlapping in-app window.
    Floating(Rect),
}

/// A panel has exactly one placement, including when hidden from both hosts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case", deny_unknown_fields)
)]
pub enum PanelState {
    /// Attached to a host (not necessarily the selected tab).
    Visible(Placement),
    /// Off the surface, with the previous placement retained for restore.
    Minimized(Placement),
}

impl PanelState {
    /// The placement to use now or on restoration.
    pub const fn placement(self) -> Placement {
        match self {
            Self::Visible(place) | Self::Minimized(place) => place,
        }
    }

    /// Whether the panel has no host until restored.
    pub const fn is_minimized(self) -> bool {
        matches!(self, Self::Minimized(_))
    }
}

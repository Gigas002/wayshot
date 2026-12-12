//! An output as plain values: what the compositor says about a monitor.

use std::fmt;

use crate::region::{LogicalRegion, Position, Size};
use crate::transform::Transform;

#[cfg(test)]
mod tests;

/// An output: its name and description, its mode, transform and scale, and where it is in
/// the layout.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct OutputInfo {
    /// The connector name (`DP-1`).
    pub name: String,
    /// The compositor's description (make, model).
    pub description: String,
    /// Its rotation or flip.
    pub transform: Transform,
    /// The integer scale clients draw at (`wl_output`'s), at least 1.
    pub scale: i32,
    /// The current mode's size in physical pixels, unrotated.
    pub physical_size: Size,
    /// Where it is and how big it is in the layout, in logical pixels.
    pub logical_region: LogicalRegion,
}

impl OutputInfo {
    /// The mode's size in physical pixels, unrotated.
    pub fn physical_size(&self) -> Size {
        self.physical_size
    }

    /// The size in the layout.
    pub fn logical_size(&self) -> Size {
        self.logical_region.inner.size
    }

    /// The top-left corner in the layout.
    pub fn logical_position(&self) -> Position {
        self.logical_region.inner.position
    }

    /// Physical pixels per logical pixel, from the mode and the logical size (fractional
    /// scales included), accounting for 90° and 270° transforms.
    pub fn pixel_scale(&self) -> f64 {
        self.transform
            .output_scale(self.physical_size, self.logical_size())
    }
}

impl fmt::Display for OutputInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.name, self.description)
    }
}

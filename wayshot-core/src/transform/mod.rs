//! Output orientation transforms, rotated dimensions, pixel mapping, and HiDPI scale.

use crate::region::Size;

#[cfg(test)]
mod tests;

/// The eight axis-aligned output orientations supported by Wayland (`wl_output::Transform`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Transform {
    /// No rotation or reflection.
    #[default]
    Normal,
    /// Rotated 90 degrees counter-clockwise.
    Rotate90,
    /// Rotated 180 degrees.
    Rotate180,
    /// Rotated 270 degrees counter-clockwise.
    Rotate270,
    /// Flipped horizontally.
    Flipped,
    /// Flipped horizontally, then rotated 90 degrees.
    Flipped90,
    /// Flipped horizontally, then rotated 180 degrees.
    Flipped180,
    /// Flipped horizontally, then rotated 270 degrees.
    Flipped270,
}

impl Transform {
    /// Whether this transform swaps width and height (90° or 270° rotation).
    pub fn is_quarter_turn(self) -> bool {
        matches!(
            self,
            Self::Rotate90 | Self::Rotate270 | Self::Flipped90 | Self::Flipped270
        )
    }

    /// Returns the dimensions of a frame of `size` after applying `self`.
    pub fn rotated_size(self, size: Size) -> Size {
        if self.is_quarter_turn() {
            Size {
                width: size.height,
                height: size.width,
            }
        } else {
            size
        }
    }

    /// Maps source pixel `(u, v)` in an unrotated frame of `size` to its destination `(x, y)`
    /// in the transformed image.
    pub fn map_pixel(self, u: u32, v: u32, size: Size) -> (u32, u32) {
        let Size { width, height } = size;
        match self {
            Self::Normal => (u, v),
            Self::Rotate90 => (height.saturating_sub(v).saturating_sub(1), u),
            Self::Rotate180 => (
                width.saturating_sub(u).saturating_sub(1),
                height.saturating_sub(v).saturating_sub(1),
            ),
            Self::Rotate270 => (v, width.saturating_sub(u).saturating_sub(1)),
            Self::Flipped => (width.saturating_sub(u).saturating_sub(1), v),
            Self::Flipped90 => (v, u),
            Self::Flipped180 => (u, height.saturating_sub(v).saturating_sub(1)),
            Self::Flipped270 => (
                height.saturating_sub(v).saturating_sub(1),
                width.saturating_sub(u).saturating_sub(1),
            ),
        }
    }

    /// Physical pixels per logical pixel for an output with unrotated mode `physical_size`
    /// and transformed `logical_size`. Returns `1.0` if `logical_size.height` is zero.
    pub fn output_scale(self, physical_size: Size, logical_size: Size) -> f64 {
        if logical_size.height == 0 {
            return 1.0;
        }
        let physical_height = if self.is_quarter_turn() {
            physical_size.width
        } else {
            physical_size.height
        };
        f64::from(physical_height) / f64::from(logical_size.height)
    }
}

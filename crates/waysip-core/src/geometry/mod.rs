//! Points, sizes and boxes, in logical pixels of the output layout.

use crate::error::BoxInfoError;

#[cfg(test)]
mod tests;

/// A point.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Position<T = i32> {
    /// Rightwards.
    pub x: T,
    /// Downwards.
    pub y: T,
}

/// A size.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Size<T = i32> {
    /// Across.
    pub width: T,
    /// Down.
    pub height: T,
}

impl<T> From<(T, T)> for Size<T>
where
    T: Copy,
{
    fn from(value: (T, T)) -> Self {
        Self {
            width: value.0,
            height: value.1,
        }
    }
}

/// A rectangle by two corners: a predefined box, or what a selection spans. The corners
/// aren't ordered: `end` may be left of or above `start`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxInfo {
    /// The first corner's x.
    pub start_x: f64,
    /// The first corner's y.
    pub start_y: f64,
    /// The second corner's x.
    pub end_x: f64,
    /// The second corner's y.
    pub end_y: f64,
}

impl BoxInfo {
    /// Parses `x,y WIDTHxHEIGHT`, the format slurp reads from stdin. Like slurp, anything
    /// after the size (a label, such as a window title) is ignored, and so is surrounding
    /// whitespace.
    ///
    /// # Errors
    ///
    /// What is missing or isn't a number, quoting it.
    pub fn get_box_from_str(box_string: &str) -> Result<Self, BoxInfoError> {
        let mut parts = box_string.split_whitespace();
        let (Some(coords), Some(size)) = (parts.next(), parts.next()) else {
            return Err(BoxInfoError::InvalidBoxString(box_string.to_string()));
        };
        let (start_x, start_y) = coords
            .split_once(',')
            .ok_or(BoxInfoError::InvalidBoxCoordsString(coords.to_string()))?;
        let (width, height) = size
            .split_once('x')
            .ok_or(BoxInfoError::InvalidBoxSizeString(size.to_string()))?;
        let start_x = start_x.parse::<f64>()?;
        let start_y = start_y.parse::<f64>()?;
        let width = width.parse::<f64>()?;
        let height = height.parse::<f64>()?;
        if !(start_x.is_finite()
            && start_y.is_finite()
            && width.is_finite()
            && height.is_finite()
            && width >= 0.0
            && height >= 0.0)
        {
            return Err(BoxInfoError::InvalidBoxString(box_string.to_string()));
        }
        Ok(BoxInfo {
            start_x,
            start_y,
            end_x: start_x + width,
            end_y: start_y + height,
        })
    }

    /// Whether `pos` is inside the box, edges included (for a box whose start corner is
    /// its top-left, as parsed boxes are).
    pub fn contains(&self, pos: Position<f64>) -> bool {
        pos.x >= self.start_x && pos.x <= self.end_x && pos.y >= self.start_y && pos.y <= self.end_y
    }
}

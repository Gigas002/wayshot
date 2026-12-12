//! The look's measures, from the style: how big the handles are, how far drawing reaches
//! past the selection, where the label and the output panel go.

use waysip_core::Style;

#[cfg(test)]
mod tests;

/// The label's distance below and right of the selection, in logical pixels.
pub const LABEL_OFFSET: f64 = 10.0;

/// How close the label may come to the surface's right and bottom edges.
pub const LABEL_EDGE_MARGIN: i32 = 2;

/// How far the label's ink may reach past its measured size.
pub const LABEL_DAMAGE_MARGIN: f64 = 2.0;

/// The output panel's text origin.
pub const PANEL_TEXT: (f64, f64) = (10.0, 60.0);

/// The gap between the panel's two lines.
pub const PANEL_LINE_GAP: f64 = 5.0;

/// The panel's box: its top-left corner, and how much wider and taller than its text.
pub const PANEL_BOX: (f64, f64, f64, f64) = (5.0, 55.0, 10.0, 16.0);

/// The outline of a predefined box, in its colour (Cairo's default stroke width).
pub const BOX_STROKE_WIDTH: f64 = 2.0;

/// The handles' outline width.
pub const HANDLE_OUTLINE: f64 = 1.5;

/// A corner handle's radius: three border widths, at least 5.
pub fn handle_radius(style: &Style) -> f64 {
    (style.border_weight * 3.0).max(5.0)
}

/// How far a frame's drawing reaches past the selection rectangle: the border, and the
/// handles when they are shown.
pub fn border_margin(style: &Style, handles: bool) -> f64 {
    let border = style.border_weight + 2.0;
    if handles {
        border.max(handle_radius(style) + 2.0)
    } else {
        border
    }
}

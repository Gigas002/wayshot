//! The selection's label: where it goes and how big it is. The frame itself is a scene of
//! solid rectangles (waysip-core's `paint`), with the label and handles as sprites.

use crate::Canvas;
use crate::tokens::{LABEL_EDGE_MARGIN, LABEL_OFFSET};

#[cfg(test)]
mod tests;

/// Where a label of `(width, height)` goes for a selection `[x1, y1, x2, y2]` (ordered):
/// [`LABEL_OFFSET`] below-right of it, but kept on a `(surface width, surface height)`
/// surface.
pub fn label_origin(
    sel: [f64; 4],
    (tw, th): (i32, i32),
    (width, height): (i32, i32),
) -> (f64, f64) {
    let x = (sel[2] + LABEL_OFFSET)
        .min(f64::from(width - tw - LABEL_EDGE_MARGIN))
        .max(0.0);
    let y = (sel[3] + LABEL_OFFSET)
        .min(f64::from(height - th - LABEL_EDGE_MARGIN))
        .max(0.0);
    (x, y)
}

impl Canvas {
    /// The size of `text` in the label's font, in logical pixels.
    pub fn measure_label(&self, text: &str) -> (i32, i32) {
        let layout = self.layout_text(text, true);
        (layout.width().ceil() as i32, layout.height().ceil() as i32)
    }
}

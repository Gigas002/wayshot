//! A frame of the selection: the backdrop (in the area to repaint), predefined boxes, the
//! selection's rectangle, its handles and its label.

use cairo::Operator;

use crate::Canvas;
use crate::atoms;
use crate::tokens::{LABEL_EDGE_MARGIN, LABEL_OFFSET, handle_radius};

#[cfg(test)]
mod tests;

/// The size label: its text and its top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Label<'a> {
    /// What it says.
    pub text: &'a str,
    /// Where it goes ([`label_origin`]).
    pub at: (f64, f64),
}

/// What one frame shows on one output, in its logical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame<'a> {
    /// The output's logical size.
    pub size: (i32, i32),
    /// The area to repaint, `[x, y, width, height]`; `None` for all of it.
    pub clip: Option<[i32; 4]>,
    /// Predefined boxes, `[x, y, width, height]`.
    pub boxes: &'a [[f64; 4]],
    /// The selection's two corners, `[start x, start y, end x, end y]`, in drag order.
    pub selection: [f64; 4],
    /// Whether the corner handles show (editing).
    pub handles: bool,
    /// The label, when it is on this output.
    pub label: Option<Label<'a>>,
}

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
        let layout = self.layout();
        layout.set_font_description(Some(self.font(true)));
        layout.set_text(text);
        layout.pixel_size()
    }

    /// Draws `frame`.
    ///
    /// # Errors
    ///
    /// cairo's.
    pub fn draw_frame(&self, frame: &Frame<'_>) -> Result<(), cairo::Error> {
        let cr = &self.cr;
        let style = &self.style;
        let frozen = self.frozen.as_ref();
        if let Some([x, y, w, h]) = frame.clip {
            cr.save()?;
            cr.rectangle(f64::from(x), f64::from(y), f64::from(w), f64::from(h));
            cr.clip();
        }
        atoms::backdrop(cr, frozen, style.background_color, frame.size)?;
        if frame.clip.is_some() {
            cr.restore()?;
        }
        cr.set_operator(if frozen.is_some() {
            Operator::Over
        } else {
            Operator::Source
        });
        for &b in frame.boxes {
            atoms::filled_box(cr, b, style.box_color)?;
        }

        let [sx, sy, ex, ey] = frame.selection;
        let rect = [sx, sy, ex - sx, ey - sy];
        if let Some(frozen) = frozen {
            // The screenshot shows undimmed inside the selection.
            cr.save()?;
            cr.rectangle(rect[0], rect[1], rect[2], rect[3]);
            cr.clip();
            atoms::screenshot(cr, frozen, frame.size)?;
            cr.restore()?;
            cr.set_operator(Operator::Over);
        }
        atoms::rect(
            cr,
            rect,
            style.foreground_color,
            style.border_text_color,
            style.border_weight,
        )?;

        if frame.handles {
            let radius = handle_radius(style);
            for at in [(sx, sy), (ex, sy), (sx, ey), (ex, ey)] {
                atoms::handle(
                    cr,
                    at,
                    radius,
                    style.border_text_color,
                    style.background_color,
                )?;
            }
        }

        if let Some(label) = frame.label {
            let layout = self.layout();
            layout.set_font_description(Some(self.font(true)));
            layout.set_text(label.text);
            atoms::text(cr, layout, label.at)?;
        }
        Ok(())
    }
}

//! The output panel (`-o`, `-i`): the output under the pointer is shown with its name,
//! description and position; the others are dimmed.

use cairo::Operator;

use crate::Canvas;
use crate::atoms;
use crate::tokens::{PANEL_BOX, PANEL_LINE_GAP, PANEL_TEXT};

#[cfg(test)]
mod tests;

/// What the panel shows on one output.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel<'a> {
    /// The output's logical size.
    pub size: (i32, i32),
    /// Whether the pointer is on this output.
    pub selected: bool,
    /// Its connector name.
    pub name: &'a str,
    /// Its description.
    pub description: &'a str,
    /// Its place in the layout.
    pub position: (i32, i32),
}

impl Canvas {
    /// Draws `panel`: on the selected output the selection's fill with the name,
    /// description and position over a box of the backdrop's colour; elsewhere the
    /// backdrop.
    ///
    /// # Errors
    ///
    /// cairo's.
    pub fn draw_panel(&self, panel: &Panel<'_>) -> Result<(), cairo::Error> {
        let cr = &self.cr;
        let style = &self.style;
        let frozen = self.frozen.as_ref();
        if !panel.selected {
            return atoms::backdrop(cr, frozen, style.background_color, panel.size);
        }
        atoms::backdrop(cr, frozen, style.foreground_color, panel.size)?;
        atoms::set_color(cr, style.border_text_color);
        let layout = self.layout();
        layout.set_font_description(Some(self.font(false)));

        layout.set_text(&format!("{}  {}", panel.name, panel.description));
        let (w1, h1) = layout.pixel_size();
        atoms::text(cr, layout, PANEL_TEXT)?;

        let (x, y) = panel.position;
        layout.set_text(&format!("pos: {x}, {y}"));
        let (w2, h2) = layout.pixel_size();
        atoms::text(
            cr,
            layout,
            (PANEL_TEXT.0, f64::from(h1) + PANEL_TEXT.1 + PANEL_LINE_GAP),
        )?;

        // The box goes under the text.
        let (bx, by, extra_w, extra_h) = PANEL_BOX;
        cr.save()?;
        cr.set_operator(Operator::DestOver);
        cr.rectangle(
            bx,
            by,
            f64::from(w1.max(w2)) + extra_w,
            f64::from(h1 + h2) + extra_h,
        );
        atoms::set_color(cr, style.background_color);
        cr.fill()?;
        cr.restore()?;
        cr.set_operator(Operator::Over);
        Ok(())
    }
}

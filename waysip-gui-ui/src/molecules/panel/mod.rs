//! The output panel (`-o`, `-i`): the output under the pointer is shown with its name,
//! description and position; the others are dimmed.

use vello_cpu::kurbo::Rect;

use crate::atoms::{self, BLEND_DEST_OVER, BLEND_OVER};
use crate::tokens::{PANEL_BOX, PANEL_LINE_GAP, PANEL_TEXT};
use crate::{Canvas, DrawError};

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
    /// [`DrawError`] if drawing fails.
    pub fn draw_panel(&self, panel: &Panel<'_>) -> Result<(), DrawError> {
        let style = &self.style;
        let frozen = self.frozen.as_ref();
        if !panel.selected {
            if frozen.is_some() {
                self.render_region([0, 0, self.width, self.height], false, |ctx, _| {
                    atoms::backdrop(ctx, frozen, style.background_color, panel.size);
                });
            } else {
                self.fill_solid(style.background_color);
            }
            return Ok(());
        }

        let line1 = self.layout_text(&format!("{}  {}", panel.name, panel.description), false);
        let (x, y) = panel.position;
        let line2 = self.layout_text(&format!("pos: {x}, {y}"), false);
        let (w1, h1) = (line1.width().ceil() as i32, line1.height().ceil() as i32);
        let (w2, h2) = (line2.width().ceil() as i32, line2.height().ceil() as i32);

        self.render_region([0, 0, self.width, self.height], false, |ctx, resources| {
            atoms::backdrop(ctx, frozen, style.foreground_color, panel.size);
            ctx.set_blend_mode(BLEND_OVER);
            atoms::set_color(ctx, style.border_text_color);
            atoms::text(ctx, resources, &line1, PANEL_TEXT);
            atoms::text(
                ctx,
                resources,
                &line2,
                (PANEL_TEXT.0, f64::from(h1) + PANEL_TEXT.1 + PANEL_LINE_GAP),
            );

            // The box goes under the text (and under any opaque fill).
            let (bx, by, extra_w, extra_h) = PANEL_BOX;
            ctx.set_blend_mode(BLEND_DEST_OVER);
            atoms::set_color(ctx, style.background_color);
            ctx.fill_rect(&Rect::new(
                bx,
                by,
                bx + f64::from(w1.max(w2)) + extra_w,
                by + f64::from(h1 + h2) + extra_h,
            ));
            ctx.set_blend_mode(BLEND_OVER);
        });
        Ok(())
    }
}

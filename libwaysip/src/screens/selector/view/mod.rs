//! Draws an output's view with the design system.

use waysip_gui_ui::{Canvas, DrawError, Frame, Label, Panel};

use super::view_model::OutputView;

#[cfg(test)]
mod tests;

/// Draws `view` on `canvas`.
pub(crate) fn draw(canvas: &Canvas, view: &OutputView) -> Result<(), DrawError> {
    match view {
        OutputView::Panel {
            size,
            selected,
            name,
            description,
            position,
        } => canvas.draw_panel(&Panel {
            size: *size,
            selected: *selected,
            name,
            description,
            position: *position,
        }),
        OutputView::Frame {
            size,
            clip,
            boxes,
            selection,
            handles,
            label,
            ..
        } => canvas.draw_frame(&Frame {
            size: *size,
            clip: *clip,
            boxes,
            selection: *selection,
            handles: *handles,
            label: label.as_ref().map(|(text, at)| Label { text, at: *at }),
        }),
    }
}

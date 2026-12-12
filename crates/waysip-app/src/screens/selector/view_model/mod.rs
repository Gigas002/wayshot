//! What one output shows: the output panel, or a frame of the selection, as plain values
//! for the view.

use waysip_core::{BoxInfo, Position};
use waysip_gui_ui::label_origin;
use waysip_wayland::OutputInfo;

#[cfg(test)]
mod tests;

/// One output's view.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum OutputView {
    /// The output panel: this output, selected or not.
    Panel {
        size: (i32, i32),
        selected: bool,
        name: String,
        description: String,
        position: (i32, i32),
    },
    /// A frame of the selection, in surface coordinates.
    Frame {
        size: (i32, i32),
        /// Predefined boxes, `[x, y, width, height]`.
        boxes: Vec<[f64; 4]>,
        /// The corners, `[start x, start y, end x, end y]`.
        selection: [f64; 4],
        handles: bool,
        /// The label's text and top-left corner, on the output with the selection's
        /// bottom-right corner.
        label: Option<(String, (f64, f64))>,
    },
}

/// `output`'s logical size as the canvas counts it (`i32`; a size beyond it saturates).
fn logical_size(output: &OutputInfo) -> (i32, i32) {
    let size = output.logical_size();
    (
        i32::try_from(size.width).unwrap_or(i32::MAX),
        i32::try_from(size.height).unwrap_or(i32::MAX),
    )
}

/// `output`'s panel, selected or not.
pub(crate) fn panel(output: &OutputInfo, selected: bool) -> OutputView {
    let size = logical_size(output);
    let position = output.logical_position();
    OutputView::Panel {
        size,
        selected,
        name: output.name.clone(),
        description: output.description.clone(),
        position: (position.x, position.y),
    }
}

/// The selection, in layout coordinates, as every output draws it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Area<'a> {
    pub start: Position<f64>,
    pub end: Position<f64>,
    pub boxes: &'a [BoxInfo],
    /// Whether the size label shows (areas).
    pub label: bool,
    pub handles: bool,
}

/// The label: the top-left corner and the size, as waysip prints them
/// (`AreaInfo::left_top_point`, `width`, `height`), whichever way the drag went.
pub(crate) fn label_text(start: Position<f64>, end: Position<f64>) -> String {
    format!(
        "{},{}, {}x{}",
        start.x.min(end.x) as i32,
        start.y.min(end.y) as i32,
        (end.x - start.x).abs() as i32,
        (end.y - start.y).abs() as i32
    )
}

/// `output`'s frame before a selection starts: the backdrop alone.
pub(crate) fn backdrop(output: &OutputInfo) -> OutputView {
    OutputView::Frame {
        size: logical_size(output),
        boxes: Vec::new(),
        selection: [0.0; 4],
        handles: false,
        label: None,
    }
}

/// `output`'s frame of `area`: the rectangle (with its handles when editing), the boxes,
/// and the label below-right of it on the output with its bottom-right corner.
pub(crate) fn frame(
    output: &OutputInfo,
    area: &Area<'_>,
    measure: impl FnOnce(&str) -> (i32, i32),
) -> OutputView {
    let origin = output.logical_position();
    let (ox, oy) = (f64::from(origin.x), f64::from(origin.y));
    let (width, height) = logical_size(output);
    let (sx, sy) = (area.start.x - ox, area.start.y - oy);
    let (ex, ey) = (area.end.x - ox, area.end.y - oy);
    let sel = [sx.min(ex), sy.min(ey), sx.max(ex), sy.max(ey)];

    let corner_here =
        (0.0..=f64::from(width)).contains(&sel[2]) && (0.0..=f64::from(height)).contains(&sel[3]);
    let label = (area.label && corner_here).then(|| {
        let text = label_text(area.start, area.end);
        let at = label_origin(sel, measure(&text), (width, height));
        (text, at)
    });
    let boxes = area
        .boxes
        .iter()
        .map(|b| {
            [
                b.start_x - ox,
                b.start_y - oy,
                b.end_x - b.start_x,
                b.end_y - b.start_y,
            ]
        })
        .collect();
    OutputView::Frame {
        size: (width, height),
        boxes,
        selection: [sx, sy, ex, ey],
        handles: area.handles,
        label,
    }
}

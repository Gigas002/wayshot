//! What one output shows: the output panel, or a frame of the selection with the area to
//! repaint, as plain values for the view.

use waysip_core::{BoxInfo, Position, Style};
use waysip_gui_ui::label_origin;
use waysip_gui_ui::tokens::{LABEL_DAMAGE_MARGIN, border_margin};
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
        /// What to repaint; `None` for all of it.
        clip: Option<[i32; 4]>,
        /// Predefined boxes, `[x, y, width, height]`.
        boxes: Vec<[f64; 4]>,
        /// The corners, `[start x, start y, end x, end y]`.
        selection: [f64; 4],
        handles: bool,
        /// The label's text and top-left corner, on the output with the selection's
        /// bottom-right corner.
        label: Option<(String, (f64, f64))>,
        /// What the compositor should take as changed.
        damage: [i32; 4],
    },
}

impl OutputView {
    /// The area to tell the compositor changed, `[x, y, width, height]`.
    pub fn damage(&self) -> [i32; 4] {
        match self {
            OutputView::Panel { size, .. } => [0, 0, size.0, size.1],
            OutputView::Frame { damage, .. } => *damage,
        }
    }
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
    /// Whether to repaint the whole output (the first frame with a selection).
    pub redraw_all: bool,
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

fn union(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

/// `output`'s frame of `area`, and what it paints (for the next frame to repaint): the
/// rectangle with its border and handles, and the label below-right of it on the output
/// with its bottom-right corner. `previous` is what the last frame painted.
pub(crate) fn frame(
    output: &OutputInfo,
    area: &Area<'_>,
    style: &Style,
    previous: Option<[f64; 4]>,
    measure: impl FnOnce(&str) -> (i32, i32),
) -> (OutputView, [f64; 4]) {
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
        let (tw, th) = measure(&text);
        let (lx, ly) = label_origin(sel, (tw, th), (width, height));
        (text, [lx, ly, lx + f64::from(tw), ly + f64::from(th)])
    });

    let margin = border_margin(style, area.handles);
    let mut region = [
        sel[0] - margin,
        sel[1] - margin,
        sel[2] + margin,
        sel[3] + margin,
    ];
    if let Some((_, l)) = &label {
        let m = LABEL_DAMAGE_MARGIN;
        region = union(region, [l[0] - m, l[1] - m, l[2] + m, l[3] + m]);
    }
    // Repaint what the previous frame drew too, so it is cleared.
    let clip = previous.map_or(region, |prev| union(prev, region));
    let cx = clip[0].max(0.0);
    let cy = clip[1].max(0.0);
    let cw = (clip[2] - cx).min(f64::from(width) - cx).max(0.0);
    let ch = (clip[3] - cy).min(f64::from(height) - cy).max(0.0);
    let dx = cx.floor() as i32;
    let dy = cy.floor() as i32;
    let repaint = [
        dx,
        dy,
        (cx + cw).ceil() as i32 - dx,
        (cy + ch).ceil() as i32 - dy,
    ];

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
    let view = OutputView::Frame {
        size: (width, height),
        clip: (!area.redraw_all).then_some(repaint),
        boxes,
        selection: [sx, sy, ex, ey],
        handles: area.handles,
        label: label.map(|(text, l)| (text, (l[0], l[1]))),
        damage: if area.redraw_all {
            [0, 0, width, height]
        } else {
            repaint
        },
    };
    (view, region)
}

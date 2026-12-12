//! Shows an output's view with the design system: the output panel drawn on the canvas,
//! or a frame of the selection as a scene (solid rectangles the compositor shows, and the
//! label and handles drawn as sprites).

use std::rc::Rc;

use waysip_core::{Color, Rect, Style, paint};
use waysip_gui_ui::molecules::sprite;
use waysip_gui_ui::tokens::BOX_STROKE_WIDTH;
use waysip_gui_ui::{Canvas, CanvasError, DrawError, Panel, Sprite};
use waysip_wayland::Solid;

use super::view_model::OutputView;

#[cfg(test)]
mod tests;

/// Draws a panel `view` on `canvas`; a frame isn't drawn there ([`frame_parts`]).
pub(crate) fn draw_panel(canvas: &Canvas, view: &OutputView) -> Result<(), DrawError> {
    if let OutputView::Panel {
        size,
        selected,
        name,
        description,
        position,
    } = view
    {
        canvas.draw_panel(&Panel {
            size: *size,
            selected: *selected,
            name,
            description,
            position: *position,
        })?;
    }
    Ok(())
}

/// The rectangle between two corners, rounded to logical pixels.
fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Rect {
    Rect::from_corners(
        (x0.round() as i32, y0.round() as i32),
        (x1.round() as i32, y1.round() as i32),
    )
}

/// A frame's solid parts: what painting it in its order (the backdrop, each box, the
/// selection's border, its fill, each replacing what is under it) leaves, as rectangles
/// that don't overlap; clear ones are left out.
pub(crate) fn solids(view: &OutputView, style: &Style) -> Vec<Solid> {
    let OutputView::Frame {
        size,
        boxes,
        selection: [sx, sy, ex, ey],
        ..
    } = view
    else {
        return Vec::new();
    };
    let area = Rect {
        x: 0,
        y: 0,
        width: size.0,
        height: size.1,
    };
    let mut fills: Vec<(Rect, Color)> = vec![(area, style.background_color)];
    let outline = BOX_STROKE_WIDTH / 2.0;
    for &[x, y, w, h] in boxes {
        let (x0, x1) = (x.min(x + w), x.max(x + w));
        let (y0, y1) = (y.min(y + h), y.max(y + h));
        fills.push((
            rect(x0 - outline, y0 - outline, x1 + outline, y1 + outline),
            style.box_color,
        ));
    }
    let (x0, x1) = (sx.min(*ex), sx.max(*ex));
    let (y0, y1) = (sy.min(*ey), sy.max(*ey));
    if x1 > x0 || y1 > y0 {
        let half = style.border_weight / 2.0;
        fills.push((
            rect(x0 - half, y0 - half, x1 + half, y1 + half),
            style.border_text_color,
        ));
        let inside = rect(x0 + half, y0 + half, x1 - half, y1 - half);
        if x1 - x0 > style.border_weight && y1 - y0 > style.border_weight {
            fills.push((inside, style.foreground_color));
        }
    }
    paint(area, fills)
        .into_iter()
        .filter(|(_, color)| color.a > 0.0)
        .map(|(rect, color)| Solid { rect, color })
        .collect()
}

/// A sprite and where its top-left corner goes, in logical pixels.
pub(crate) type Placed = (Rc<Sprite>, (i32, i32));

/// A frame's sprites at `scale` and where their top-left corners go: the handles at the
/// selection's corners when editing, and the label.
///
/// # Errors
///
/// [`DrawError`] when a sprite is too big to draw.
pub(crate) fn sprites(
    view: &OutputView,
    style: &Style,
    scale: i32,
) -> Result<Vec<Placed>, DrawError> {
    let OutputView::Frame {
        selection: [sx, sy, ex, ey],
        handles,
        label,
        ..
    } = view
    else {
        return Ok(Vec::new());
    };
    let place = |sprite: &Sprite, (x, y): (f64, f64)| {
        (
            x.round() as i32 + sprite.offset.0,
            y.round() as i32 + sprite.offset.1,
        )
    };
    let mut placed = Vec::new();
    if *handles {
        let handle = Rc::new(sprite::handle(style, scale).map_err(too_big)?);
        for corner in [(*sx, *sy), (*ex, *sy), (*sx, *ey), (*ex, *ey)] {
            placed.push((Rc::clone(&handle), place(&handle, corner)));
        }
    }
    if let Some((text, at)) = label {
        let label = sprite::label(style, text, scale).map_err(too_big)?;
        let at = place(&label, *at);
        placed.push((Rc::new(label), at));
    }
    Ok(placed)
}

fn too_big(e: CanvasError) -> DrawError {
    match e {
        CanvasError::BufferSize { width, height, .. }
        | CanvasError::InvalidSize { width, height } => DrawError::InvalidSize { width, height },
    }
}

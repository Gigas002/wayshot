//! The parts of a frame drawn on the CPU, each into an image of its own: the size label
//! and a corner handle. The rest of a frame is solid rectangles the compositor shows.

use waysip_core::{Color, Style};

use crate::atoms::{self, BLEND_OVER};
use crate::tokens::{HANDLE_OUTLINE, LABEL_PAD, handle_radius};
use crate::{Canvas, CanvasError};

#[cfg(test)]
mod tests;

/// An image to show at a place: `size` logical pixels, drawn at `pixels`, premultiplied
/// ARGB in native order row by row (`pixels.0 * 4` bytes a row).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprite {
    /// Its top-left corner, from the point it belongs to (the label's corner, a handle's
    /// centre), in logical pixels.
    pub offset: (i32, i32),
    /// Its size in logical pixels.
    pub size: (i32, i32),
    /// Its size in pixels.
    pub pixels: (i32, i32),
    /// The pixels.
    pub data: Vec<u8>,
}

/// `style` drawing over nothing: an image's background is clear.
fn clear(style: &Style) -> Style {
    Style {
        background_color: Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        },
        ..style.clone()
    }
}

/// A clear canvas of `size` logical pixels at `scale`, drawn on by `draw`, as a sprite.
fn sprite(
    style: &Style,
    offset: (i32, i32),
    size: (i32, i32),
    scale: f64,
    draw: impl FnOnce(&Canvas),
) -> Result<Sprite, CanvasError> {
    let at_scale = |logical: i32| (f64::from(logical.max(1)) * scale).ceil() as i32;
    let pixels = (at_scale(size.0), at_scale(size.1));
    let len = Canvas::stride(pixels.0)
        .ok_or(CanvasError::InvalidSize {
            width: pixels.0,
            height: pixels.1,
        })?
        .max(0) as usize
        * pixels.1.max(0) as usize;
    let canvas = Canvas::new(vec![0u8; len], pixels, scale, clear(style))?;
    draw(&canvas);
    Ok(Sprite {
        offset,
        size,
        pixels,
        data: canvas.bytes(),
    })
}

/// The size label saying `text` at `scale`, its offset from the label's top-left corner
/// (`label_origin`) leaving room for ink past the measured size.
///
/// # Errors
///
/// [`CanvasError`] when the label is too big to draw.
pub fn label(style: &Style, text: &str, scale: f64) -> Result<Sprite, CanvasError> {
    let pad = LABEL_PAD;
    let (tw, th) = Canvas::new(vec![0u8; 4], (1, 1), 1.0, clear(style))?.measure_label(text);
    sprite(
        style,
        (-pad, -pad),
        (tw + 2 * pad, th + 2 * pad),
        scale,
        |canvas| {
            let layout = canvas.layout_text(text, true);
            let full = [0, 0, canvas.width, canvas.height];
            canvas.render_region(full, |ctx, resources| {
                ctx.set_blend_mode(BLEND_OVER);
                atoms::set_color(ctx, style.border_text_color);
                atoms::text(ctx, resources, &layout, (f64::from(pad), f64::from(pad)));
            });
        },
    )
}

/// A corner handle at `scale`, its offset from the corner it marks.
///
/// # Errors
///
/// [`CanvasError`] when the handle is too big to draw.
pub fn handle(style: &Style, scale: f64) -> Result<Sprite, CanvasError> {
    let reach = handle_radius(style) + HANDLE_OUTLINE * 0.5;
    let side = (reach * 2.0).ceil() as i32 + 2;
    let centre = f64::from(side) / 2.0;
    sprite(
        style,
        (-(side / 2), -(side / 2)),
        (side, side),
        scale,
        |canvas| {
            let full = [0, 0, canvas.width, canvas.height];
            canvas.render_region(full, |ctx, _| {
                ctx.set_blend_mode(BLEND_OVER);
                atoms::handle(
                    ctx,
                    (centre, centre),
                    handle_radius(style),
                    style.border_text_color,
                    style.background_color,
                );
            });
        },
    )
}

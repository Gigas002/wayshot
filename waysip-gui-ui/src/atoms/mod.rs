//! One thing each, on a cairo context: the backdrop, a filled box, the selection's
//! rectangle, a handle, and setting a colour. Each leaves the context's operator as the
//! overlay's drawing expects it (see [`crate::molecules`]).

use cairo::{Context, ImageSurface, Operator};
use waysip_core::Color;

#[cfg(test)]
mod tests;

/// Makes `color` the source.
pub fn set_color(cr: &Context, color: Color) {
    cr.set_source_rgba(color.r, color.g, color.b, color.a);
}

/// Paints the resting backdrop over `(width, height)`: `color` alone (replacing what is
/// there), or the frozen screenshot dimmed by `color`.
///
/// # Errors
///
/// cairo's, when the context is in an error state.
pub fn backdrop(
    cr: &Context,
    frozen: Option<&ImageSurface>,
    color: Color,
    (width, height): (i32, i32),
) -> Result<(), cairo::Error> {
    match frozen {
        Some(frozen) => {
            screenshot(cr, frozen, (width, height))?;
            cr.set_operator(Operator::Over);
        }
        None => cr.set_operator(Operator::Source),
    }
    set_color(cr, color);
    cr.paint()
}

/// Paints a frozen screenshot, opaque, scaled to `(width, height)` when its own size
/// differs.
///
/// # Errors
///
/// cairo's.
pub fn screenshot(
    cr: &Context,
    frozen: &ImageSurface,
    (width, height): (i32, i32),
) -> Result<(), cairo::Error> {
    let (shot_w, shot_h) = (frozen.width(), frozen.height());
    cr.save()?;
    if shot_w != width || shot_h != height {
        cr.scale(
            f64::from(width) / f64::from(shot_w),
            f64::from(height) / f64::from(shot_h),
        );
    }
    cr.set_operator(Operator::Source);
    cr.set_source_surface(frozen, 0.0, 0.0)?;
    cr.paint()?;
    cr.restore()
}

/// A box `[x, y, width, height]`, filled and outlined in `color` with the current line
/// width.
///
/// # Errors
///
/// cairo's.
pub fn filled_box(cr: &Context, [x, y, w, h]: [f64; 4], color: Color) -> Result<(), cairo::Error> {
    cr.rectangle(x, y, w, h);
    set_color(cr, color);
    cr.fill_preserve()?;
    cr.stroke()
}

/// The selection's rectangle `[x, y, width, height]` (the size may be negative): `fill`
/// inside, a `border`-coloured line `weight` wide around it.
///
/// # Errors
///
/// cairo's.
pub fn rect(
    cr: &Context,
    [x, y, w, h]: [f64; 4],
    fill: Color,
    border: Color,
    weight: f64,
) -> Result<(), cairo::Error> {
    cr.rectangle(x, y, w, h);
    set_color(cr, fill);
    cr.fill_preserve()?;
    set_color(cr, border);
    cr.set_line_width(weight);
    cr.stroke()
}

/// A corner handle: a disc of `radius` at `(x, y)` in `fill`, outlined in `outline`
/// (opaque).
///
/// # Errors
///
/// cairo's.
pub fn handle(
    cr: &Context,
    (x, y): (f64, f64),
    radius: f64,
    fill: Color,
    outline: Color,
) -> Result<(), cairo::Error> {
    cr.save()?;
    cr.arc(x, y, radius, 0.0, std::f64::consts::TAU);
    set_color(cr, fill);
    cr.fill_preserve()?;
    cr.set_source_rgba(outline.r, outline.g, outline.b, 1.0);
    cr.set_line_width(crate::tokens::HANDLE_OUTLINE);
    cr.stroke()?;
    cr.restore()
}

/// Shows `layout` (its text and font already set) with its top-left at `(x, y)`.
///
/// # Errors
///
/// cairo's.
pub fn text(cr: &Context, layout: &pango::Layout, (x, y): (f64, f64)) -> Result<(), cairo::Error> {
    cr.save()?;
    cr.move_to(x, y);
    pangocairo::functions::show_layout(cr, layout);
    cr.restore()
}

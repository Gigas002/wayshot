//! One thing each, on a `vello_cpu` render context: the backdrop, a filled box, the
//! selection's rectangle, a handle, text, and setting a colour. Each leaves the context's
//! blend mode as the overlay's drawing expects it (see [`crate::molecules`]).

use std::sync::Arc;

use parley::{Layout, PositionedLayoutItem};
use vello_cpu::kurbo::{Affine, BezPath, Circle, PathEl, Rect, Shape, Stroke, flatten};
use vello_cpu::peniko::{BlendMode, Compose, Extend, ImageQuality, ImageSampler, Mix};
use vello_cpu::{Glyph, Image, ImageSource, Pixmap, RenderContext, Resources};
use waysip_core::Color;

use crate::canvas::color_to_vello;

#[cfg(test)]
mod tests;

/// Standard alpha-blended source-over compositing.
pub(crate) const BLEND_OVER: BlendMode = BlendMode::new(Mix::Normal, Compose::SrcOver);

/// Source replacement (replaces destination pixels, including clearing with transparent).
pub(crate) const BLEND_COPY: BlendMode = BlendMode::new(Mix::Normal, Compose::Copy);

/// Destination-over compositing (draws underneath what is already painted).
pub(crate) const BLEND_DEST_OVER: BlendMode = BlendMode::new(Mix::Normal, Compose::DestOver);

/// Default stroke width for predefined boxes (matching Cairo's default).
const BOX_STROKE_WIDTH: f64 = 2.0;

/// Curve flattening tolerance for handle circles.
const HANDLE_TOLERANCE: f64 = 0.005;

/// Flattens a circle to line segments within [`HANDLE_TOLERANCE`] so small handles stay
/// circular without relying on the rasterizer's coarser default curve tolerance.
fn circle_path(center: (f64, f64), radius: f64) -> BezPath {
    let mut path = BezPath::new();
    flatten(
        Circle::new(center, radius).path_elements(HANDLE_TOLERANCE),
        HANDLE_TOLERANCE,
        |el| path.push(el),
    );
    if !matches!(path.elements().last(), Some(PathEl::ClosePath)) {
        path.close_path();
    }
    path
}

/// Makes `color` the current solid paint.
pub fn set_color(ctx: &mut RenderContext, color: Color) {
    ctx.set_paint(color_to_vello(color));
}

/// Paints the resting backdrop over `(width, height)`: `color` alone (replacing what is
/// there), or the frozen screenshot dimmed by `color`.
pub fn backdrop(
    ctx: &mut RenderContext,
    frozen: Option<&Arc<Pixmap>>,
    color: Color,
    (width, height): (i32, i32),
) {
    match frozen {
        Some(frozen) => {
            screenshot(ctx, frozen, (width, height));
            ctx.set_blend_mode(BLEND_OVER);
        }
        None => ctx.set_blend_mode(BLEND_COPY),
    }
    set_color(ctx, color);
    ctx.fill_rect(&Rect::new(0.0, 0.0, f64::from(width), f64::from(height)));
}

/// Paints a frozen screenshot, opaque, scaled to `(width, height)` when its own size
/// differs.
pub fn screenshot(ctx: &mut RenderContext, frozen: &Arc<Pixmap>, (width, height): (i32, i32)) {
    let (shot_w, shot_h) = (frozen.width(), frozen.height());
    if shot_w == 0 || shot_h == 0 || width <= 0 || height <= 0 {
        return;
    }
    let saved_paint_transform = *ctx.paint_transform();
    let saved_blend = ctx.blend_mode();
    if i32::from(shot_w) != width || i32::from(shot_h) != height {
        ctx.set_paint_transform(Affine::scale_non_uniform(
            f64::from(width) / f64::from(shot_w),
            f64::from(height) / f64::from(shot_h),
        ));
    }
    let image = Image {
        image: ImageSource::Pixmap(Arc::clone(frozen)),
        sampler: ImageSampler {
            x_extend: Extend::Pad,
            y_extend: Extend::Pad,
            quality: ImageQuality::Medium,
            alpha: 1.0,
        },
    };
    ctx.set_blend_mode(BLEND_COPY);
    ctx.set_paint(image);
    ctx.fill_rect(&Rect::new(0.0, 0.0, f64::from(width), f64::from(height)));
    ctx.set_paint_transform(saved_paint_transform);
    ctx.set_blend_mode(saved_blend);
}

/// A box `[x, y, width, height]`, filled and outlined in `color`.
pub fn filled_box(ctx: &mut RenderContext, [x, y, w, h]: [f64; 4], color: Color) {
    let r = Rect::new(x, y, x + w, y + h).abs();
    set_color(ctx, color);
    ctx.fill_rect(&r);
    ctx.set_stroke(Stroke::new(BOX_STROKE_WIDTH));
    ctx.stroke_rect(&r);
}

/// The selection's rectangle `[x, y, width, height]` (the size may be negative): `fill`
/// inside, a `border`-coloured line `weight` wide around it.
pub fn rect(
    ctx: &mut RenderContext,
    [x, y, w, h]: [f64; 4],
    fill: Color,
    border: Color,
    weight: f64,
) {
    let r = Rect::new(x, y, x + w, y + h).abs();
    if r.width() == 0.0 && r.height() == 0.0 {
        return;
    }
    set_color(ctx, fill);
    ctx.fill_rect(&r);
    set_color(ctx, border);
    ctx.set_stroke(Stroke::new(weight));
    ctx.stroke_rect(&r);
}

/// A corner handle: a disc of `radius` at `(x, y)` in `fill`, outlined in `outline`
/// (opaque).
pub fn handle(
    ctx: &mut RenderContext,
    (x, y): (f64, f64),
    radius: f64,
    fill: Color,
    outline: Color,
) {
    let disc = circle_path((x, y), radius);
    set_color(ctx, fill);
    ctx.fill_path(&disc);

    let half = crate::tokens::HANDLE_OUTLINE * 0.5;
    let mut ring = circle_path((x, y), radius + half);
    let inner = (radius - half).max(0.0);
    if inner > 0.0 {
        ring.extend(circle_path((x, y), inner).reverse_subpaths());
    }
    set_color(ctx, Color { a: 1.0, ..outline });
    ctx.fill_path(&ring);
}

/// Renders a shaped `parley` layout with its top-left at `(x, y)` using the current paint.
pub fn text(
    ctx: &mut RenderContext,
    resources: &mut Resources,
    layout: &Layout<()>,
    (x, y): (f64, f64),
) {
    let saved_transform = *ctx.transform();
    ctx.set_transform(saved_transform * Affine::translate((x, y)));
    for line in layout.lines() {
        for item in line.items() {
            if let PositionedLayoutItem::GlyphRun(glyph_run) = item {
                let run = glyph_run.run();
                let coords: Vec<i16> = run
                    .normalized_coords()
                    .iter()
                    .map(|coord| coord.to_bits())
                    .collect();
                let mut builder = ctx
                    .glyph_run(resources, run.font())
                    .font_size(run.font_size())
                    .hint(true)
                    .normalized_coords(&coords);
                if let Some(skew) = run.synthesis().skew() {
                    builder = builder
                        .glyph_transform(Affine::skew(f64::from(skew).to_radians().tan(), 0.0));
                }
                let _ = builder.fill_glyphs(glyph_run.positioned_glyphs().map(|g| Glyph {
                    id: g.id,
                    x: g.x,
                    y: g.y,
                }));
            }
        }
    }
    ctx.set_transform(saved_transform);
}

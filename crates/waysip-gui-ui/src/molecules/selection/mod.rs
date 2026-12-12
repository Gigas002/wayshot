//! A frame of the selection: the backdrop (in the area to repaint), predefined boxes, the
//! selection's rectangle, its handles and its label.

use vello_cpu::kurbo::Rect;

use crate::atoms::{self, BLEND_COPY, BLEND_OVER};
use crate::tokens::{HANDLE_OUTLINE, LABEL_EDGE_MARGIN, LABEL_OFFSET, handle_radius};
use crate::{Canvas, DrawError};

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

/// Converts a logical bounding box `[x0, y0, x1, y1]` into clamped physical pixel bounds.
fn logical_to_px([x0, y0, x1, y1]: [f64; 4], scale: i32, (w, h): (u16, u16)) -> [u16; 4] {
    let s = f64::from(scale);
    let px0 = (x0 * s).floor().clamp(0.0, f64::from(w)) as u16;
    let py0 = (y0 * s).floor().clamp(0.0, f64::from(h)) as u16;
    let px1 = (x1 * s).ceil().clamp(0.0, f64::from(w)) as u16;
    let py1 = (y1 * s).ceil().clamp(0.0, f64::from(h)) as u16;
    [px0, py0, px1, py1]
}

/// Unions two physical pixel rectangles, ignoring empty ones.
fn union_px(a: [u16; 4], b: [u16; 4]) -> [u16; 4] {
    let a_empty = a[0] >= a[2] || a[1] >= a[3];
    let b_empty = b[0] >= b[2] || b[1] >= b[3];
    match (a_empty, b_empty) {
        (true, _) => b,
        (_, true) => a,
        (false, false) => [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ],
    }
}

impl Canvas {
    /// The size of `text` in the label's font, in logical pixels.
    pub fn measure_label(&self, text: &str) -> (i32, i32) {
        let layout = self.layout_text(text, true);
        (layout.width().ceil() as i32, layout.height().ceil() as i32)
    }

    /// Draws `frame`.
    ///
    /// # Errors
    ///
    /// [`DrawError`] if drawing fails.
    pub fn draw_frame(&self, frame: &Frame<'_>) -> Result<(), DrawError> {
        let style = &self.style;
        let frozen = self.frozen.as_ref();
        let label_layout = frame
            .label
            .map(|label| (label.at, self.layout_text(label.text, true)));

        let (region, seed) = match frame.clip {
            None => ([0, 0, self.width, self.height], false),
            Some([cx, cy, cw, ch]) => {
                let bounds = (self.width, self.height);
                let clip_px = logical_to_px(
                    [
                        f64::from(cx),
                        f64::from(cy),
                        f64::from(cx + cw),
                        f64::from(cy + ch),
                    ],
                    self.scale,
                    bounds,
                );
                let mut total = clip_px;
                for &[bx, by, bw, bh] in frame.boxes {
                    let r = Rect::new(bx, by, bx + bw, by + bh).abs().inflate(2.0, 2.0);
                    total = union_px(
                        total,
                        logical_to_px([r.x0, r.y0, r.x1, r.y1], self.scale, bounds),
                    );
                }
                let [sx, sy, ex, ey] = frame.selection;
                let sel_rect = Rect::new(sx, sy, ex, ey).abs();
                if sel_rect.width() > 0.0 || sel_rect.height() > 0.0 || frame.handles {
                    let margin = (style.border_weight * 0.5).max(if frame.handles {
                        handle_radius(style) + HANDLE_OUTLINE * 0.5
                    } else {
                        0.0
                    }) + 1.0;
                    let r = sel_rect.inflate(margin, margin);
                    total = union_px(
                        total,
                        logical_to_px([r.x0, r.y0, r.x1, r.y1], self.scale, bounds),
                    );
                }
                if let Some((at, ref layout)) = label_layout {
                    let r = Rect::new(
                        at.0,
                        at.1,
                        at.0 + f64::from(layout.width()),
                        at.1 + f64::from(layout.height()),
                    )
                    .inflate(2.0, 2.0);
                    total = union_px(
                        total,
                        logical_to_px([r.x0, r.y0, r.x1, r.y1], self.scale, bounds),
                    );
                }
                (total, total != clip_px)
            }
        };

        self.render_region(region, seed, |ctx, resources| {
            if let Some([x, y, w, h]) = frame.clip {
                ctx.push_clip_rect(&Rect::new(
                    f64::from(x),
                    f64::from(y),
                    f64::from(x + w),
                    f64::from(y + h),
                ));
            }
            atoms::backdrop(ctx, frozen, style.background_color, frame.size);
            if frame.clip.is_some() {
                ctx.pop_clip();
            }

            ctx.set_blend_mode(if frozen.is_some() {
                BLEND_OVER
            } else {
                BLEND_COPY
            });
            for &b in frame.boxes {
                atoms::filled_box(ctx, b, style.box_color);
            }

            let [sx, sy, ex, ey] = frame.selection;
            let sel = [sx, sy, ex - sx, ey - sy];
            if let Some(frozen) = frozen {
                // The screenshot shows undimmed inside the selection.
                let clip = Rect::new(sx, sy, ex, ey).abs();
                if clip.width() > 0.0 && clip.height() > 0.0 {
                    ctx.push_clip_rect(&clip);
                    atoms::screenshot(ctx, frozen, frame.size);
                    ctx.pop_clip();
                }
                ctx.set_blend_mode(BLEND_OVER);
            }
            atoms::rect(
                ctx,
                sel,
                style.foreground_color,
                style.border_text_color,
                style.border_weight,
            );

            if frame.handles {
                let radius = handle_radius(style);
                for at in [(sx, sy), (ex, sy), (sx, ey), (ex, ey)] {
                    atoms::handle(
                        ctx,
                        at,
                        radius,
                        style.border_text_color,
                        style.background_color,
                    );
                }
            }

            if let Some((at, ref layout)) = label_layout {
                ctx.set_blend_mode(BLEND_OVER);
                atoms::set_color(ctx, style.border_text_color);
                atoms::text(ctx, resources, layout, at);
            }
        });
        Ok(())
    }
}

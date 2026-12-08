//! One output's drawing state: a `vello_cpu` renderer over the output's pixels, scaled so
//! drawing is in logical pixels, with the style, `parley` text layout state and the frozen
//! backdrop.

use std::borrow::Cow;
use std::cell::RefCell;
use std::sync::{Arc, Mutex, OnceLock};

use parley::{
    FontContext, FontFamily, FontWeight, GenericFamily, Layout, LayoutContext, StyleProperty,
};
use thiserror::Error;
use vello_cpu::color::{AlphaColor, PremulRgba8, Srgb};
use vello_cpu::kurbo::Affine;
use vello_cpu::peniko::ImageAlphaType;
use vello_cpu::{
    PixelMetadata, Pixmap, PixmapMut, RasterizerSettings, RenderContext, ResetOptions, Resources,
    TargetInit,
};
use waysip_core::{Color, Image, Style};

#[cfg(test)]
mod tests;

/// Upper bound on font size in points so malformed inputs never overflow layout math.
const MAX_FONT_POINTS: i32 = 10_000;

/// Why a canvas couldn't be made.
#[derive(Debug, Error)]
pub enum CanvasError {
    /// The buffer's size doesn't fit the pixels asked for.
    #[error("a {width}x{height} canvas needs {needed} bytes, the buffer has {len}")]
    BufferSize {
        /// Pixels across.
        width: i32,
        /// Pixels down.
        height: i32,
        /// The bytes it needs.
        needed: usize,
        /// The bytes given.
        len: usize,
    },
    /// The canvas or backdrop dimensions exceed renderer limits.
    #[error("invalid size {width}x{height}")]
    InvalidSize {
        /// Pixels across.
        width: i32,
        /// Pixels down.
        height: i32,
    },
}

/// Mutable rendering state held behind `Canvas`'s interior mutability.
pub(crate) struct CanvasState {
    buffer: Box<dyn AsMut<[u8]> + Send>,
    ctx: RenderContext,
    resources: Resources,
    layout_cx: LayoutContext<()>,
    scratch: Vec<u8>,
}

/// An output's canvas.
pub struct Canvas {
    pub(crate) state: RefCell<CanvasState>,
    pub(crate) width: u16,
    pub(crate) height: u16,
    pub(crate) stride: usize,
    pub(crate) scale: i32,
    pub(crate) style: Style,
    pub(crate) frozen: Option<Arc<Pixmap>>,
}

impl std::fmt::Debug for Canvas {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Canvas")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("scale", &self.scale)
            .field("style", &self.style)
            .field("frozen", &self.frozen.is_some())
            .finish_non_exhaustive()
    }
}

/// Process-wide font database, initialized lazily on first text layout so canvases that
/// never draw text skip font discovery and multi-monitor overlays share one lookup.
fn font_context() -> &'static Mutex<FontContext> {
    static FONTS: OnceLock<Mutex<FontContext>> = OnceLock::new();
    FONTS.get_or_init(|| Mutex::new(FontContext::new()))
}

/// Converts a style's point size to logical pixels (at 96 DPI), clamped to a sane range.
pub(crate) fn font_size_px(points: i32) -> f32 {
    (points.clamp(1, MAX_FONT_POINTS) as f32) * (96.0 / 72.0)
}

/// Maps a style's font family name (including Pango-style generic aliases like `"Sans"`)
/// to a `parley` font family.
fn font_family(name: &str) -> FontFamily<'_> {
    match name.trim().to_ascii_lowercase().as_str() {
        "sans" | "sans-serif" => FontFamily::from(GenericFamily::SansSerif),
        "serif" => FontFamily::from(GenericFamily::Serif),
        "mono" | "monospace" => FontFamily::from(GenericFamily::Monospace),
        _ => FontFamily::Source(Cow::Borrowed(name)),
    }
}

/// Converts a `waysip_core::Color` to `vello_cpu`'s sRGB alpha color.
pub(crate) fn color_to_vello(color: Color) -> AlphaColor<Srgb> {
    AlphaColor::new([
        color.r as f32,
        color.g as f32,
        color.b as f32,
        color.a as f32,
    ])
}

/// Packs one premultiplied RGBA8 pixel into native-endian Wayland `Argb8888` (`0xAARRGGBB`)
/// bytes.
#[inline]
fn rgba_to_argb_bytes(r: u8, g: u8, b: u8, a: u8) -> [u8; 4] {
    ((u32::from(a) << 24) | (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)).to_ne_bytes()
}

/// Unpacks native-endian Wayland `Argb8888` (`0xAARRGGBB`) bytes into premultiplied RGBA8.
#[inline]
fn argb_bytes_to_rgba(bytes: [u8; 4]) -> [u8; 4] {
    let px = u32::from_ne_bytes(bytes);
    [
        ((px >> 16) & 0xff) as u8,
        ((px >> 8) & 0xff) as u8,
        (px & 0xff) as u8,
        ((px >> 24) & 0xff) as u8,
    ]
}

impl Canvas {
    /// The bytes per row of a `width`-pixel canvas, or `None` past the renderer's limits.
    pub fn stride(width: i32) -> Option<i32> {
        u16::try_from(width)
            .ok()
            .and_then(|w| i32::from(w).checked_mul(4))
    }

    /// A canvas drawing into `buffer`, `(width, height)` pixels of premultiplied ARGB, row
    /// by row [`Canvas::stride`] bytes apart. Drawing is scaled by `scale`, so callers draw
    /// in logical pixels. It starts painted with the resting backdrop: `backdrop` (if any)
    /// dimmed by the style's background colour.
    ///
    /// # Errors
    ///
    /// [`CanvasError::BufferSize`] when `buffer` is too small or negative dimensions are
    /// given; [`CanvasError::InvalidSize`] when dimensions exceed the renderer's limits.
    pub fn new(
        mut buffer: impl AsMut<[u8]> + Send + 'static,
        (width, height): (i32, i32),
        scale: i32,
        style: Style,
        backdrop: Option<&Image>,
    ) -> Result<Self, CanvasError> {
        let size_error = |len| CanvasError::BufferSize {
            width,
            height,
            needed: Self::stride(width)
                .zip(usize::try_from(height).ok())
                .and_then(|(s, h)| (s as usize).checked_mul(h))
                .unwrap_or(usize::MAX),
            len,
        };
        let stride = Self::stride(width).ok_or_else(|| size_error(buffer.as_mut().len()))?;
        let needed = usize::try_from(height)
            .ok()
            .and_then(|h| h.checked_mul(stride as usize))
            .ok_or_else(|| size_error(buffer.as_mut().len()))?;
        if buffer.as_mut().len() < needed {
            return Err(size_error(buffer.as_mut().len()));
        }
        let w = u16::try_from(width).map_err(|_| CanvasError::InvalidSize { width, height })?;
        let h = u16::try_from(height).map_err(|_| CanvasError::InvalidSize { width, height })?;
        let scale = scale.max(1);
        let frozen = backdrop.map(image_pixmap).transpose()?;
        let state = CanvasState {
            buffer: Box::new(buffer),
            ctx: RenderContext::new(w.max(1), h.max(1)),
            resources: Resources::new(),
            layout_cx: LayoutContext::new(),
            scratch: Vec::new(),
        };
        let canvas = Self {
            state: RefCell::new(state),
            width: w,
            height: h,
            stride: stride as usize,
            scale,
            style,
            frozen,
        };
        if canvas.frozen.is_some() {
            let logical = (width / scale, height / scale);
            canvas.render_region([0, 0, w, h], false, |ctx, _| {
                crate::atoms::backdrop(
                    ctx,
                    canvas.frozen.as_ref(),
                    canvas.style.background_color,
                    logical,
                );
            });
        } else {
            canvas.fill_solid(canvas.style.background_color);
        }
        Ok(canvas)
    }

    /// The style it draws with.
    pub fn style(&self) -> &Style {
        &self.style
    }

    /// Writes what is drawn so far to the buffer.
    ///
    /// Drawing operations commit pixels to the output buffer as they finish, so this is a
    /// no-op kept for callers that flush before presenting a shared-memory surface.
    pub fn flush(&self) {}

    /// Shapes `text` into a single-style `parley` layout in logical pixels.
    pub(crate) fn layout_text(&self, text: &str, bold: bool) -> Layout<()> {
        let mut state = self.state.borrow_mut();
        let mut font_cx = font_context()
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let mut builder = state
            .layout_cx
            .ranged_builder(&mut font_cx, text, 1.0, true);
        builder.push_default(StyleProperty::FontFamily(font_family(
            self.style.font_name.as_str(),
        )));
        builder.push_default(StyleProperty::FontSize(font_size_px(self.style.font_size)));
        builder.push_default(StyleProperty::FontWeight(if bold {
            FontWeight::BOLD
        } else {
            FontWeight::NORMAL
        }));
        let mut layout = builder.build(text);
        layout.break_all_lines(None);
        layout
    }

    /// Fills the entire output buffer with one solid premultiplied color without allocating
    /// a rasterizer scratch buffer.
    pub(crate) fn fill_solid(&self, color: Color) {
        if self.width == 0 || self.height == 0 {
            return;
        }
        let PremulRgba8 { r, g, b, a } = color_to_vello(color).premultiply().to_rgba8();
        let pixel = rgba_to_argb_bytes(r, g, b, a);
        let mut state = self.state.borrow_mut();
        let buf = (*state.buffer).as_mut();
        let row_bytes = usize::from(self.width) * 4;
        for y in 0..usize::from(self.height) {
            let row_start = y * self.stride;
            let row = &mut buf[row_start..row_start + row_bytes];
            if pixel == [0, 0, 0, 0] {
                row.fill(0);
            } else {
                for px in row.as_chunks_mut::<4>().0 {
                    *px = pixel;
                }
            }
        }
    }

    /// Rasterizes `draw` over the physical pixel region `[rx0, ry0, rx1, ry1)` and writes the
    /// result into the output buffer.
    ///
    /// When `seed` is `true`, existing buffer pixels inside the region are loaded first so
    /// incremental draws compose over them; when `false`, the region starts cleared and the
    /// caller is expected to cover every pixel (for instance with [`crate::atoms::backdrop`]).
    pub(crate) fn render_region(
        &self,
        [rx0, ry0, rx1, ry1]: [u16; 4],
        seed: bool,
        draw: impl FnOnce(&mut RenderContext, &mut Resources),
    ) {
        if rx0 >= rx1 || ry0 >= ry1 {
            return;
        }
        let rw = rx1 - rx0;
        let rh = ry1 - ry0;
        let needed = usize::from(rw) * usize::from(rh) * 4;
        let mut state = self.state.borrow_mut();
        if state.scratch.len() < needed {
            state.scratch.resize(needed, 0);
        }

        let seed_pixmap = if seed {
            let buf = (*state.buffer).as_mut();
            let rw_usize = usize::from(rw);
            let mut data = Vec::with_capacity(needed);
            for row in 0..usize::from(rh) {
                let src_start = (usize::from(ry0) + row) * self.stride + usize::from(rx0) * 4;
                let src_row = &buf[src_start..src_start + rw_usize * 4];
                for &src_px in src_row.as_chunks::<4>().0 {
                    data.extend_from_slice(&argb_bytes_to_rgba(src_px));
                }
            }
            Some(Arc::new(Pixmap::from_parts(
                data,
                rw,
                rh,
                PixelMetadata::new(ImageAlphaType::AlphaPremultiplied, true),
            )))
        } else {
            None
        };

        let CanvasState {
            buffer,
            ctx,
            resources,
            scratch,
            ..
        } = &mut *state;

        ctx.reset_with(ResetOptions {
            size: Some((rw, rh)),
            shrink: false,
        });
        if let Some(pixmap) = seed_pixmap {
            let image = vello_cpu::Image {
                image: vello_cpu::ImageSource::Pixmap(pixmap),
                sampler: vello_cpu::peniko::ImageSampler {
                    x_extend: vello_cpu::peniko::Extend::Pad,
                    y_extend: vello_cpu::peniko::Extend::Pad,
                    quality: vello_cpu::peniko::ImageQuality::Low,
                    alpha: 1.0,
                },
            };
            ctx.set_blend_mode(crate::atoms::BLEND_COPY);
            ctx.set_paint(image);
            ctx.fill_rect(&vello_cpu::kurbo::Rect::new(
                0.0,
                0.0,
                f64::from(rw),
                f64::from(rh),
            ));
            ctx.set_blend_mode(crate::atoms::BLEND_OVER);
        }
        let base = Affine::translate((-f64::from(rx0), -f64::from(ry0)))
            * Affine::scale(f64::from(self.scale));
        ctx.set_transform(base);

        draw(ctx, resources);

        ctx.flush();
        let target = PixmapMut::new(rw, rh, &mut scratch[..needed])
            .expect("scratch slice sized to rw * rh * 4");
        ctx.render_with(
            target,
            resources,
            RasterizerSettings {
                target_init: TargetInit::Clear(AlphaColor::TRANSPARENT),
                ..Default::default()
            },
        );

        let buf = (**buffer).as_mut();
        let rw_usize = usize::from(rw);
        for row in 0..usize::from(rh) {
            let src_start = row * rw_usize * 4;
            let dst_start = (usize::from(ry0) + row) * self.stride + usize::from(rx0) * 4;
            let src_row = &scratch[src_start..src_start + rw_usize * 4];
            let dst_row = &mut buf[dst_start..dst_start + rw_usize * 4];
            for (&src_px, dst_px) in src_row
                .as_chunks::<4>()
                .0
                .iter()
                .zip(dst_row.as_chunks_mut::<4>().0)
            {
                *dst_px = rgba_to_argb_bytes(src_px[0], src_px[1], src_px[2], src_px[3]);
            }
        }
    }
}

/// Converts a premultiplied ARGB32 `waysip_core::Image` into a `vello_cpu::Pixmap`.
fn image_pixmap(image: &Image) -> Result<Arc<Pixmap>, CanvasError> {
    let w = u16::try_from(image.width()).map_err(|_| CanvasError::InvalidSize {
        width: image.width().min(i32::MAX as u32) as i32,
        height: image.height().min(i32::MAX as u32) as i32,
    })?;
    let h = u16::try_from(image.height()).map_err(|_| CanvasError::InvalidSize {
        width: image.width().min(i32::MAX as u32) as i32,
        height: image.height().min(i32::MAX as u32) as i32,
    })?;
    let mut data = Vec::with_capacity(usize::from(w) * usize::from(h) * 4);
    let mut may_have_transparency = false;
    for &px in image.pixels() {
        let a = ((px >> 24) & 0xff) as u8;
        if a != 255 {
            may_have_transparency = true;
        }
        data.extend_from_slice(&[
            ((px >> 16) & 0xff) as u8,
            ((px >> 8) & 0xff) as u8,
            (px & 0xff) as u8,
            a,
        ]);
    }
    Ok(Arc::new(Pixmap::from_parts(
        data,
        w,
        h,
        PixelMetadata::new(ImageAlphaType::AlphaPremultiplied, may_have_transparency),
    )))
}

#[cfg(test)]
impl Canvas {
    /// One pixel, as drawn so far.
    pub(crate) fn pixel(&self, x: usize, y: usize) -> u32 {
        let mut state = self.state.borrow_mut();
        let data = (*state.buffer).as_mut();
        let i = y * self.stride + x * 4;
        u32::from_ne_bytes(data[i..i + 4].try_into().unwrap())
    }

    /// How many pixels in `[x1, y1, x2, y2)` match `pred`.
    pub(crate) fn count(&self, [x1, y1, x2, y2]: [usize; 4], pred: impl Fn(u32) -> bool) -> usize {
        (y1..y2)
            .flat_map(|y| (x1..x2).map(move |x| (x, y)))
            .filter(|&(x, y)| pred(self.pixel(x, y)))
            .count()
    }
}

/// A `(width, height)` canvas at `scale` over a buffer of its own.
#[cfg(test)]
pub(crate) fn test_canvas(
    (width, height): (i32, i32),
    scale: i32,
    style: Style,
    backdrop: Option<&Image>,
) -> Canvas {
    let len = Canvas::stride(width).unwrap() as usize * height as usize;
    Canvas::new(vec![0u8; len], (width, height), scale, style, backdrop).unwrap()
}

/// An opaque colour.
#[cfg(test)]
pub(crate) fn opaque(r: f64, g: f64, b: f64) -> waysip_core::Color {
    waysip_core::Color { r, g, b, a: 1.0 }
}

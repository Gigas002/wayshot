//! One output's drawing state: a cairo context over the output's pixels, scaled so drawing
//! is in logical pixels, with the style and the frozen backdrop.

use std::cell::OnceCell;

use cairo::{Context, Format, ImageSurface};
use thiserror::Error;
use waysip_core::{Image, Style};

#[cfg(test)]
mod tests;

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
    /// cairo refused the size, the buffer or the backdrop.
    #[error("cairo: {0}")]
    Cairo(#[from] cairo::Error),
}

/// An output's canvas.
pub struct Canvas {
    pub(crate) cr: Context,
    pub(crate) style: Style,
    pub(crate) frozen: Option<ImageSurface>,
    pub(crate) layout: OnceCell<pango::Layout>,
    pub(crate) font_normal: OnceCell<pango::FontDescription>,
    pub(crate) font_bold: OnceCell<pango::FontDescription>,
}

impl std::fmt::Debug for Canvas {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Canvas")
            .field("style", &self.style)
            .field("frozen", &self.frozen.is_some())
            .finish_non_exhaustive()
    }
}

impl Canvas {
    /// The bytes per row of a `width`-pixel canvas, or `None` past cairo's limits.
    pub fn stride(width: i32) -> Option<i32> {
        u32::try_from(width)
            .ok()
            .and_then(|w| Format::ARgb32.stride_for_width(w).ok())
    }

    /// A canvas drawing into `buffer`, `(width, height)` pixels of premultiplied ARGB, row
    /// by row [`Canvas::stride`] bytes apart. Drawing is scaled by `scale`, so callers draw
    /// in logical pixels. It starts painted with the resting backdrop: `backdrop` (if any)
    /// dimmed by the style's background colour.
    ///
    /// # Errors
    ///
    /// [`CanvasError::BufferSize`] when `buffer` is too small; cairo's errors.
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
        let surface = ImageSurface::create_for_data(buffer, Format::ARgb32, width, height, stride)?;
        let cr = Context::new(&surface)?;
        let scale = scale.max(1);
        cr.scale(f64::from(scale), f64::from(scale));
        let frozen = backdrop.map(image_surface).transpose()?;
        let canvas = Self {
            cr,
            style,
            frozen,
            layout: OnceCell::new(),
            font_normal: OnceCell::new(),
            font_bold: OnceCell::new(),
        };
        crate::atoms::backdrop(
            &canvas.cr,
            canvas.frozen.as_ref(),
            canvas.style.background_color,
            (width / scale, height / scale),
        )?;
        Ok(canvas)
    }

    /// The style it draws with.
    pub fn style(&self) -> &Style {
        &self.style
    }

    /// Writes what is drawn so far to the buffer.
    pub fn flush(&self) {
        self.cr.target().flush();
    }

    /// The text layout, made on first use from the (scaled) context.
    pub(crate) fn layout(&self) -> &pango::Layout {
        self.layout
            .get_or_init(|| pangocairo::functions::create_layout(&self.cr))
    }

    /// The label's font (bold) or the panel's (normal), in the style's family and size.
    pub(crate) fn font(&self, bold: bool) -> &pango::FontDescription {
        let (cell, weight) = if bold {
            (&self.font_bold, pango::Weight::Bold)
        } else {
            (&self.font_normal, pango::Weight::Normal)
        };
        cell.get_or_init(|| {
            let mut desc = pango::FontDescription::new();
            desc.set_family(self.style.font_name.as_str());
            desc.set_weight(weight);
            desc.set_size(self.style.font_size.max(1).saturating_mul(pango::SCALE));
            desc
        })
    }
}

/// The image as a cairo surface.
fn image_surface(image: &Image) -> Result<ImageSurface, cairo::Error> {
    let width = i32::try_from(image.width()).map_err(|_| cairo::Error::InvalidSize)?;
    let height = i32::try_from(image.height()).map_err(|_| cairo::Error::InvalidSize)?;
    let stride = Canvas::stride(width).ok_or(cairo::Error::InvalidStride)? as usize;
    let mut data = vec![0u8; stride * image.height() as usize];
    for (src, dst) in image
        .pixels()
        .chunks_exact(image.width() as usize)
        .zip(data.chunks_exact_mut(stride))
    {
        for (px, out) in src.iter().zip(dst.as_chunks_mut::<4>().0) {
            *out = px.to_ne_bytes();
        }
    }
    ImageSurface::create_for_data(data, Format::ARgb32, width, height, stride as i32)
}

#[cfg(test)]
impl Canvas {
    /// One pixel, as drawn so far.
    pub(crate) fn pixel(&self, x: usize, y: usize) -> u32 {
        let surface = ImageSurface::try_from(self.cr.target()).unwrap();
        surface.flush();
        let i = y * surface.stride() as usize + x * 4;
        let mut px = 0;
        surface
            .with_data(|data| px = u32::from_ne_bytes(data[i..i + 4].try_into().unwrap()))
            .unwrap();
        px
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

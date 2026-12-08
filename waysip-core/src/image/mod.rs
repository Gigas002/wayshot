//! A picture as plain pixels: what `--freeze` shows behind the overlay.

#[cfg(test)]
mod tests;

/// An image of `width` by `height` pixels, row by row, each a premultiplied ARGB value
/// (`0xAARRGGBB`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    width: u32,
    height: u32,
    pixels: Vec<u32>,
}

impl Image {
    /// An image from its pixels, or `None` when it is empty or `pixels` isn't
    /// `width * height` long.
    pub fn new(width: u32, height: u32, pixels: Vec<u32>) -> Option<Self> {
        let len = usize::try_from(width)
            .ok()?
            .checked_mul(usize::try_from(height).ok()?)?;
        (len > 0 && pixels.len() == len).then_some(Self {
            width,
            height,
            pixels,
        })
    }

    /// An image from straight (not premultiplied) RGBA bytes, four per pixel, or `None`
    /// as for [`Image::new`].
    pub fn from_rgba(width: u32, height: u32, rgba: &[u8]) -> Option<Self> {
        let len = usize::try_from(width)
            .ok()?
            .checked_mul(usize::try_from(height).ok()?)?;
        if len == 0 {
            return None;
        }
        let (pixels, rest) = rgba.as_chunks::<4>();
        if !rest.is_empty() || pixels.len() != len {
            return None;
        }
        let pixels = pixels
            .iter()
            .map(|px| {
                let [r, g, b, a] = px.map(u32::from);
                let (r, g, b) = if a == 255 {
                    (r, g, b)
                } else {
                    (r * a / 255, g * a / 255, b * a / 255)
                };
                (a << 24) | (r << 16) | (g << 8) | b
            })
            .collect();
        Some(Self {
            width,
            height,
            pixels,
        })
    }

    /// The width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// The height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The pixels, row by row.
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }
}

//! Pixel color conversion (RGB to HSL) and textual formatting for the color picker.

#[cfg(test)]
mod tests;

/// Textual output format for a picked RGBA pixel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ColorOutput {
    /// Human-readable multi-line RGBA, float RGBA, and hex summary.
    #[default]
    Plain,
    /// `#rrggbb`.
    Hex,
    /// `#rrggbbaa`.
    HexAlpha,
    /// `rgb(r, g, b)`.
    Rgb,
    /// `rgba(r, g, b, a.aa)`.
    Rgba,
    /// `hsl(h, s%, l%)`.
    Hsl,
}

/// Converts an 8-bit RGB triple into `(hue 0..360, saturation 0..=100, lightness 0..=100)`.
pub fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (u16, u8, u8) {
    let r = f32::from(r) / 255.0;
    let g = f32::from(g) / 255.0;
    let b = f32::from(b) / 255.0;

    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;

    let l = (max + min) / 2.0;

    let s = if delta == 0.0 {
        0.0
    } else {
        delta / (1.0 - (2.0 * l - 1.0).abs())
    };

    let h = if delta == 0.0 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / delta) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };

    let h = ((h + 360.0) % 360.0) as u16;
    let s = (s * 100.0).round() as u8;
    let l = (l * 100.0).round() as u8;
    (h, s, l)
}

/// Formats `[r, g, b, a]` according to `format` (without trailing newline).
pub fn format_pixel([r, g, b, a]: [u8; 4], format: ColorOutput) -> String {
    match format {
        ColorOutput::Hex => format!("#{r:02x}{g:02x}{b:02x}"),
        ColorOutput::HexAlpha => format!("#{r:02x}{g:02x}{b:02x}{a:02x}"),
        ColorOutput::Rgb => format!("rgb({r}, {g}, {b})"),
        ColorOutput::Rgba => format!("rgba({r}, {g}, {b}, {:.2})", f32::from(a) / 255.0),
        ColorOutput::Hsl => {
            let (h, s, l) = rgb_to_hsl(r, g, b);
            format!("hsl({h}, {s}%, {l}%)")
        }
        ColorOutput::Plain => format!(
            "RGBA       : R:{r}, G:{g}, B:{b}, A:{a}\n\
             RGBA(float): R:{:.2}, G:{:.2}, B:{:.2}, A:{:.2}\n\
             16hex      : #{r:02x}{g:02x}{b:02x}{a:02x}",
            f32::from(r) / 255.0,
            f32::from(g) / 255.0,
            f32::from(b) / 255.0,
            f32::from(a) / 255.0,
        ),
    }
}

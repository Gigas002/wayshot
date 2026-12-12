//! A pixel's color, converted to HSL and formatted for output.

use std::fmt;
use std::str::FromStr;

use crate::Error;

#[cfg(test)]
mod tests;

/// An 8-bit RGBA color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha: 255 is opaque.
    pub a: u8,
}

impl From<[u8; 4]> for Color {
    fn from([r, g, b, a]: [u8; 4]) -> Self {
        Self { r, g, b, a }
    }
}

/// How a picked color is printed.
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

impl ColorOutput {
    /// Every format, in the order `--help` lists them.
    pub const ALL: [Self; 6] = [
        Self::Plain,
        Self::Hex,
        Self::HexAlpha,
        Self::Rgb,
        Self::Rgba,
        Self::Hsl,
    ];

    /// The format's name on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Hex => "hex",
            Self::HexAlpha => "hexalpha",
            Self::Rgb => "rgb",
            Self::Rgba => "rgba",
            Self::Hsl => "hsl",
        }
    }
}

impl FromStr for ColorOutput {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self, Error> {
        Self::ALL
            .into_iter()
            .find(|format| format.name() == name)
            .ok_or_else(|| Error::UnknownFormat(name.to_string()))
    }
}

impl fmt::Display for ColorOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl Color {
    /// `(hue 0..360, saturation 0..=100, lightness 0..=100)`; alpha is ignored.
    pub fn hsl(self) -> (u16, u8, u8) {
        let r = f32::from(self.r) / 255.0;
        let g = f32::from(self.g) / 255.0;
        let b = f32::from(self.b) / 255.0;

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

    /// The color in `format`, without a trailing newline.
    pub fn format(self, format: ColorOutput) -> String {
        let Self { r, g, b, a } = self;
        match format {
            ColorOutput::Hex => format!("#{r:02x}{g:02x}{b:02x}"),
            ColorOutput::HexAlpha => format!("#{r:02x}{g:02x}{b:02x}{a:02x}"),
            ColorOutput::Rgb => format!("rgb({r}, {g}, {b})"),
            ColorOutput::Rgba => format!("rgba({r}, {g}, {b}, {:.2})", f32::from(a) / 255.0),
            ColorOutput::Hsl => {
                let (h, s, l) = self.hsl();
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
}

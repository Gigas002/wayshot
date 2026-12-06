//! Colours and the overlay's style, as plain values; how they are drawn is the design
//! system's.

use crate::error::ColorError;

#[cfg(test)]
mod tests;

/// A colour with alpha, each channel from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    /// Red.
    pub r: f64,
    /// Green.
    pub g: f64,
    /// Blue.
    pub b: f64,
    /// Opacity.
    pub a: f64,
}

impl Default for Color {
    /// Black at half opacity.
    fn default() -> Self {
        Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.5,
        }
    }
}

impl Color {
    /// Parses `#rrggbbaa` (the `#` is optional).
    ///
    /// # Errors
    ///
    /// [`ColorError::InvalidColorFormat`] unless it is eight hex digits.
    pub fn hex_to_color(colorhex: String) -> Result<Color, ColorError> {
        let stripped_color = colorhex.trim_start_matches('#');

        if stripped_color.len() != 8 || !stripped_color.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(ColorError::InvalidColorFormat(colorhex.to_string()));
        }
        let channel = |i: usize| -> Result<f64, ColorError> {
            Ok(f64::from(u8::from_str_radix(&stripped_color[i..i + 2], 16)?) / 255.0)
        };
        Ok(Color {
            r: channel(0)?,
            g: channel(2)?,
            b: channel(4)?,
            a: channel(6)?,
        })
    }
}

/// How the overlay looks: its colours, the border's weight and the label's font.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    /// The dimmed backdrop outside the selection (`-b`), and the output panel's box.
    pub background_color: Color,
    /// The selection's fill (`-s`).
    pub foreground_color: Color,
    /// The selection's border and the label's text (`-c`).
    pub border_text_color: Color,
    /// The fill of predefined boxes (`-B`).
    pub box_color: Color,
    /// The selection border's width, in logical pixels (`-w`).
    pub border_weight: f64,
    /// The label's size, in points (`-S`).
    pub font_size: i32,
    /// The label's font family (`-F`).
    pub font_name: String,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            // #66666680
            background_color: Color {
                r: 0.4,
                g: 0.4,
                b: 0.4,
                a: 0.5,
            },
            // #00000000
            foreground_color: Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            },
            // #000000ff
            border_text_color: Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
            // #66666680
            box_color: Color {
                r: 0.4,
                g: 0.4,
                b: 0.4,
                a: 0.5,
            },
            border_weight: 1.0,
            font_size: 12,
            font_name: "Sans".to_string(),
        }
    }
}

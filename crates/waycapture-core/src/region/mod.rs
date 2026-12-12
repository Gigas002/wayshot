//! Points, sizes, logical regions, embedded intersections, physical crop calculation,
//! and slurp-style geometry parsing.

use std::cmp;
use std::fmt;

use crate::error::CoreError;

#[cfg(test)]
mod tests;

/// A 2D point in logical or pixel coordinates: whole pixels by default, `Position<f64>`
/// for a pointer between pixels.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct Position<T = i32> {
    /// Horizontal coordinate, rightwards.
    pub x: T,
    /// Vertical coordinate, downwards.
    pub y: T,
}

/// A 2D size.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct Size<T = u32> {
    /// Width.
    pub width: T,
    /// Height.
    pub height: T,
}

impl<T> From<(T, T)> for Size<T> {
    fn from((width, height): (T, T)) -> Self {
        Self { width, height }
    }
}

/// A rectangle in an unspecified coordinate system.
///
/// Prefer [`LogicalRegion`] or [`EmbeddedRegion`] when the coordinate system matters.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct Region {
    /// Top-left corner of the region.
    pub position: Position,
    /// Dimensions of the region.
    pub size: Size,
}

/// A [`Region`] in the global Wayland logical output coordinate system.
///
/// Top-left is `(0, 0)` (coordinates may be negative in multi-output layouts) and any
/// output transforms and scaling have already been applied.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq, Hash)]
pub struct LogicalRegion {
    /// Underlying rectangle.
    pub inner: Region,
}

/// A region contained inside another [`LogicalRegion`] (typically a single output).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct EmbeddedRegion {
    /// The containing region (e.g. an output's logical bounds).
    pub relative_to: LogicalRegion,
    /// The intersected rectangle relative to `relative_to`'s origin.
    pub inner: Region,
}

impl EmbeddedRegion {
    /// Intersects `viewport` with `relative_to`, returning the portion of `viewport`
    /// inside `relative_to` in coordinates relative to `relative_to`'s origin, or `None`
    /// when they do not overlap.
    pub fn new(viewport: LogicalRegion, relative_to: LogicalRegion) -> Option<Self> {
        let x_relative =
            i64::from(viewport.inner.position.x) - i64::from(relative_to.inner.position.x);
        let y_relative =
            i64::from(viewport.inner.position.y) - i64::from(relative_to.inner.position.y);

        let x1 = cmp::max(x_relative, 0);
        let x2 = cmp::min(
            x_relative + i64::from(viewport.inner.size.width),
            i64::from(relative_to.inner.size.width),
        );
        let width = u32::try_from(x2 - x1).ok().filter(|&w| w >= 1)?;

        let y1 = cmp::max(y_relative, 0);
        let y2 = cmp::min(
            y_relative + i64::from(viewport.inner.size.height),
            i64::from(relative_to.inner.size.height),
        );
        let height = u32::try_from(y2 - y1).ok().filter(|&h| h >= 1)?;

        Some(Self {
            relative_to,
            inner: Region {
                position: Position {
                    x: i32::try_from(x1).ok()?,
                    y: i32::try_from(y1).ok()?,
                },
                size: Size { width, height },
            },
        })
    }

    /// Converts this embedded region back into global logical coordinates.
    pub fn logical(&self) -> LogicalRegion {
        LogicalRegion {
            inner: Region {
                position: Position {
                    x: self
                        .relative_to
                        .inner
                        .position
                        .x
                        .saturating_add(self.inner.position.x),
                    y: self
                        .relative_to
                        .inner
                        .position
                        .y
                        .saturating_add(self.inner.position.y),
                },
                size: self.inner.size,
            },
        }
    }
}

/// Computes the tight bounding [`LogicalRegion`] enclosing all `regions`.
///
/// # Errors
///
/// Returns [`CoreError::NoOutputs`] if `regions` is empty.
pub fn bounding_box(regions: &[LogicalRegion]) -> Result<LogicalRegion, CoreError> {
    if regions.is_empty() {
        return Err(CoreError::NoOutputs);
    }
    let x1 = regions
        .iter()
        .map(|r| i64::from(r.inner.position.x))
        .min()
        .ok_or(CoreError::NoOutputs)?;
    let y1 = regions
        .iter()
        .map(|r| i64::from(r.inner.position.y))
        .min()
        .ok_or(CoreError::NoOutputs)?;
    let x2 = regions
        .iter()
        .map(|r| i64::from(r.inner.position.x) + i64::from(r.inner.size.width))
        .max()
        .ok_or(CoreError::NoOutputs)?;
    let y2 = regions
        .iter()
        .map(|r| i64::from(r.inner.position.y) + i64::from(r.inner.size.height))
        .max()
        .ok_or(CoreError::NoOutputs)?;

    Ok(LogicalRegion {
        inner: Region {
            position: Position {
                x: x1 as i32,
                y: y1 as i32,
            },
            size: Size {
                width: u32::try_from(x2 - x1).unwrap_or(u32::MAX),
                height: u32::try_from(y2 - y1).unwrap_or(u32::MAX),
            },
        },
    })
}

/// Maps `embedded` (logical, relative to its output) into the pixel coordinates of the
/// output's rotated physical frame of size `physical`.
///
/// Returns `None` if the logical output size is zero or the resulting pixel rectangle is
/// empty.
pub fn physical_crop(embedded: &EmbeddedRegion, physical: Size) -> Option<Region> {
    let logical = embedded.relative_to.inner.size;
    if logical.width == 0 || logical.height == 0 {
        return None;
    }
    let scale_x = f64::from(physical.width) / f64::from(logical.width);
    let scale_y = f64::from(physical.height) / f64::from(logical.height);
    let inner = embedded.inner;
    let edge = |coord: i64, scale: f64, limit: u32, round: fn(f64) -> f64| {
        (round(coord as f64 * scale) as i64).clamp(0, i64::from(limit)) as u32
    };
    let x1 = edge(
        i64::from(inner.position.x),
        scale_x,
        physical.width,
        f64::floor,
    );
    let y1 = edge(
        i64::from(inner.position.y),
        scale_y,
        physical.height,
        f64::floor,
    );
    let x2 = edge(
        i64::from(inner.position.x) + i64::from(inner.size.width),
        scale_x,
        physical.width,
        f64::ceil,
    );
    let y2 = edge(
        i64::from(inner.position.y) + i64::from(inner.size.height),
        scale_y,
        physical.height,
        f64::ceil,
    );
    (x2 > x1 && y2 > y1).then_some(Region {
        position: Position {
            x: x1 as i32,
            y: y1 as i32,
        },
        size: Size {
            width: x2 - x1,
            height: y2 - y1,
        },
    })
}

/// The words of a slurp geometry `x,y WIDTHxHEIGHT [label]`, not yet parsed as numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlurpParts<'a> {
    /// What is left of the comma.
    pub x: &'a str,
    /// What is right of the comma.
    pub y: &'a str,
    /// What is left of the `x`.
    pub width: &'a str,
    /// What is right of the `x`.
    pub height: &'a str,
    /// Anything after the size (slurp's `%l`, such as a window title), trimmed; empty when
    /// there is none.
    pub label: &'a str,
}

/// Splits a slurp geometry `x,y WIDTHxHEIGHT [label]` into its words; surrounding
/// whitespace is ignored.
///
/// # Errors
///
/// [`CoreError::InvalidGeometry`] quoting what is missing: the size, the comma or the `x`.
pub fn split_slurp_geometry(s: &str) -> Result<SlurpParts<'_>, CoreError> {
    let trimmed = s.trim();
    let (pos, rest) = trimmed
        .split_once(|c: char| c.is_whitespace())
        .ok_or_else(|| {
            CoreError::InvalidGeometry(format!("expected 'x,y widthxheight', got '{trimmed}'"))
        })?;
    let rest = rest.trim_start();
    let (size, label) = rest
        .split_once(|c: char| c.is_whitespace())
        .unwrap_or((rest, ""));
    let (x, y) = pos
        .split_once(',')
        .ok_or_else(|| CoreError::InvalidGeometry(format!("expected 'x,y', got '{pos}'")))?;
    let (width, height) = size.split_once('x').ok_or_else(|| {
        CoreError::InvalidGeometry(format!("expected 'widthxheight', got '{size}'"))
    })?;
    Ok(SlurpParts {
        x,
        y,
        width,
        height,
        label: label.trim(),
    })
}

/// Parses a slurp/grim geometry string `"x,y widthxheight"` (e.g. `"100,200 300x400"` or
/// `"-1920,0 1920x1080"`) into whole pixels.
///
/// # Errors
///
/// Returns [`CoreError::InvalidGeometry`] naming what was wrong when the string is empty,
/// malformed, has text after the size, or has zero width/height.
pub fn parse_slurp_geometry(s: &str) -> Result<LogicalRegion, CoreError> {
    let parts = split_slurp_geometry(s)?;
    if !parts.label.is_empty() {
        return Err(CoreError::InvalidGeometry(format!(
            "unexpected text after the size: '{}'",
            parts.label
        )));
    }
    let x: i32 = parts
        .x
        .parse()
        .map_err(|_| CoreError::InvalidGeometry(format!("invalid x coordinate: '{}'", parts.x)))?;
    let y: i32 = parts
        .y
        .parse()
        .map_err(|_| CoreError::InvalidGeometry(format!("invalid y coordinate: '{}'", parts.y)))?;
    let w: u32 = parts
        .width
        .parse()
        .map_err(|_| CoreError::InvalidGeometry(format!("invalid width: '{}'", parts.width)))?;
    let h: u32 = parts
        .height
        .parse()
        .map_err(|_| CoreError::InvalidGeometry(format!("invalid height: '{}'", parts.height)))?;
    if w == 0 || h == 0 {
        return Err(CoreError::InvalidGeometry(
            "width and height must be positive".to_string(),
        ));
    }
    Ok(LogicalRegion {
        inner: Region {
            position: Position { x, y },
            size: Size {
                width: w,
                height: h,
            },
        },
    })
}

impl fmt::Display for EmbeddedRegion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{region} relative to {relative_to}",
            region = self.inner,
            relative_to = self.relative_to,
        )
    }
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

impl fmt::Display for Size {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}x{})", self.width, self.height)
    }
}

impl fmt::Display for Region {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.position, self.size)
    }
}

impl fmt::Display for LogicalRegion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.inner)
    }
}

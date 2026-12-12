//! An output as plain values.

use crate::geometry::{Position, Size};

#[cfg(test)]
mod tests;

/// An output: its name and description, where it is in the layout and how big, in
/// logical pixels, and its mode's size in physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenInfo {
    /// The top-left corner in the layout (logical).
    pub position: Position,
    /// The logical size.
    pub screen_size: Size<i32>,
    /// The current mode's size (physical pixels).
    pub output_size: Size<i32>,
    /// The connector name (`DP-1`).
    pub name: String,
    /// The compositor's description (make, model).
    pub description: String,
}

impl ScreenInfo {
    /// The mode's size, in physical pixels.
    pub fn get_wloutput_size(&self) -> Size<i32> {
        self.output_size
    }

    /// The logical size.
    pub fn get_size(&self) -> Size<i32> {
        self.screen_size
    }

    /// The connector name.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// The description.
    pub fn get_description(&self) -> &str {
        &self.description
    }

    /// The top-left corner in the layout.
    pub fn get_position(&self) -> Position {
        self.position
    }
}

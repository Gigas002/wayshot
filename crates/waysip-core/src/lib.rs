//! waysip's domain, without IO: geometry, colours and the style, outputs as plain values,
//! and the selection's state machine, which turns pointer and key events into an area, a
//! point or an output.

pub mod error;
pub mod geometry;
pub mod image;
pub mod output;
pub mod selection;
pub mod style;

pub use geometry::{BoxInfo, Position, Size};
pub use image::Image;
pub use output::ScreenInfo;
pub use selection::{AreaInfo, Selection, SelectionType};
pub use style::{Color, Style};

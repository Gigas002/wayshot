//! waysip's domain, without IO: boxes, colours and the style (over `waycapture-core`'s
//! geometry and outputs),
//! and the selection's state machine, which turns pointer and key events into an area, a
//! point or an output.

pub mod error;
pub mod geometry;
pub mod selection;
pub mod style;

pub use geometry::{BoxInfo, Position, Size};
pub use selection::{AreaInfo, Selection, SelectionType};
pub use style::{Color, Style};
pub use waycapture_core::OutputInfo;

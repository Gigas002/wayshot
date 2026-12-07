//! What can go wrong: the compositor, drawing, and (re-exported from waysip-core) parsing
//! colours and boxes.

use thiserror::Error;
pub use waysip_core::error::{BoxInfoError, ColorError};
use waysip_gui_ui::DrawError;
use waysip_wayland::WaylandError;

#[cfg(test)]
mod tests;

/// Why a selection couldn't run.
#[derive(Debug, Error)]
pub enum WaySipError {
    /// The compositor: no connection, a missing protocol, the connection failing.
    #[error(transparent)]
    Wayland(#[from] WaylandError),
    /// Drawing the overlay.
    #[error("cannot draw the overlay: {0}")]
    Draw(#[from] DrawError),
}

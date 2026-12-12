//! waycast on Wayland: a continuous `ext-image-copy-capture-v1` session into buffers a sink
//! can share, with each frame's damage.

mod buffer;
mod dispatch;
mod error;
mod format;
mod session;

pub use error::{Error, Result};
pub use session::{Captured, Constraints, Session};
/// The connection and outputs a session starts from.
pub use waycapture_wayland::{Error as ConnectError, Output, WayshotConnection};

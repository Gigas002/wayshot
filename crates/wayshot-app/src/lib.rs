//! wayshot's use case: a capture request → frames → image → encoded bytes → `Write`.
//!
//! [`screenshot`] runs against a [`Backend`] port, [`WaylandBackend`] in production and a
//! fake in tests, so the whole flow is tested headlessly.

mod error;
mod screenshot;
mod wayland;

pub use error::Error;
pub use screenshot::{Backend, Request, Target, Toplevel, screenshot, write_screenshot};
pub use wayland::WaylandBackend;

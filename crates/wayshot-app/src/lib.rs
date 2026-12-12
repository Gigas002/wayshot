//! wayshot's use case: a capture request → frames → image → encoded bytes → `Write`.
//!
//! [`screenshot`] runs against wayshot-core's [`Backend`] port, [`WaylandBackend`] in production and a
//! fake in tests, so the whole flow is tested headlessly.

mod error;
mod screenshot;
mod wayland;

pub use error::Error;
pub use screenshot::{Request, screenshot, write_screenshot};
pub use wayland::WaylandBackend;
pub use wayshot_core::{Backend, Target, Toplevel};

/// What the frontend needs of the layers below, so it depends on this crate only.
pub use waycapture_core::{LogicalRegion, parse_slurp_geometry};
/// A capture over Wayland failed.
pub use waycapture_wayland::Error as CaptureError;
pub use wayshot_core::{
    DEFAULT_FILE_NAME_FORMAT, EncodeError, EncodingFormat, FileNameError, encoding, file_name,
};

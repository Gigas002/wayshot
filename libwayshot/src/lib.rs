//! `libwayshot` is a convenient wrapper over Wayland screenshot protocols
//! (`wlr-screencopy` and `ext-image-copy-capture`) that provides a simple API
//! to take screenshots and screencasts.
//!
//! To get started, look at [`WayshotConnection`].

mod connection;
mod convert;
mod dispatch;
#[cfg(feature = "egl")]
mod egl;
mod error;
mod image_util;
pub mod output;
pub mod region;
#[cfg(feature = "screencast")]
pub mod screencast;
mod screencopy;
#[cfg(feature = "testing")]
pub mod testing;

pub use crate::{
    connection::{WayshotConnection, WayshotFrame, WayshotTarget},
    error::{Error, Result},
    output::OutputInfo,
    region::{EmbeddedRegion, LogicalRegion, RegionCapturer, Size, TopLevel},
};

#[cfg(feature = "egl")]
pub use crate::egl::EGLImageGuard;

/// Re-exported Wayland protocol types that appear in `libwayshot`'s public API.
pub mod reexport {
    use wayland_client::protocol::wl_output;
    pub use wayland_client::WEnum;
    pub use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
    pub use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_frame_v1::FailureReason;
    pub use wl_output::{Transform, WlOutput};
}

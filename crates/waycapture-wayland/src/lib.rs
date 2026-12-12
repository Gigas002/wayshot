//! `waycapture-wayland`: what the families share on Wayland. Without features: outputs as
//! [`waycapture_core::OutputInfo`] ([`output`]) and shared memory for buffers ([`shm`]).
//! With `capture`: screenshots and screencasts over `ext-image-copy-capture`; start at
//! `WayshotConnection`.

#[cfg(feature = "capture")]
mod buffer;
#[cfg(feature = "capture")]
mod connection;
#[cfg(feature = "capture")]
mod dispatch;
#[cfg(feature = "egl")]
mod egl;
mod error;
pub mod globals;
pub mod output;
#[cfg(feature = "capture")]
pub mod region;
#[cfg(feature = "capture")]
mod registry;
#[cfg(feature = "screencast")]
pub mod screencast;
#[cfg(feature = "capture")]
mod screencopy;
pub mod shm;
#[cfg(feature = "testing")]
pub mod testing;

#[cfg(feature = "capture")]
pub use crate::{
    buffer::CapturedBuffer,
    connection::{Shot, WayshotConnection, WayshotFrame, WayshotTarget},
    region::{EmbeddedRegion, LogicalRegion, RegionCapturer, Size, TopLevel},
    screencopy::FrameMemory,
};
pub use crate::{
    error::{Error, Result},
    globals::connect,
    output::Output,
};

#[cfg(feature = "dmabuf")]
pub use crate::buffer::DmabufBuffer;
#[cfg(feature = "egl")]
pub use crate::egl::EGLImageGuard;

/// Re-exported Wayland protocol types that appear in `waycapture-wayland`'s public API.
#[cfg(feature = "capture")]
pub mod reexport {
    use wayland_client::protocol::wl_output;
    pub use wayland_client::WEnum;
    pub use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;
    pub use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_frame_v1::FailureReason;
    pub use wl_output::{Transform, WlOutput};
}

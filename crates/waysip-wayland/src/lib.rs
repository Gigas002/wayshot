//! waysip's platform: everything Wayland. It connects (or takes a connection), reads the
//! outputs, shows one layer-shell overlay surface per output over shared-memory buffers,
//! sets the cursor, and turns pointer, keyboard and frame events into plain [`Event`]s.
//!
//! It draws nothing: each surface's buffer goes to a caller-made canvas `C`, and the caller
//! presents what it drew. Every request an event leads to is made when the caller takes
//! the event ([`Overlay::next_event`]), so the requests go out in the order the caller
//! handles events; the one exception is a layer surface's configure, which
//! smithay-client-toolkit acks as it arrives.

pub mod buffer;
pub mod error;
pub mod input;
pub mod outputs;
pub mod overlay;
pub mod scene;
#[cfg(feature = "testing")]
pub mod testing;

mod connection;
mod cursor;

pub use buffer::Buffer;
pub use error::WaylandError;
pub use input::Event;
pub use overlay::Overlay;
pub use scene::{Image, Scene, Solid};
pub use wayland_client::Connection;
pub use waysip_core::OutputInfo;

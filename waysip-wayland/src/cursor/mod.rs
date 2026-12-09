//! The pointer's look: a crosshair while selecting, the compositor's default elsewhere,
//! through the `wp_cursor_shape_v1` protocol.

use wayland_client::QueueHandle;
use wayland_client::protocol::wl_pointer::WlPointer;
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};

use crate::connection::State;

/// Sets the pointer's shape via `wp_cursor_shape_v1`.
#[derive(Debug)]
pub(crate) struct Cursor(WpCursorShapeManagerV1);

impl Cursor {
    pub fn new(manager: WpCursorShapeManagerV1) -> Self {
        Self(manager)
    }

    /// Shows the crosshair or the default cursor for `pointer`.
    pub fn set(&self, crosshair: bool, pointer: &WlPointer, serial: u32, qh: &QueueHandle<State>) {
        let device = self.0.get_pointer(pointer, qh, ());
        let shape = if crosshair {
            wp_cursor_shape_device_v1::Shape::Crosshair
        } else {
            wp_cursor_shape_device_v1::Shape::Default
        };
        device.set_shape(serial, shape);
        device.destroy();
    }

    pub fn destroy(&self) {
        self.0.destroy();
    }
}

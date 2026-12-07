//! The pointer's look: a crosshair while selecting, the compositor's default elsewhere.
//! Through the cursor-shape protocol, or a cursor theme's image where it is missing.

use wayland_client::protocol::{wl_pointer::WlPointer, wl_shm::WlShm, wl_surface::WlSurface};
use wayland_client::{Connection, QueueHandle};
use wayland_cursor::{CursorImageBuffer, CursorTheme};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};

use crate::WaylandError;
use crate::connection::State;

#[cfg(test)]
mod tests;

/// The theme's size, in pixels.
const THEME_SIZE: u32 = 23;

/// The theme's crosshair (or its default arrow), for compositors without cursor-shape.
pub(crate) fn theme_image(conn: &Connection, shm: &WlShm) -> Option<CursorImageBuffer> {
    let mut theme = CursorTheme::load(conn, shm.clone(), THEME_SIZE).ok()?;
    let mut cursor = theme.get_cursor("crosshair");
    if cursor.is_none() {
        cursor = theme.get_cursor("left_ptr");
    }
    Some(cursor?[0].clone())
}

/// The cursor-shape protocol when the compositor has it; else the theme `load` gives,
/// loaded only then (it reads the theme from disk).
pub(crate) fn choose(
    shape: Option<WpCursorShapeManagerV1>,
    load: impl FnOnce() -> Option<CursorImageBuffer>,
) -> Result<Cursor, WaylandError> {
    match shape {
        Some(manager) => Ok(Cursor::Shape(manager)),
        None => load().map(Cursor::Theme).ok_or(WaylandError::Cursor),
    }
}

/// How the cursor is set.
#[derive(Debug)]
pub(crate) enum Cursor {
    Shape(WpCursorShapeManagerV1),
    Theme(CursorImageBuffer),
}

impl Cursor {
    /// Shows the crosshair or the default cursor for `pointer`, on `surface`'s cursor
    /// surface when it is a theme image.
    pub fn set(
        &self,
        crosshair: bool,
        pointer: &WlPointer,
        serial: u32,
        cursor_surface: Option<&WlSurface>,
        qh: &QueueHandle<State>,
    ) {
        match self {
            Cursor::Shape(manager) => {
                let device = manager.get_pointer(pointer, qh, ());
                let shape = if crosshair {
                    wp_cursor_shape_device_v1::Shape::Crosshair
                } else {
                    wp_cursor_shape_device_v1::Shape::Default
                };
                device.set_shape(serial, shape);
                device.destroy();
            }
            // Without cursor-shape: the theme's image, or no cursor, which makes the
            // compositor show its own default.
            Cursor::Theme(image) if crosshair => {
                let Some(surface) = cursor_surface else {
                    return;
                };
                surface.attach(Some(image), 0, 0);
                let (x, y) = image.hotspot();
                pointer.set_cursor(serial, Some(surface), x as i32, y as i32);
                surface.commit();
            }
            Cursor::Theme(_) => pointer.set_cursor(serial, None, 0, 0),
        }
    }
}

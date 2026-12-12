//! A surface's pixels: shared memory from `waycapture-wayland`'s pools, drawn here and
//! read by the compositor.

use smithay_client_toolkit::shm::Shm;
use waycapture_wayland::shm::{Layout, Pool, ShmError};
use wayland_client::QueueHandle;
use wayland_client::protocol::{wl_buffer::WlBuffer, wl_shm};

use crate::WaylandError;
use crate::connection::State;

#[cfg(test)]
mod tests;

/// Bytes per pixel (ARGB8888).
const BYTES_PER_PIXEL: i32 = 4;

/// A surface's pixels as bytes, premultiplied ARGB in native order, row by row. The
/// compositor reads the same memory.
#[derive(Debug)]
pub struct Buffer(Pool);

impl AsMut<[u8]> for Buffer {
    fn as_mut(&mut self) -> &mut [u8] {
        self.0.bytes()
    }
}

impl Buffer {
    /// `(width, height)` pixels in new shared memory, and the `wl_buffer` the compositor
    /// reads them through.
    pub(crate) fn new(
        shm: &Shm,
        qh: &QueueHandle<State>,
        (width, height): (i32, i32),
    ) -> Result<(Self, WlBuffer), WaylandError> {
        let error = |source| WaylandError::Buffer {
            width,
            height,
            source,
        };
        let layout = Layout::packed(width, height, BYTES_PER_PIXEL)
            .ok_or_else(|| error(std::io::Error::other("not a size that fits")))?;
        let mut pool = Pool::new(shm, &layout).map_err(|e| {
            error(match e {
                ShmError::Io(e) => e,
                other => std::io::Error::other(other.to_string()),
            })
        })?;
        let buffer = pool.buffer(&layout, wl_shm::Format::Argb8888, (), qh);
        Ok((Self(pool), buffer))
    }
}

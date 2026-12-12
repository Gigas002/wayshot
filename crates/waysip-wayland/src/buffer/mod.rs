//! A surface's pixels: shared memory from smithay-client-toolkit, mapped here and shared
//! with the compositor.

use smithay_client_toolkit::shm::{CreatePoolError, Shm, raw::RawPool};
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
pub struct Buffer(RawPool);

impl AsMut<[u8]> for Buffer {
    fn as_mut(&mut self) -> &mut [u8] {
        self.0.mmap()
    }
}

/// The stride and byte length of `(width, height)` pixels.
pub(crate) fn layout((width, height): (i32, i32)) -> Result<(i32, i32), WaylandError> {
    let error = |reason: &str| WaylandError::Buffer {
        width,
        height,
        source: std::io::Error::other(reason.to_string()),
    };
    let stride = width
        .checked_mul(BYTES_PER_PIXEL)
        .filter(|s| *s > 0 && height > 0)
        .ok_or_else(|| error("not a size"))?;
    let len = stride.checked_mul(height).ok_or_else(|| error("too big"))?;
    Ok((stride, len))
}

impl Buffer {
    /// `(width, height)` pixels in new shared memory, and the `wl_buffer` the compositor
    /// reads them through.
    pub(crate) fn new(
        shm: &Shm,
        qh: &QueueHandle<State>,
        (width, height): (i32, i32),
    ) -> Result<(Self, WlBuffer), WaylandError> {
        let (stride, len) = layout((width, height))?;
        let mut pool = RawPool::new(len as usize, shm).map_err(|e| WaylandError::Buffer {
            width,
            height,
            source: match e {
                CreatePoolError::Create(e) => e,
                CreatePoolError::Global(e) => std::io::Error::other(e),
            },
        })?;
        let buffer = pool.create_buffer(0, width, height, stride, wl_shm::Format::Argb8888, (), qh);
        Ok((Self(pool), buffer))
    }
}

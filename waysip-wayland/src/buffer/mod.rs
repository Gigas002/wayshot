//! A surface's pixels: an anonymous file shared with the compositor, mapped here.

use std::fs::File;
use std::os::fd::AsFd;

use memmap2::MmapMut;
use wayland_client::QueueHandle;
use wayland_client::protocol::{wl_buffer::WlBuffer, wl_shm, wl_shm::WlShm};

use crate::WaylandError;
use crate::connection::State;

#[cfg(test)]
mod tests;

/// Bytes per pixel (ARGB8888).
const BYTES_PER_PIXEL: i32 = 4;

/// A surface's pixels as bytes, premultiplied ARGB in native order, row by row. The
/// compositor reads the same memory.
#[derive(Debug)]
pub struct Buffer(MmapMut);

impl AsMut<[u8]> for Buffer {
    fn as_mut(&mut self) -> &mut [u8] {
        &mut self.0
    }
}

impl Buffer {
    /// `(width, height)` pixels in a new anonymous file, with that file.
    pub(crate) fn new((width, height): (i32, i32)) -> Result<(Self, File, i32), WaylandError> {
        let error = |source| WaylandError::Buffer {
            width,
            height,
            source,
        };
        let stride = width
            .checked_mul(BYTES_PER_PIXEL)
            .filter(|s| *s > 0 && height > 0)
            .ok_or_else(|| error(std::io::Error::other("not a size")))?;
        let len = stride
            .checked_mul(height)
            .ok_or_else(|| error(std::io::Error::other("too big")))?;
        let fd = rustix::fs::memfd_create("waysip", rustix::fs::MemfdFlags::CLOEXEC)
            .map_err(|e| error(e.into()))?;
        let file = File::from(fd);
        file.set_len(len as u64).map_err(error)?;
        // SAFETY: `file` is the memfd this process just created and sized; only this mapping
        // and the compositor's read-only view of the shm pool use it.
        #[allow(unsafe_code)]
        let map = unsafe { MmapMut::map_mut(&file) }.map_err(error)?;
        Ok((Self(map), file, stride))
    }
}

/// Shares `file`'s `(width, height)` pixels, `stride` bytes a row, with the compositor.
pub(crate) fn share(
    shm: &WlShm,
    qh: &QueueHandle<State>,
    file: &File,
    (width, height): (i32, i32),
    stride: i32,
) -> WlBuffer {
    let pool = shm.create_pool(file.as_fd(), stride * height, qh, ());
    let buffer = pool.create_buffer(0, width, height, stride, wl_shm::Format::Argb8888, qh, ());
    // The buffer keeps the pool's memory alive; the pool itself isn't needed any more.
    pool.destroy();
    buffer
}

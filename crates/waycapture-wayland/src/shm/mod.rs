//! Shared memory for `wl_buffer`s: a checked layout and smithay-client-toolkit's pool,
//! mapped for the CPU.

use smithay_client_toolkit::shm::{CreatePoolError, Shm, raw::RawPool};
use thiserror::Error;
pub use waycapture_core::PixelFormat;
use wayland_client::protocol::{wl_buffer::WlBuffer, wl_shm, wl_shm_pool::WlShmPool};
use wayland_client::{Dispatch, QueueHandle};

#[cfg(test)]
mod tests;

/// A buffer's shape in memory: `height` rows of `stride` bytes, each starting with `width`
/// pixels. Every value is positive and the length fits in memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    /// Pixels across.
    pub width: i32,
    /// Rows.
    pub height: i32,
    /// Bytes per row.
    pub stride: i32,
    /// Bytes in all: `stride * height`.
    pub len: usize,
}

impl Layout {
    /// Rows of `width` pixels of `bytes_per_pixel` bytes, without padding; `None` for a
    /// size that isn't positive or doesn't fit.
    pub fn packed(width: i32, height: i32, bytes_per_pixel: i32) -> Option<Self> {
        Self::with_stride(width, height, width.checked_mul(bytes_per_pixel)?)
    }

    /// Rows of `stride` bytes (as a compositor asks for); `None` for a size that isn't
    /// positive or doesn't fit.
    pub fn with_stride(width: i32, height: i32, stride: i32) -> Option<Self> {
        if width <= 0 || height <= 0 || stride <= 0 {
            return None;
        }
        let len = stride.checked_mul(height)?;
        Some(Self {
            width,
            height,
            stride,
            len: usize::try_from(len).ok()?,
        })
    }
}

/// Why a pool couldn't be made.
#[derive(Debug, Error)]
pub enum ShmError {
    /// Creating or mapping the shared memory failed.
    #[error("shared memory: {0}")]
    Io(#[from] std::io::Error),
    /// The compositor has no `wl_shm`.
    #[error("no wl_shm: {0}")]
    NoShm(String),
}

/// New shared memory, mapped here and shared with the compositor as a `wl_shm_pool`;
/// destroyed when dropped.
#[derive(Debug)]
pub struct Pool(RawPool);

impl Pool {
    /// A pool of `layout.len` bytes.
    ///
    /// # Errors
    ///
    /// [`ShmError`] when the memory can't be made or the compositor has no `wl_shm`.
    pub fn new(shm: &Shm, layout: &Layout) -> Result<Self, ShmError> {
        RawPool::new(layout.len, shm)
            .map(Self)
            .map_err(|e| match e {
                CreatePoolError::Create(e) => ShmError::Io(e),
                CreatePoolError::Global(e) => ShmError::NoShm(e.to_string()),
            })
    }

    /// A `wl_buffer` of `layout` in `format` at the start of the pool, whose events go to
    /// `D` with `data`.
    pub fn buffer<D, U>(
        &mut self,
        layout: &Layout,
        format: wl_shm::Format,
        data: U,
        qh: &QueueHandle<D>,
    ) -> WlBuffer
    where
        D: Dispatch<WlBuffer, U> + 'static,
        U: Send + Sync + 'static,
    {
        self.0.create_buffer(
            0,
            layout.width,
            layout.height,
            layout.stride,
            format,
            data,
            qh,
        )
    }

    /// The pool's bytes, as the compositor sees them.
    pub fn bytes(&mut self) -> &mut [u8] {
        self.0.mmap()
    }

    /// The `wl_shm_pool`.
    pub fn wl_shm_pool(&self) -> &WlShmPool {
        self.0.pool()
    }
}

impl std::os::fd::AsFd for Pool {
    fn as_fd(&self) -> std::os::fd::BorrowedFd<'_> {
        self.0.as_fd()
    }
}

/// Pixels the CPU has, to be shown from shared memory: `height` rows of `stride` bytes.
#[derive(Debug, Clone, Copy)]
pub struct Image<'a> {
    /// Their format.
    pub format: PixelFormat,
    /// Pixels across.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// Bytes a row.
    pub stride: usize,
    /// The rows.
    pub data: &'a [u8],
}

impl Image<'_> {
    /// The image's layout in a pool, when its size fits a `wl_buffer` and its bytes fill it.
    pub fn layout(&self) -> Option<Layout> {
        let layout = Layout::with_stride(
            i32::try_from(self.width).ok()?,
            i32::try_from(self.height).ok()?,
            i32::try_from(self.stride).ok()?,
        )?;
        (self.data.len() >= layout.len).then_some(layout)
    }
}

/// The format to upload `format` as, one of the two every compositor has (`ARGB8888`,
/// `XRGB8888`; KWin has no other), and whether red and blue swap on the way; `None` for
/// the formats that aren't 8-bit RGB with a fourth byte.
pub fn upload_format(format: PixelFormat) -> Option<(wl_shm::Format, bool)> {
    match format {
        PixelFormat::Xrgb8888 => Some((wl_shm::Format::Xrgb8888, false)),
        PixelFormat::Argb8888 => Some((wl_shm::Format::Argb8888, false)),
        PixelFormat::Xbgr8888 => Some((wl_shm::Format::Xrgb8888, true)),
        PixelFormat::Abgr8888 => Some((wl_shm::Format::Argb8888, true)),
        PixelFormat::Xbgr2101010 | PixelFormat::Abgr2101010 | PixelFormat::Bgr888 => None,
    }
}

impl Image<'_> {
    /// Copies the image's rows (`layout`'s, from [`Image::layout`]) into `to`, swapping the
    /// first and third byte of every pixel when `swap`.
    pub fn copy_into(&self, layout: &Layout, to: &mut [u8], swap: bool) {
        let len = layout.len;
        to[..len].copy_from_slice(&self.data[..len]);
        if swap {
            to[..len]
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .for_each(|px| px.swap(0, 2));
        }
    }
}

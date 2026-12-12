//! Outputs captured into `wl_buffer`s that stay unread: to show as they are (freezing the
//! screen), never mapped or converted here.

#[cfg(feature = "dmabuf")]
use gbm::BufferObject;
use waycapture_core::Transform;
use wayland_client::protocol::wl_buffer::WlBuffer;

#[cfg(feature = "dmabuf")]
use crate::screencopy::DMAFrameGuard;
use crate::screencopy::FrameGuard;

/// A captured output in a `wl_buffer`. The buffer and its memory live as long as this does.
pub struct CapturedBuffer {
    pub(crate) memory: Memory,
    pub(crate) transform: Transform,
}

/// What holds a [`CapturedBuffer`]'s pixels.
pub(crate) enum Memory {
    /// Shared memory this crate created.
    Shm(FrameGuard),
    /// A GPU buffer: the compositor wrote it, nothing copied it to the CPU.
    #[cfg(feature = "dmabuf")]
    Dmabuf {
        /// The `wl_buffer`, destroyed first (fields drop in order).
        guard: DMAFrameGuard,
        /// The GPU memory, kept alive while the compositor may read it.
        _memory: BufferObject<()>,
    },
}

impl std::fmt::Debug for CapturedBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CapturedBuffer")
            .field("wl_buffer", self.wl_buffer())
            .field("transform", &self.transform)
            .field("dmabuf", &self.is_dmabuf())
            .finish()
    }
}

impl CapturedBuffer {
    /// The `wl_buffer` to attach.
    pub fn wl_buffer(&self) -> &WlBuffer {
        match &self.memory {
            Memory::Shm(guard) => &guard.buffer,
            #[cfg(feature = "dmabuf")]
            Memory::Dmabuf { guard, .. } => &guard.buffer,
        }
    }

    /// How the buffer is turned relative to the output (the surface's buffer transform).
    pub fn transform(&self) -> Transform {
        self.transform
    }

    /// Whether the pixels stayed on the GPU.
    pub fn is_dmabuf(&self) -> bool {
        !matches!(self.memory, Memory::Shm(_))
    }
}

/// A GPU buffer on the compositor's device, with a `wl_buffer` over every plane: for a
/// caller that captures into it again and again (a screencast) and passes its fds on.
#[cfg(feature = "dmabuf")]
pub struct DmabufBuffer {
    /// Destroyed on drop, before the memory (fields drop in order).
    pub(crate) wl_buffer: WlBuffer,
    pub(crate) fds: Vec<std::os::fd::OwnedFd>,
    pub(crate) planes: Vec<(u32, u32)>,
    pub(crate) fourcc: u32,
    pub(crate) modifier: u64,
    pub(crate) size: (u32, u32),
    pub(crate) _memory: BufferObject<()>,
}

#[cfg(feature = "dmabuf")]
impl std::fmt::Debug for DmabufBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DmabufBuffer")
            .field("wl_buffer", &self.wl_buffer)
            .field("fourcc", &format_args!("{:#010x}", self.fourcc))
            .field("modifier", &format_args!("{:#x}", self.modifier))
            .field("size", &self.size)
            .field("planes", &self.planes)
            .finish_non_exhaustive()
    }
}

#[cfg(feature = "dmabuf")]
impl Drop for DmabufBuffer {
    fn drop(&mut self) {
        self.wl_buffer.destroy();
    }
}

#[cfg(feature = "dmabuf")]
impl DmabufBuffer {
    /// The `wl_buffer` to capture into.
    pub fn wl_buffer(&self) -> &WlBuffer {
        &self.wl_buffer
    }

    /// One fd a plane, in plane order.
    pub fn fds(&self) -> &[std::os::fd::OwnedFd] {
        &self.fds
    }

    /// `(offset, stride)` a plane, in plane order.
    pub fn planes(&self) -> &[(u32, u32)] {
        &self.planes
    }

    /// The DRM fourcc.
    pub fn fourcc(&self) -> u32 {
        self.fourcc
    }

    /// The DRM format modifier the buffer was allocated with.
    pub fn modifier(&self) -> u64 {
        self.modifier
    }

    /// `(width, height)` in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }
}

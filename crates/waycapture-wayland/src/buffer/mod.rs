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

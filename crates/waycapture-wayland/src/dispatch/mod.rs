#[cfg(feature = "dmabuf")]
use drm::node::DrmNode;
#[cfg(feature = "dmabuf")]
use std::{
    os::fd::{AsFd, BorrowedFd},
    path::Path,
};
use wayland_client::{
    Connection, Dispatch, QueueHandle,
    WEnum::{self},
    delegate_noop,
    protocol::{
        wl_buffer::WlBuffer,
        wl_output,
        wl_shm::{self, WlShm},
        wl_shm_pool::WlShmPool,
    },
};
use wayland_protocols::ext::{
    image_capture_source::v1::client::{
        ext_foreign_toplevel_image_capture_source_manager_v1::ExtForeignToplevelImageCaptureSourceManagerV1,
        ext_image_capture_source_v1::ExtImageCaptureSourceV1,
        ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1,
    },
    image_copy_capture::v1::client::{
        ext_image_copy_capture_frame_v1::{self, ExtImageCopyCaptureFrameV1, FailureReason},
        ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1,
        ext_image_copy_capture_session_v1::{self, ExtImageCopyCaptureSessionV1},
    },
};

use crate::{
    region::Size,
    screencopy::{DMAFrameFormat, FrameFormat},
};

#[cfg(all(test, unix))]
mod tests;

/// State of the frame after attempting to copy its data to a `wl_buffer`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum FrameState {
    /// Compositor returned a failed event on calling `frame.copy`.
    Failed,
    /// Compositor returned an `ext-image-copy-capture` failure with a specific reason.
    FailedWithReason(WEnum<FailureReason>),
    /// Compositor sent a Ready event on calling `frame.copy`.
    Finished,
}

/// An ext-image-copy session and its source. wlroots stops a session's
/// frames when the session is destroyed, so they live as long as the
/// capture state, which outlives the copy; then both are destroyed.
pub(crate) struct ExtSessionGuard {
    pub(crate) session: ExtImageCopyCaptureSessionV1,
    pub(crate) source: ExtImageCaptureSourceV1,
}

impl Drop for ExtSessionGuard {
    fn drop(&mut self) {
        self.session.destroy();
        self.source.destroy();
    }
}

/// Dispatch state for an in-flight frame capture or toplevel enumeration.
pub struct CaptureFrameState {
    /// Advertised SHM frame formats.
    pub formats: Vec<FrameFormat>,
    /// Advertised DMA-BUF frame formats.
    pub dmabuf_formats: Vec<DMAFrameFormat>,
    /// Terminal frame copy state once ready or failed.
    pub state: Option<FrameState>,
    pub(crate) session_done: bool,
    /// Optional buffer transform reported by the capture protocol.
    pub transform: Option<wl_output::Transform>,
    #[cfg(feature = "dmabuf")]
    pub(crate) gbm: Option<DMABUFState>,
    #[cfg_attr(not(feature = "dmabuf"), allow(dead_code))]
    find_gbm: bool,
    session_size: Size,
    pub(crate) ext_session: Option<ExtSessionGuard>,
}

impl CaptureFrameState {
    pub(crate) fn new(find_gbm: bool) -> Self {
        Self {
            formats: Vec::new(),
            dmabuf_formats: Vec::new(),
            state: None,
            session_done: false,
            transform: None,
            #[cfg(feature = "dmabuf")]
            gbm: None,
            find_gbm,
            session_size: Size {
                width: 0,
                height: 0,
            },
            ext_session: None,
        }
    }
}

impl Dispatch<ExtImageCopyCaptureFrameV1, ()> for CaptureFrameState {
    fn event(
        state: &mut Self,
        _proxy: &ExtImageCopyCaptureFrameV1,
        event: <ExtImageCopyCaptureFrameV1 as wayland_client::Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
        match event {
            ext_image_copy_capture_frame_v1::Event::Ready => {
                state.state = Some(FrameState::Finished);
            }
            ext_image_copy_capture_frame_v1::Event::Failed { reason } => {
                state.state = Some(FrameState::FailedWithReason(reason));
            }
            ext_image_copy_capture_frame_v1::Event::Transform {
                transform: WEnum::Value(transform),
            } => {
                state.transform = Some(transform);
            }
            _ => {}
        }
    }
}

fn shm_stride(format: wl_shm::Format, width: u32) -> u32 {
    // BGR888 is packed into three bytes; the other supported SHM formats use four.
    let bytes_per_pixel = match format {
        wl_shm::Format::Bgr888 => 3,
        _ => 4,
    };
    bytes_per_pixel * width
}

impl Dispatch<ExtImageCopyCaptureSessionV1, ()> for CaptureFrameState {
    fn event(
        state: &mut Self,
        _proxy: &ExtImageCopyCaptureSessionV1,
        event: <ExtImageCopyCaptureSessionV1 as wayland_client::Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
        match event {
            ext_image_copy_capture_session_v1::Event::BufferSize { width, height } => {
                state.session_size.width = width;
                state.session_size.height = height;
                for format in &mut state.formats {
                    format.size = Size { width, height };
                    format.stride = shm_stride(format.format, width);
                }

                for DMAFrameFormat {
                    size:
                        Size {
                            width: dma_width,
                            height: dma_height,
                        },
                    ..
                } in &mut state.dmabuf_formats
                {
                    *dma_width = width;
                    *dma_height = height;
                }
            }
            ext_image_copy_capture_session_v1::Event::ShmFormat {
                format: WEnum::Value(format),
            } => {
                state.formats.push(FrameFormat {
                    format,
                    size: state.session_size,
                    stride: shm_stride(format, state.session_size.width),
                });
            }
            ext_image_copy_capture_session_v1::Event::DmabufDevice { device } => {
                #[cfg(feature = "dmabuf")]
                {
                    if !state.find_gbm {
                        return;
                    }
                    // Handle potential malformed data from compositor
                    let device = match device.try_into() {
                        Ok(bytes) => u64::from_le_bytes(bytes),
                        Err(_) => {
                            tracing::warn!(
                                "Received invalid device data from compositor (expected 8 bytes)"
                            );
                            return;
                        }
                    };
                    let Ok(node) = DrmNode::from_dev_id(device) else {
                        tracing::warn!("Failed to create DRM node from device ID: {}", device);
                        return;
                    };
                    let Some(pa) = node.dev_path() else {
                        tracing::warn!("DRM node has no device path");
                        return;
                    };
                    let Ok(card) = Card::open(&pa) else {
                        tracing::warn!("Failed to open DRM card at {:?}", pa);
                        return;
                    };
                    let Ok(gbm) = gbm::Device::new(card) else {
                        tracing::warn!("Failed to create GBM device");
                        return;
                    };
                    state.gbm = Some(DMABUFState {
                        gbmdev: gbm,
                        render_node: render_node(&node, &pa),
                    });
                }
                #[cfg(not(feature = "dmabuf"))]
                {
                    let _ = device;
                }
            }
            ext_image_copy_capture_session_v1::Event::DmabufFormat { format, modifiers } => {
                state.dmabuf_formats.push(DMAFrameFormat {
                    format,
                    size: state.session_size,
                    modifiers: crate::screencopy::parse_modifiers(&modifiers),
                });
            }
            ext_image_copy_capture_session_v1::Event::Done => {
                state.session_done = true;
            }
            ext_image_copy_capture_session_v1::Event::Stopped => {
                state.session_done = true;
                state.state = Some(FrameState::Failed);
            }
            _ => {}
        }
    }
}

delegate_noop!(CaptureFrameState: ignore WlShm);
delegate_noop!(CaptureFrameState: ignore WlShmPool);
delegate_noop!(CaptureFrameState: ignore WlBuffer);
delegate_noop!(CaptureFrameState: ignore ExtImageCopyCaptureManagerV1);
delegate_noop!(CaptureFrameState: ignore ExtOutputImageCaptureSourceManagerV1);
delegate_noop!(CaptureFrameState: ignore ExtImageCaptureSourceV1);
delegate_noop!(CaptureFrameState: ignore ExtForeignToplevelImageCaptureSourceManagerV1);

#[cfg(feature = "dmabuf")]
pub(crate) struct Card(std::fs::File);

/// Implementing [`AsFd`] is a prerequisite to implementing the traits found
/// in this crate. Here, we are just calling [`File::as_fd()`] on the inner
/// [`File`].
#[cfg(feature = "dmabuf")]
impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}
#[cfg(feature = "dmabuf")]
impl drm::Device for Card {}
/// Simple helper methods for opening a `Card`.
#[cfg(feature = "dmabuf")]
impl Card {
    pub fn open<P: AsRef<Path>>(path: P) -> std::io::Result<Self> {
        let mut options = std::fs::OpenOptions::new();
        options.read(true);
        options.write(true);
        Ok(Card(options.open(path)?))
    }
}
#[derive(Debug)]
#[cfg(feature = "dmabuf")]
pub(crate) struct DMABUFState {
    pub gbmdev: gbm::Device<Card>,
    /// The render node of the GPU behind `gbmdev` (`/dev/dri/renderD128`), else the node
    /// it was opened on.
    pub render_node: std::path::PathBuf,
}

/// The render node of `node`'s GPU, else `opened` (a GPU without one).
#[cfg(feature = "dmabuf")]
pub(crate) fn render_node(node: &DrmNode, opened: &Path) -> std::path::PathBuf {
    node.dev_path_with_type(drm::node::NodeType::Render)
        .unwrap_or_else(|| opened.to_path_buf())
}

//! Shared-memory and DMA-BUF frame formats, lifecycle guards, and image extraction.

use std::os::fd::AsFd;

#[cfg(feature = "dmabuf")]
use gbm::BufferObject;
use image::{ColorType, DynamicImage, EncodableLayout, RgbImage, RgbaImage};
use memmap2::MmapMut;
use smithay_client_toolkit::shm::Shm;

use crate::shm::{self, Layout};
use waycapture_core::{ColorFormat, extract_frame_pixels};
use wayland_client::{
    QueueHandle,
    protocol::{wl_buffer::WlBuffer, wl_output, wl_shm::Format, wl_shm_pool::WlShmPool},
};

use crate::{
    Error, Result,
    convert::create_converter,
    dispatch::CaptureFrameState,
    output::wl_transform_to_core,
    region::{LogicalRegion, Region, Size},
};

#[cfg(test)]
mod tests;

/// Runs its closure when dropped so Wayland protocol proxies are destroyed on every return path.
pub(crate) struct OnDrop<F: FnMut()>(pub(crate) F);

impl<F: FnMut()> Drop for OnDrop<F> {
    fn drop(&mut self) {
        (self.0)();
    }
}

/// The `wl_shm_pool` behind a [`FrameGuard`]'s buffer.
pub(crate) enum FramePool {
    /// A pool over memory the caller passed as a file descriptor.
    Fd(WlShmPool),
    /// A pool over memory this crate created, owned here (destroyed on drop), for frames
    /// of `Layout`.
    Owned(shm::Pool, Layout),
}

impl FramePool {
    /// A pool for one frame of `format` over new anonymous shared memory.
    pub(crate) fn owned(shm: &Shm, format: &FrameFormat) -> Result<Self> {
        let layout = format.layout()?;
        let pool = shm::Pool::new(shm, &layout).map_err(|e| match e {
            shm::ShmError::Io(e) => Error::Io(e),
            shm::ShmError::NoShm(e) => Error::ProtocolNotFound(e),
        })?;
        Ok(Self::Owned(pool, layout))
    }

    /// A `wl_buffer` of `format`'s size at the start of the pool.
    pub(crate) fn create_buffer(
        &mut self,
        format: &FrameFormat,
        qh: &QueueHandle<CaptureFrameState>,
    ) -> WlBuffer {
        let (width, height, stride) = (
            format.size.width as i32,
            format.size.height as i32,
            format.stride as i32,
        );
        match self {
            Self::Fd(pool) => pool.create_buffer(0, width, height, stride, format.format, qh, ()),
            Self::Owned(pool, layout) => pool.buffer(layout, format.format, (), qh),
        }
    }

    fn wl_shm_pool(&self) -> &WlShmPool {
        match self {
            Self::Fd(pool) => pool,
            Self::Owned(pool, _) => pool.wl_shm_pool(),
        }
    }
}

/// RAII guard owning a captured SHM `wl_buffer` and its `wl_shm_pool`, destroying both on drop.
pub struct FrameGuard {
    /// Captured Wayland shared-memory buffer.
    pub buffer: WlBuffer,
    pub(crate) pool: FramePool,
    /// Pixel dimensions of the captured buffer.
    pub size: Size,
    /// Optional buffer transform reported by the capture protocol.
    pub transform: Option<wl_output::Transform>,
}

impl FrameGuard {
    /// The shared-memory pool backing `buffer`.
    pub fn shm_pool(&self) -> &WlShmPool {
        self.pool.wl_shm_pool()
    }

    /// Maps the pool's memory, when this crate created it, to read the captured pixels.
    pub(crate) fn map_owned(&self) -> Result<MmapMut> {
        let FramePool::Owned(pool, _) = &self.pool else {
            return Err(Error::Unsupported(
                "the frame's memory belongs to the caller".to_string(),
            ));
        };
        #[allow(unsafe_code)]
        // SAFETY: the pool's file is an anonymous shared-memory file smithay-client-toolkit
        // created (sealed against shrinking where supported) with the frame's byte size, and
        // the compositor has finished writing to it once the frame was captured. Nothing else
        // mutates it while the mapping lives.
        let mmap = unsafe { MmapMut::map_mut(&pool.as_fd())? };
        Ok(mmap)
    }
}

impl Drop for FrameGuard {
    fn drop(&mut self) {
        self.buffer.destroy();
        // An owned pool destroys its wl_shm_pool when it drops.
        if let FramePool::Fd(pool) = &self.pool {
            pool.destroy();
        }
    }
}

/// RAII guard owning a DMA-BUF backed `wl_buffer`, destroying it on drop.
#[cfg(feature = "dmabuf")]
pub struct DMAFrameGuard {
    /// Captured Wayland DMA-BUF buffer.
    pub buffer: WlBuffer,
}

#[cfg(feature = "dmabuf")]
impl Drop for DMAFrameGuard {
    fn drop(&mut self) {
        self.buffer.destroy();
    }
}

/// Shared-memory frame format advertised by the compositor.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct FrameFormat {
    /// Wayland SHM pixel format.
    pub format: Format,
    /// Unrotated pixel dimensions of the frame.
    pub size: Size,
    /// Bytes between the start of consecutive rows.
    pub stride: u32,
}

/// DMA-BUF frame format advertised by the compositor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DMAFrameFormat {
    /// DRM fourcc pixel format code.
    pub format: u32,
    /// Unrotated pixel dimensions of the frame.
    pub size: Size,
    /// The DRM format modifiers the compositor accepts for `format`.
    pub modifiers: Vec<u64>,
}

/// `DRM_FORMAT_MOD_INVALID`: "the driver's implicit choice", not a layout to allocate with.
#[cfg(any(test, feature = "dmabuf"))]
pub(crate) const DRM_FORMAT_MOD_INVALID: u64 = 0x00ff_ffff_ffff_ffff;

/// The modifiers of a `dmabuf_format` event: an array of native-endian `u64`s.
pub(crate) fn parse_modifiers(bytes: &[u8]) -> Vec<u64> {
    let (modifiers, _truncated) = bytes.as_chunks::<8>();
    modifiers.iter().copied().map(u64::from_ne_bytes).collect()
}

/// The explicit modifiers to allocate `format` with: `None` when the compositor named none
/// (or only `DRM_FORMAT_MOD_INVALID`), so the buffer is allocated linear as before.
#[cfg(any(test, feature = "dmabuf"))]
pub(crate) fn explicit_modifiers(format: &DMAFrameFormat) -> Option<Vec<u64>> {
    let modifiers: Vec<u64> = format
        .modifiers
        .iter()
        .copied()
        .filter(|&modifier| modifier != DRM_FORMAT_MOD_INVALID)
        .collect();
    (!modifiers.is_empty()).then_some(modifiers)
}

/// A GBM buffer for `format`, in a layout the compositor accepts: with its explicit
/// modifiers when it named any (a GPU such as NVIDIA's offers no linear layout), linear
/// otherwise.
#[cfg(feature = "dmabuf")]
pub(crate) fn allocate_dmabuf<T: std::os::fd::AsFd>(
    gbm: &gbm::Device<T>,
    format: &DMAFrameFormat,
) -> Result<BufferObject<()>> {
    use gbm::BufferObjectFlags;

    let gbm_format = gbm::Format::try_from(format.format)?;
    let bo = match explicit_modifiers(format) {
        Some(modifiers) => gbm.create_buffer_object_with_modifiers2::<()>(
            format.size.width,
            format.size.height,
            gbm_format,
            modifiers.into_iter().map(gbm::Modifier::from),
            BufferObjectFlags::RENDERING,
        )?,
        None => gbm.create_buffer_object::<()>(
            format.size.width,
            format.size.height,
            gbm_format,
            BufferObjectFlags::RENDERING | BufferObjectFlags::LINEAR,
        )?,
    };
    Ok(bo)
}

impl FrameFormat {
    /// The frame's layout in shared memory.
    ///
    /// # Errors
    ///
    /// [`Error::BufferTooSmall`] for a size that isn't positive or doesn't fit.
    pub(crate) fn layout(&self) -> Result<Layout> {
        let int = |n: u32| i32::try_from(n).map_err(|_| Error::BufferTooSmall);
        Layout::with_stride(
            int(self.size.width)?,
            int(self.size.height)?,
            int(self.stride)?,
        )
        .ok_or(Error::BufferTooSmall)
    }

    /// Total buffer size in bytes (`stride * height`).
    pub fn byte_size(&self) -> u64 {
        u64::from(self.stride) * u64::from(self.size.height)
    }
}

/// Backing storage for a captured frame.
#[derive(Debug)]
pub enum FrameData {
    /// Writable memory-mapped SHM file.
    Mmap(MmapMut),
    /// GPU-backed GBM buffer object.
    #[cfg(feature = "dmabuf")]
    GBMBo(BufferObject<()>),
}

/// A captured frame together with its format, backing buffer, transform, and logical placement.
#[derive(Debug)]
pub struct FrameCopy {
    /// Buffer format, unrotated size, and row stride.
    pub frame_format: FrameFormat,
    /// Color layout of `frame_data` after in-place conversion.
    pub frame_color_type: ColorType,
    /// Backing pixel memory.
    pub frame_data: FrameData,
    /// Transform to apply when building the final image.
    pub transform: wl_output::Transform,
    /// Logical region covered by this frame (after transform).
    pub logical_region: LogicalRegion,
    /// Rotated (and optionally cropped) physical pixel dimensions.
    pub physical_size: Size,
    pub(crate) color_converted: bool,
    pub(crate) crop: Option<Region>,
}

impl FrameCopy {
    pub(crate) fn convert_color_inplace(&mut self) -> Result<ColorType, Error> {
        if self.color_converted {
            return Ok(self.frame_color_type);
        }
        let frame_color_type = match create_converter(self.frame_format.format) {
            Some(converter) => {
                #[cfg_attr(not(feature = "dmabuf"), allow(irrefutable_let_patterns))]
                let FrameData::Mmap(raw) = &mut self.frame_data else {
                    return Err(Error::InvalidColor);
                };
                converter.convert_inplace(raw)
            }
            None => {
                tracing::error!("Unsupported buffer format: {:?}", self.frame_format.format);
                return Err(Error::NoSupportedBufferFormat);
            }
        };

        self.frame_color_type = frame_color_type;
        self.color_converted = true;
        Ok(frame_color_type)
    }

    pub(crate) fn get_image(&mut self) -> Result<DynamicImage, Error> {
        self.convert_color_inplace()?;
        let image: DynamicImage = (&*self).try_into()?;
        Ok(image)
    }

    fn allocate_image(&self) -> Result<DynamicImage> {
        let color = match self.frame_color_type {
            ColorType::Rgb8 => ColorFormat::Rgb8,
            ColorType::Rgba8 => ColorFormat::Rgba8,
            _ => return Err(Error::InvalidColor),
        };
        let transform = wl_transform_to_core(self.transform);
        let (out_size, pixels) = extract_frame_pixels(
            self.data()?,
            self.frame_format.size,
            self.frame_format.stride as usize,
            color,
            transform,
            self.crop,
        )?;
        match color {
            ColorFormat::Rgb8 => {
                RgbImage::from_raw(out_size.width, out_size.height, pixels).map(DynamicImage::from)
            }
            ColorFormat::Rgba8 => {
                RgbaImage::from_raw(out_size.width, out_size.height, pixels).map(DynamicImage::from)
            }
        }
        .ok_or(Error::BufferTooSmall)
    }

    fn data(&self) -> Result<&[u8]> {
        match &self.frame_data {
            FrameData::Mmap(frame_mmap) => Ok(frame_mmap.as_bytes()),
            #[cfg(feature = "dmabuf")]
            FrameData::GBMBo(_) => Err(Error::Unsupported(
                "converting GBM buffer objects to CPU images is not supported".to_string(),
            )),
        }
    }
}

impl TryFrom<&FrameCopy> for DynamicImage {
    type Error = Error;

    fn try_from(value: &FrameCopy) -> Result<Self> {
        value.allocate_image()
    }
}

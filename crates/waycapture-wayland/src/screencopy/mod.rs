//! Shared-memory and DMA-BUF frame formats, lifecycle guards, and image extraction.

use std::{
    ffi::CString,
    os::fd::OwnedFd,
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(feature = "dmabuf")]
use gbm::BufferObject;
use image::{ColorType, DynamicImage, EncodableLayout, RgbImage, RgbaImage};
use memmap2::MmapMut;
use rustix::{
    fs::{self, SealFlags},
    io, shm,
};
use waycapture_core::{ColorFormat, extract_frame_pixels};
use wayland_client::protocol::{
    wl_buffer::WlBuffer, wl_output, wl_shm::Format, wl_shm_pool::WlShmPool,
};

use crate::{
    Error, Result,
    convert::create_converter,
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

/// RAII guard owning a captured SHM `wl_buffer` and its `wl_shm_pool`, destroying both on drop.
pub struct FrameGuard {
    /// Captured Wayland shared-memory buffer.
    pub buffer: WlBuffer,
    /// Shared-memory pool backing `buffer`.
    pub shm_pool: WlShmPool,
    /// Pixel dimensions of the captured buffer.
    pub size: Size,
    /// Optional buffer transform reported by the capture protocol.
    pub transform: Option<wl_output::Transform>,
}

impl Drop for FrameGuard {
    fn drop(&mut self) {
        self.buffer.destroy();
        self.shm_pool.destroy();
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
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct DMAFrameFormat {
    /// DRM fourcc pixel format code.
    pub format: u32,
    /// Unrotated pixel dimensions of the frame.
    pub size: Size,
}

impl FrameFormat {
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

fn get_mem_file_handle() -> String {
    format!(
        "/waycapture-wayland-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|time| time.subsec_nanos().to_string())
            .unwrap_or_else(|_| "unknown".into())
    )
}

/// Creates an anonymous shared-memory file descriptor (`memfd_create` on Linux/FreeBSD,
/// falling back to `shm_open`).
///
/// # Errors
///
/// Returns an [`std::io::Error`] if creating or unlinking the shared-memory object fails.
pub fn create_shm_fd() -> std::io::Result<OwnedFd> {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    loop {
        match fs::memfd_create(
            CString::new("waycapture-wayland")?.as_c_str(),
            fs::MemfdFlags::CLOEXEC | fs::MemfdFlags::ALLOW_SEALING,
        ) {
            Ok(fd) => {
                let _ = fs::fcntl_add_seals(&fd, fs::SealFlags::SHRINK | SealFlags::SEAL);
                return Ok(fd);
            }
            Err(io::Errno::INTR) => continue,
            Err(io::Errno::NOSYS) => break,
            Err(errno) => return Err(std::io::Error::from(errno)),
        }
    }

    let mut mem_file_handle = get_mem_file_handle();
    loop {
        let open_result = shm::open(
            mem_file_handle.as_str(),
            shm::OFlags::CREATE | shm::OFlags::EXCL | shm::OFlags::RDWR,
            fs::Mode::RUSR | fs::Mode::WUSR,
        );
        match open_result {
            Ok(fd) => match shm::unlink(mem_file_handle.as_str()) {
                Ok(_) => return Ok(fd),
                Err(errno) => return Err(std::io::Error::from(errno)),
            },
            Err(io::Errno::EXIST) => {
                mem_file_handle = get_mem_file_handle();
                continue;
            }
            Err(io::Errno::INTR) => continue,
            Err(errno) => return Err(std::io::Error::from(errno)),
        }
    }
}

//! `wl_shm` formats as waycast's pixel formats. `wl_shm` codes are DRM fourccs except
//! for `ARGB8888` and `XRGB8888`, which are 0 and 1.

use waycast_core::{PixelFormat, format};
use wayland_client::protocol::wl_shm;

#[cfg(test)]
mod tests;

/// The pixel format `wl_shm` names, if waycast knows it.
pub(crate) fn from_shm(shm: wl_shm::Format) -> Option<PixelFormat> {
    format::from_drm_fourcc(match shm {
        wl_shm::Format::Argb8888 => format::drm_fourcc(PixelFormat::Argb8888),
        wl_shm::Format::Xrgb8888 => format::drm_fourcc(PixelFormat::Xrgb8888),
        other => other as u32,
    })
}

/// The modifiers in a `dmabuf_format` event's array: native-endian `u64`s.
pub(crate) fn modifiers(bytes: &[u8]) -> Vec<u64> {
    let (chunks, _) = bytes.as_chunks::<8>();
    chunks
        .iter()
        .map(|&chunk| u64::from_ne_bytes(chunk))
        .collect()
}

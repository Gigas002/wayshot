use crate::region::Size;
use crate::screencopy::{
    DMAFrameFormat, FrameFormat, FrameGuard, FrameMemory, FramePool, shm_to_pixel_format,
};
use memmap2::MmapOptions;
use std::os::unix::net::UnixStream;
use waycapture_core::PixelFormat;
use wayland_backend::client::Backend;
use wayland_client::Proxy;
use wayland_client::protocol::{wl_buffer::WlBuffer, wl_shm, wl_shm_pool::WlShmPool};

#[test]
fn frame_format_byte_size() {
    let format = FrameFormat {
        format: wl_shm::Format::Argb8888,
        size: Size {
            width: 100,
            height: 200,
        },
        stride: 400,
    };
    assert_eq!(format.byte_size(), 400 * 200);
}

#[test]
fn frame_format_byte_size_small() {
    let format = FrameFormat {
        format: wl_shm::Format::Xrgb8888,
        size: Size {
            width: 2,
            height: 2,
        },
        stride: 8,
    };
    assert_eq!(format.byte_size(), 16);
}

#[test]
fn dma_frame_format_fields() {
    let fmt = DMAFrameFormat {
        format: 0x34325241, // AR24
        size: Size {
            width: 1920,
            height: 1080,
        },
        modifiers: Vec::new(),
    };
    assert_eq!(fmt.format, 0x34325241);
    assert_eq!(fmt.size.width, 1920);
    assert_eq!(fmt.size.height, 1080);
}

#[test]
fn owned_pool_maps_its_memory_for_reading() {
    // An inert wl_shm still gets real memory: the pool request goes nowhere, the memfd exists.
    let conn = dummy_conn();
    let shm = smithay_client_toolkit::shm::Shm::from(inert::<wl_shm::WlShm>(&conn));
    let format = FrameFormat {
        format: wl_shm::Format::Argb8888,
        size: Size {
            width: 32,
            height: 32,
        },
        stride: 128,
    };
    let pool = FramePool::owned(&shm, &format).expect("an owned pool");
    let guard = FrameGuard {
        buffer: inert(&conn),
        pool,
        size: Size {
            width: 32,
            height: 32,
        },
        transform: None,
    };
    let mmap = guard.map_owned().expect("map the owned pool");
    assert_eq!(mmap.len(), 4096);
}

#[test]
fn owned_pool_too_large_for_memory_is_an_error() {
    let conn = dummy_conn();
    let shm = smithay_client_toolkit::shm::Shm::from(inert::<wl_shm::WlShm>(&conn));
    let huge = FrameFormat {
        format: wl_shm::Format::Argb8888,
        size: Size {
            width: u32::MAX,
            height: u32::MAX,
        },
        stride: u32::MAX,
    };
    assert!(matches!(
        FramePool::owned(&shm, &huge),
        Err(crate::Error::BufferTooSmall)
    ));
}

fn dummy_conn() -> wayland_client::Connection {
    let (client, server) = UnixStream::pair().expect("unix stream");
    Box::leak(Box::new(server));
    let backend = Backend::connect(client).expect("backend");
    wayland_client::Connection::from_backend(backend)
}

fn inert<T: Proxy>(conn: &wayland_client::Connection) -> T {
    T::inert(conn.backend().downgrade())
}

#[test]
fn frame_guard_drop_destroys_buffer_and_pool() {
    let conn = dummy_conn();
    let buffer: WlBuffer = inert(&conn);
    let shm_pool: WlShmPool = inert(&conn);
    let guard = FrameGuard {
        buffer,
        pool: FramePool::Fd(shm_pool),
        size: Size {
            width: 1,
            height: 1,
        },
        transform: None,
    };
    drop(guard);
}

#[cfg(feature = "dmabuf")]
#[test]
fn dma_frame_guard_drop_destroys_buffer() {
    use crate::screencopy::DMAFrameGuard;

    let conn = dummy_conn();
    let buffer: WlBuffer = inert(&conn);
    let guard = DMAFrameGuard { buffer };
    drop(guard);
}

#[test]
fn caller_fd_frame_guard_maps_nothing() {
    let conn = dummy_conn();
    let guard = FrameGuard {
        buffer: inert(&conn),
        pool: FramePool::Fd(inert(&conn)),
        size: Size {
            width: 1,
            height: 1,
        },
        transform: None,
    };
    assert!(matches!(
        guard.map_owned(),
        Err(crate::Error::Unsupported(_))
    ));
}

#[test]
fn modifiers_parse_as_native_endian_u64s() {
    let advertised = [0x0300_0000_0060_6010_u64, 0, super::DRM_FORMAT_MOD_INVALID];
    let bytes: Vec<u8> = advertised.iter().flat_map(|m| m.to_ne_bytes()).collect();
    assert_eq!(super::parse_modifiers(&bytes), advertised);
    // A truncated trailing modifier from a confused compositor is dropped, not misread.
    assert_eq!(super::parse_modifiers(&bytes[..12]), [advertised[0]]);
}

fn dma_format(modifiers: Vec<u64>) -> DMAFrameFormat {
    DMAFrameFormat {
        format: 0x34325258, // XR24
        size: Size {
            width: 4,
            height: 4,
        },
        modifiers,
    }
}

#[test]
fn explicit_modifiers_drop_the_implicit_one() {
    // NVIDIA's list: block-linear layouts and INVALID, no linear (0).
    let format = dma_format(vec![
        0x0300_0000_0060_6010,
        0x0300_0000_0e08_0015,
        super::DRM_FORMAT_MOD_INVALID,
    ]);
    assert_eq!(
        super::explicit_modifiers(&format),
        Some(vec![0x0300_0000_0060_6010, 0x0300_0000_0e08_0015])
    );
}

#[test]
fn no_explicit_modifiers_means_a_linear_allocation() {
    assert_eq!(super::explicit_modifiers(&dma_format(Vec::new())), None);
    assert_eq!(
        super::explicit_modifiers(&dma_format(vec![super::DRM_FORMAT_MOD_INVALID])),
        None
    );
}

#[test]
fn shm_formats_map_to_the_pixel_formats_core_reads() {
    let cases = [
        (wl_shm::Format::Xbgr8888, PixelFormat::Xbgr8888),
        (wl_shm::Format::Abgr8888, PixelFormat::Abgr8888),
        (wl_shm::Format::Xrgb8888, PixelFormat::Xrgb8888),
        (wl_shm::Format::Argb8888, PixelFormat::Argb8888),
        (wl_shm::Format::Xbgr2101010, PixelFormat::Xbgr2101010),
        (wl_shm::Format::Abgr2101010, PixelFormat::Abgr2101010),
        (wl_shm::Format::Bgr888, PixelFormat::Bgr888),
    ];
    for (shm, pixel) in cases {
        assert_eq!(shm_to_pixel_format(shm), Some(pixel), "{shm:?}");
    }
    assert_eq!(shm_to_pixel_format(wl_shm::Format::Yuyv), None);
}

#[test]
fn frame_memory_is_the_mapping() {
    let mut mapping = MmapOptions::new().len(8).map_anon().unwrap();
    mapping[3] = 9;
    let mut memory = FrameMemory(mapping);
    assert_eq!(memory.as_ref()[3], 9);
    memory.as_mut()[0] = 1;
    assert_eq!(memory.as_ref()[..4], [1, 0, 0, 9]);
}

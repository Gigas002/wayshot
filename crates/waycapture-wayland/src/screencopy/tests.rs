use crate::region::{LogicalRegion, Size};
use crate::screencopy::{DMAFrameFormat, FrameCopy, FrameData, FrameFormat, FrameGuard, FramePool};
use image::ColorType;
use memmap2::MmapOptions;
use std::os::unix::net::UnixStream;
use wayland_backend::client::Backend;
use wayland_client::Proxy;
use wayland_client::protocol::{wl_buffer::WlBuffer, wl_output, wl_shm, wl_shm_pool::WlShmPool};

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

fn make_frame_copy(
    format: wl_shm::Format,
    width: u32,
    height: u32,
    color_converted: bool,
) -> FrameCopy {
    let stride = width * 4;
    let len = (stride * height) as usize;
    let mmap = MmapOptions::new().len(len).map_anon().unwrap();
    FrameCopy {
        frame_format: FrameFormat {
            format,
            size: Size { width, height },
            stride,
        },
        frame_color_type: ColorType::Rgba8,
        frame_data: FrameData::Mmap(mmap),
        transform: wl_output::Transform::Normal,
        logical_region: LogicalRegion::default(),
        physical_size: Size { width, height },
        color_converted,
        crop: None,
    }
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
fn frame_copy_convert_color_already_converted_is_idempotent() {
    let mut fc = make_frame_copy(wl_shm::Format::Argb8888, 4, 4, true);
    let result = fc.convert_color_inplace();
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), ColorType::Rgba8);
}

#[test]
fn frame_copy_convert_color_supported_format_succeeds() {
    let mut fc = make_frame_copy(wl_shm::Format::Argb8888, 4, 4, false);
    let result = fc.convert_color_inplace();
    assert!(result.is_ok());
    assert!(fc.color_converted);
}

#[test]
fn frame_copy_convert_color_unsupported_format_errors() {
    let stride = 4 * 4;
    let mmap = MmapOptions::new().len(stride * 4).map_anon().unwrap();
    let mut fc = FrameCopy {
        frame_format: FrameFormat {
            format: wl_shm::Format::Argb2101010, // unsupported
            size: Size {
                width: 4,
                height: 4,
            },
            stride: stride as u32,
        },
        frame_color_type: ColorType::Rgba8,
        frame_data: FrameData::Mmap(mmap),
        transform: wl_output::Transform::Normal,
        logical_region: LogicalRegion::default(),
        physical_size: Size {
            width: 4,
            height: 4,
        },
        color_converted: false,
        crop: None,
    };
    assert!(fc.convert_color_inplace().is_err());
}

#[test]
fn frame_copy_try_from_rgba8_produces_image() {
    use image::DynamicImage;
    let fc = make_frame_copy(wl_shm::Format::Xbgr8888, 2, 2, false);
    // color_converted=false but frame_color_type=Rgba8 and format is ConvertNone
    // TryFrom uses frame_color_type, not format
    let result = DynamicImage::try_from(&fc);
    assert!(result.is_ok());
    let img = result.unwrap();
    assert_eq!(img.width(), 2);
    assert_eq!(img.height(), 2);
}

#[test]
fn frame_copy_try_from_invalid_color_type_errors() {
    use image::DynamicImage;
    let stride = 4 * 4;
    let mmap = MmapOptions::new().len(stride * 4).map_anon().unwrap();
    let fc = FrameCopy {
        frame_format: FrameFormat {
            format: wl_shm::Format::Xbgr8888,
            size: Size {
                width: 4,
                height: 4,
            },
            stride: stride as u32,
        },
        frame_color_type: ColorType::L8, // unsupported
        frame_data: FrameData::Mmap(mmap),
        transform: wl_output::Transform::Normal,
        logical_region: LogicalRegion::default(),
        physical_size: Size {
            width: 4,
            height: 4,
        },
        color_converted: false,
        crop: None,
    };
    assert!(DynamicImage::try_from(&fc).is_err());
}

#[test]
fn frame_copy_get_image_succeeds_for_supported_format() {
    let mut fc = make_frame_copy(wl_shm::Format::Abgr8888, 4, 4, false);
    let result = fc.get_image();
    assert!(result.is_ok());
    let img = result.unwrap();
    assert_eq!(img.width(), 4);
    assert_eq!(img.height(), 4);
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

fn make_frame_copy_rgb8(width: u32, height: u32, transform: wl_output::Transform) -> FrameCopy {
    let stride = width * 3;
    let len = (stride * height) as usize;
    let mmap = MmapOptions::new().len(len).map_anon().unwrap();
    FrameCopy {
        frame_format: FrameFormat {
            format: wl_shm::Format::Bgr888,
            size: Size { width, height },
            stride,
        },
        frame_color_type: ColorType::Rgb8,
        frame_data: FrameData::Mmap(mmap),
        transform,
        logical_region: LogicalRegion::default(),
        physical_size: Size { width, height },
        color_converted: true,
        crop: None,
    }
}

fn make_frame_copy_with_transform(
    width: u32,
    height: u32,
    transform: wl_output::Transform,
) -> FrameCopy {
    let stride = width * 4;
    let len = (stride * height) as usize;
    let mmap = MmapOptions::new().len(len).map_anon().unwrap();
    FrameCopy {
        frame_format: FrameFormat {
            format: wl_shm::Format::Xbgr8888,
            size: Size { width, height },
            stride,
        },
        frame_color_type: ColorType::Rgba8,
        frame_data: FrameData::Mmap(mmap),
        transform,
        logical_region: LogicalRegion::default(),
        physical_size: Size { width, height },
        color_converted: true,
        crop: None,
    }
}

#[test]
fn frame_copy_try_from_rgb8_produces_image() {
    use image::DynamicImage;
    let fc = make_frame_copy_rgb8(3, 2, wl_output::Transform::Normal);
    let img = DynamicImage::try_from(&fc).expect("rgb8 image");
    assert_eq!(img.width(), 3);
    assert_eq!(img.height(), 2);
}

#[test]
fn pixel_position_and_image_shape_cover_all_transforms() {
    use image::DynamicImage;
    // Use a non-square image so width/height swaps are observable.
    let transforms = [
        (wl_output::Transform::Normal, (3, 2)),
        (wl_output::Transform::_90, (2, 3)),
        (wl_output::Transform::_180, (3, 2)),
        (wl_output::Transform::_270, (2, 3)),
        (wl_output::Transform::Flipped, (3, 2)),
        (wl_output::Transform::Flipped90, (2, 3)),
        (wl_output::Transform::Flipped180, (3, 2)),
        (wl_output::Transform::Flipped270, (2, 3)),
    ];
    for (transform, (expected_width, expected_height)) in transforms {
        let fc = make_frame_copy_with_transform(3, 2, transform);
        let img = DynamicImage::try_from(&fc)
            .unwrap_or_else(|_| panic!("failed for transform {transform:?}"));
        assert_eq!(img.width(), expected_width, "width for {transform:?}");
        assert_eq!(img.height(), expected_height, "height for {transform:?}");
    }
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

/// Where the old per-pixel loop put source pixel (u, v) of a w x h frame:
/// the reference for every transform.
fn reference_position(t: wl_output::Transform, u: u32, v: u32, w: u32, h: u32) -> (u32, u32) {
    use wl_output::Transform as T;
    match t {
        T::Normal => (u, v),
        T::_90 => (h - v - 1, u),
        T::_180 => (w - u - 1, h - v - 1),
        T::_270 => (v, w - u - 1),
        T::Flipped => (w - u - 1, v),
        T::Flipped90 => (v, u),
        T::Flipped180 => (u, h - v - 1),
        T::Flipped270 => (h - v - 1, w - u - 1),
        _ => unreachable!(),
    }
}

/// A frame whose pixels are all different, with `pad` unused bytes after
/// each row (a compositor may choose a stride larger than width * bpp).
fn numbered_frame(
    w: u32,
    h: u32,
    bpp: u32,
    pad: u32,
    transform: wl_output::Transform,
) -> FrameCopy {
    let stride = w * bpp + pad;
    let mut mmap = MmapOptions::new()
        .len((stride * h) as usize)
        .map_anon()
        .unwrap();
    for v in 0..h {
        for u in 0..w {
            let at = (v * stride + u * bpp) as usize;
            let id = v * w + u;
            mmap[at] = id as u8;
            mmap[at + 1] = (id >> 8) as u8;
            mmap[at + 2] = 7;
            if bpp == 4 {
                mmap[at + 3] = 255;
            }
        }
        for p in 0..pad {
            mmap[(v * stride + w * bpp + p) as usize] = 0xEE; // padding garbage
        }
    }
    FrameCopy {
        frame_format: FrameFormat {
            format: if bpp == 4 {
                wl_shm::Format::Xbgr8888
            } else {
                wl_shm::Format::Bgr888
            },
            size: Size {
                width: w,
                height: h,
            },
            stride,
        },
        frame_color_type: if bpp == 4 {
            ColorType::Rgba8
        } else {
            ColorType::Rgb8
        },
        frame_data: FrameData::Mmap(mmap),
        transform,
        logical_region: LogicalRegion::default(),
        physical_size: Size {
            width: w,
            height: h,
        },
        color_converted: true,
        crop: None,
    }
}

/// Every pixel lands where the per-pixel loop put it, for all transforms,
/// with and without row padding. With padding the loop read the padding
/// as pixels and ran past the image ("Image index (0, 1080) out of bounds
/// (1920, 1080)", waycrate/wayshot#458, then turned into an error).
#[test]
fn image_from_frame_honours_transform_and_stride() {
    use image::{DynamicImage, GenericImageView};
    use wl_output::Transform as T;
    let (w, h) = (5, 3);
    for bpp in [3, 4] {
        for pad in [0, 4, 9] {
            for t in [
                T::Normal,
                T::_90,
                T::_180,
                T::_270,
                T::Flipped,
                T::Flipped90,
                T::Flipped180,
                T::Flipped270,
            ] {
                let frame = numbered_frame(w, h, bpp, pad, t);
                let image = DynamicImage::try_from(&frame)
                    .unwrap_or_else(|e| panic!("bpp {bpp} pad {pad} {t:?}: {e}"));
                for v in 0..h {
                    for u in 0..w {
                        let (x, y) = reference_position(t, u, v, w, h);
                        let id = v * w + u;
                        let p = image.get_pixel(x, y).0;
                        assert_eq!(
                            (p[0], p[1], p[2]),
                            (id as u8, (id >> 8) as u8, 7),
                            "bpp {bpp} pad {pad} {t:?} at ({x}, {y})"
                        );
                    }
                }
            }
        }
    }
}

/// A crop (ext-image-copy returns whole outputs for regions) gives exactly
/// that part of the full image, for every transform, with row padding.
#[test]
fn image_from_frame_crop_matches_cropping_the_full_image() {
    use crate::region::{Position, Region};
    use image::DynamicImage;
    use wl_output::Transform as T;
    let crop = Region {
        position: Position { x: 1, y: 1 },
        size: Size {
            width: 2,
            height: 1,
        },
    };
    for bpp in [3, 4] {
        for t in [T::Normal, T::_90, T::_180, T::Flipped270] {
            let full = DynamicImage::try_from(&numbered_frame(5, 3, bpp, 4, t)).unwrap();
            let mut frame = numbered_frame(5, 3, bpp, 4, t);
            frame.crop = Some(crop);
            let cropped = DynamicImage::try_from(&frame).unwrap();
            let expected = full.crop_imm(1, 1, 2, 1);
            assert_eq!(cropped.as_bytes(), expected.as_bytes(), "bpp {bpp} {t:?}");
            assert_eq!((cropped.width(), cropped.height()), (2, 1));
        }
    }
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

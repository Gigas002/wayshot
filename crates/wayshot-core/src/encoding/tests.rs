use std::path::PathBuf;
use std::str::FromStr;

use image::{DynamicImage, Rgba, RgbaImage};

use super::{
    EncodingFormat, JxlSettings, PngCompressionType, PngFilterType, PngSettings, encode_image,
    without_opaque_alpha,
};
use image::codecs::png::{CompressionType, FilterType};

fn sample_image() -> DynamicImage {
    DynamicImage::ImageRgba8(RgbaImage::from_pixel(4, 4, Rgba([10, 20, 30, 255])))
}

#[test]
fn encoding_format_from_str_and_display() {
    assert_eq!(
        EncodingFormat::from_str("png").unwrap(),
        EncodingFormat::Png
    );
    assert!(EncodingFormat::from_str("bogus").is_err());

    let displayed = EncodingFormat::Png.to_string();
    assert_eq!(displayed, "png");
    assert_eq!(
        EncodingFormat::from_str(&displayed).unwrap(),
        EncodingFormat::Png
    );
}

#[test]
fn encoding_format_try_from_pathbuf() {
    assert!(EncodingFormat::try_from(&PathBuf::from("no_extension")).is_err());
    assert_eq!(
        EncodingFormat::try_from(&PathBuf::from("shot.png")).unwrap(),
        EncodingFormat::Png
    );
    assert!(EncodingFormat::try_from(&PathBuf::from("shot.txt")).is_err());
}

#[cfg(unix)]
#[test]
fn encoding_format_try_from_pathbuf_non_utf8_extension_errors() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let path = PathBuf::from(OsStr::from_bytes(b"shot.\xff\xff"));
    assert!(EncodingFormat::try_from(&path).is_err());
}

#[test]
fn encoding_format_into_image_format() {
    let fmt: image::ImageFormat = EncodingFormat::Png.into();
    assert_eq!(fmt, image::ImageFormat::Png);
}

#[cfg(feature = "jpeg")]
#[test]
fn encoding_format_jpeg_variants() {
    assert_eq!(
        EncodingFormat::from_str("jpg").unwrap(),
        EncodingFormat::Jpg
    );
    assert_eq!(
        EncodingFormat::from_str("jpeg").unwrap(),
        EncodingFormat::Jpg
    );
    assert_eq!(Into::<&str>::into(EncodingFormat::Jpg), "jpg");
}

#[cfg(feature = "webp")]
#[test]
fn encoding_format_webp_variant() {
    assert_eq!(
        EncodingFormat::from_str("webp").unwrap(),
        EncodingFormat::Webp
    );
    assert_eq!(Into::<&str>::into(EncodingFormat::Webp), "webp");
    assert_eq!(
        image::ImageFormat::from(EncodingFormat::Webp),
        image::ImageFormat::WebP
    );
}

#[cfg(feature = "qoi")]
#[test]
fn encoding_format_qoi_variant() {
    assert_eq!(
        EncodingFormat::from_str("qoi").unwrap(),
        EncodingFormat::Qoi
    );
    assert_eq!(Into::<&str>::into(EncodingFormat::Qoi), "qoi");
    assert_eq!(
        image::ImageFormat::from(EncodingFormat::Qoi),
        image::ImageFormat::Qoi
    );
}

#[cfg(feature = "pnm")]
#[test]
fn encoding_format_pnm_variant() {
    assert_eq!(
        EncodingFormat::from_str("ppm").unwrap(),
        EncodingFormat::Ppm
    );
    assert_eq!(Into::<&str>::into(EncodingFormat::Ppm), "ppm");
    assert_eq!(
        image::ImageFormat::from(EncodingFormat::Ppm),
        image::ImageFormat::Pnm
    );
}

#[cfg(feature = "avif")]
#[test]
fn encoding_format_avif_variant() {
    assert_eq!(
        EncodingFormat::from_str("avif").unwrap(),
        EncodingFormat::Avif
    );
    assert_eq!(Into::<&str>::into(EncodingFormat::Avif), "avif");
    assert_eq!(
        image::ImageFormat::from(EncodingFormat::Avif),
        image::ImageFormat::Avif
    );
}

#[cfg(any(feature = "jxl", feature = "jxl-libjxl"))]
#[test]
fn encoding_format_jxl_variant() {
    assert_eq!(
        EncodingFormat::from_str("jxl").unwrap(),
        EncodingFormat::Jxl
    );
    assert_eq!(Into::<&str>::into(EncodingFormat::Jxl), "jxl");
    assert_eq!(
        image::ImageFormat::from(EncodingFormat::Jxl),
        image::ImageFormat::Png
    );
}

#[test]
fn encode_image_png_round_trips() {
    let image = sample_image();
    let bytes = encode_image(
        &image,
        EncodingFormat::Png,
        &JxlSettings::default(),
        &PngSettings::default(),
    )
    .expect("png encoding should succeed");
    assert!(!bytes.is_empty());
    let decoded = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
        .expect("should decode back");
    assert_eq!(decoded.width(), 4);
    assert_eq!(decoded.height(), 4);
}

#[cfg(feature = "jpeg")]
#[test]
fn encode_image_jpeg_produces_bytes() {
    let image = sample_image();
    let bytes = encode_image(
        &image,
        EncodingFormat::Jpg,
        &JxlSettings::default(),
        &PngSettings::default(),
    )
    .expect("jpeg encoding should succeed");
    assert!(!bytes.is_empty());
}

#[cfg(any(feature = "jxl", feature = "jxl-libjxl"))]
#[test]
fn encode_image_jxl_lossless_and_lossy_produce_bytes() {
    let image = sample_image();
    let lossless_jxl = JxlSettings {
        lossless: true,
        ..JxlSettings::default()
    };
    let lossless = encode_image(
        &image,
        EncodingFormat::Jxl,
        &lossless_jxl,
        &PngSettings::default(),
    )
    .expect("lossless jxl encoding should succeed");
    assert_jxl(&lossless);

    let lossy_jxl = JxlSettings {
        lossless: false,
        ..JxlSettings::default()
    };
    let lossy = encode_image(
        &image,
        EncodingFormat::Jxl,
        &lossy_jxl,
        &PngSettings::default(),
    )
    .expect("lossy jxl encoding should succeed");
    assert_jxl(&lossy);
}

/// A JPEG XL codestream (`FF 0A`) or container (a `JXL ` signature box).
#[cfg(any(feature = "jxl", feature = "jxl-libjxl"))]
fn assert_jxl(bytes: &[u8]) {
    let codestream = bytes.starts_with(&[0xFF, 0x0A]);
    let container = bytes.get(4..8) == Some(b"JXL ");
    assert!(
        codestream || container,
        "not JPEG XL: {:02x?}",
        &bytes[..bytes.len().min(12)]
    );
}

#[cfg(feature = "jxl-libjxl")]
#[test]
fn libjxl_speed_follows_effort() {
    use jpegxl_rs::encode::EncoderSpeed;
    for (effort, speed) in [(1, 1), (5, 5), (7, 7), (10, 10)] {
        assert_eq!(super::libjxl_speed(effort) as i32, speed);
    }
    assert!(matches!(super::libjxl_speed(1), EncoderSpeed::Lightning));
    assert!(matches!(super::libjxl_speed(10), EncoderSpeed::Glacier));
}

#[test]
fn without_opaque_alpha_drops_only_a_constant_alpha() {
    let mut rgba = RgbaImage::from_fn(4, 3, |x, y| Rgba([x as u8 * 10, y as u8 * 20, 7, 255]));
    let opaque = DynamicImage::ImageRgba8(rgba.clone());
    let stripped = without_opaque_alpha(&opaque);
    assert!(matches!(*stripped, DynamicImage::ImageRgb8(_)));
    assert_eq!(stripped.to_rgba8(), rgba);

    rgba.put_pixel(3, 2, Rgba([0, 0, 0, 0]));
    let with_gap = DynamicImage::ImageRgba8(rgba);
    assert!(matches!(
        *without_opaque_alpha(&with_gap),
        DynamicImage::ImageRgba8(_)
    ));
}

#[cfg(feature = "pnm")]
#[test]
fn ppm_output_is_a_p6_pixmap() {
    let image = DynamicImage::ImageRgba8(RgbaImage::from_pixel(3, 2, Rgba([1, 2, 3, 255])));
    let bytes = encode_image(
        &image,
        EncodingFormat::Ppm,
        &JxlSettings::default(),
        &PngSettings::default(),
    )
    .unwrap();
    assert!(bytes.starts_with(b"P6"), "{:?}", &bytes[..12]);
    let decoded = image::load_from_memory(&bytes).unwrap();
    assert!(matches!(decoded, DynamicImage::ImageRgb8(_)));
    assert_eq!(decoded.to_rgba8(), image.to_rgba8());
}

#[test]
fn png_compression_names_and_levels_map_to_the_codec() {
    for (name, expected) in [
        ("default", CompressionType::Default),
        ("best", CompressionType::Best),
        ("fast", CompressionType::Fast),
        ("none", CompressionType::Uncompressed),
        ("uncompressed", CompressionType::Uncompressed),
    ] {
        let compression = PngCompressionType::from_name(name).expect(name);
        assert_eq!(CompressionType::from(compression), expected, "{name}");
    }
    assert_eq!(PngCompressionType::from_name("other"), None);
    assert_eq!(
        CompressionType::from(PngCompressionType::Level(5)),
        CompressionType::Level(5)
    );
    assert_eq!(
        CompressionType::from(PngCompressionType::Level(200)),
        CompressionType::Default
    );
    assert_eq!(
        CompressionType::from(PngSettings::default().compression),
        CompressionType::Level(3)
    );
}

#[test]
fn png_filter_names_map_to_the_codec() {
    for (name, expected) in [
        ("none", FilterType::NoFilter),
        ("sub", FilterType::Sub),
        ("up", FilterType::Up),
        ("avg", FilterType::Avg),
        ("paeth", FilterType::Paeth),
        ("adaptive", FilterType::Adaptive),
    ] {
        let filter = PngFilterType::from_name(name).expect(name);
        assert_eq!(FilterType::from(filter), expected, "{name}");
    }
    assert_eq!(PngFilterType::from_name("unknown"), None);
    assert_eq!(PngSettings::default().filter, PngFilterType::Adaptive);
}

#[test]
fn jpeg_xl_defaults_to_lossy_effort_3_at_distance_1() {
    assert_eq!(
        JxlSettings::default(),
        JxlSettings {
            lossless: false,
            distance: 1.0,
            effort: 3,
        }
    );
}

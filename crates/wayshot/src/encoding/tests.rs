use std::path::PathBuf;
use std::str::FromStr;

use image::{DynamicImage, Rgba, RgbaImage};

use super::{EncodingFormat, JxlSettings, PngSettings, encode_image, without_opaque_alpha};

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

#[cfg(feature = "jxl")]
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

#[cfg(feature = "jxl")]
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
    assert!(!lossless.is_empty());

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
    assert!(!lossy.is_empty());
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

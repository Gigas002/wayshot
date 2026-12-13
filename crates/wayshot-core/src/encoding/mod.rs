//! Image encoding formats and encoders (PNG, JPEG, PPM, QOI, WebP, AVIF, JXL).

use std::borrow::Cow;
use std::fmt::Display;
use std::io::Cursor;
use std::path::PathBuf;
use std::str::FromStr;

use image::{
    DynamicImage, RgbImage,
    codecs::png::{CompressionType, FilterType, PngEncoder},
};
#[cfg(all(feature = "jxl", not(feature = "jxl-libjxl")))]
use jxl_encoder::{LosslessConfig, LossyConfig, PixelLayout};
// With both JPEG XL backends on, `jxl-libjxl` (libjxl) is used and jxl-encoder is unused.
#[cfg(all(feature = "jxl", feature = "jxl-libjxl"))]
use jxl_encoder as _;
use serde::{Deserialize, Serialize};
use waycapture_core::strip_opaque_alpha;

/// Encoding an image failed; the codec's message.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("failed to encode image: {0}")]
pub struct EncodeError(pub String);

#[cfg(test)]
mod tests;

/// zlib level 3: 3.5-4.3x faster than "default" (image's balanced level,
/// zlib 6) on a photo, for files about 3 % larger; screens of text are
/// about as large too. Level 1 and "fast" are faster still, but make text
/// screenshots 30-130 % larger.
pub const DEFAULT_PNG_LEVEL: u8 = 3;

/// Resolved PNG encoder settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PngSettings {
    /// zlib compression level.
    pub compression: PngCompressionType,
    /// Row filter.
    pub filter: PngFilterType,
}

/// How hard PNG compresses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PngCompressionType {
    /// The codec's balanced level (zlib 6).
    Default,
    /// The codec's fastest level.
    Fast,
    /// The codec's smallest output.
    Best,
    /// No compression.
    Uncompressed,
    /// A zlib level, 0 to 9; anything above 9 is [`Self::Default`].
    Level(u8),
}

impl PngCompressionType {
    /// The compression a name means: `default`, `fast`, `best`, `none` or `uncompressed`.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "default" => Some(Self::Default),
            "fast" => Some(Self::Fast),
            "best" => Some(Self::Best),
            "none" | "uncompressed" => Some(Self::Uncompressed),
            _ => None,
        }
    }
}

impl From<PngCompressionType> for CompressionType {
    fn from(compression: PngCompressionType) -> Self {
        match compression {
            PngCompressionType::Default => Self::Default,
            PngCompressionType::Fast => Self::Fast,
            PngCompressionType::Best => Self::Best,
            PngCompressionType::Uncompressed => Self::Uncompressed,
            PngCompressionType::Level(level) if level <= 9 => Self::Level(level),
            PngCompressionType::Level(_) => Self::Default,
        }
    }
}

/// PNG's row filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PngFilterType {
    /// No filter.
    NoFilter,
    /// Difference to the left pixel.
    Sub,
    /// Difference to the pixel above.
    Up,
    /// Difference to the average of left and above.
    Avg,
    /// Paeth predictor.
    Paeth,
    /// The best filter for each row.
    Adaptive,
}

impl PngFilterType {
    /// The filter a name means: `none`, `sub`, `up`, `avg`, `paeth` or `adaptive`.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "none" => Some(Self::NoFilter),
            "sub" => Some(Self::Sub),
            "up" => Some(Self::Up),
            "avg" => Some(Self::Avg),
            "paeth" => Some(Self::Paeth),
            "adaptive" => Some(Self::Adaptive),
            _ => None,
        }
    }
}

impl From<PngFilterType> for FilterType {
    fn from(filter: PngFilterType) -> Self {
        match filter {
            PngFilterType::NoFilter => Self::NoFilter,
            PngFilterType::Sub => Self::Sub,
            PngFilterType::Up => Self::Up,
            PngFilterType::Avg => Self::Avg,
            PngFilterType::Paeth => Self::Paeth,
            PngFilterType::Adaptive => Self::Adaptive,
        }
    }
}

impl Default for PngSettings {
    fn default() -> Self {
        Self {
            compression: PngCompressionType::Level(DEFAULT_PNG_LEVEL),
            filter: PngFilterType::Adaptive,
        }
    }
}

/// Resolved JPEG-XL encoder settings.
#[derive(Clone, Debug, PartialEq)]
pub struct JxlSettings {
    /// Lossless (`distance` unused) or lossy.
    pub lossless: bool,
    /// Butteraugli distance of a lossy encoding: 0.0 (best) to 25.0.
    pub distance: f32,
    /// 1 (fastest) to 10 (smallest file); 3 by default.
    pub effort: u8,
}

impl Default for JxlSettings {
    fn default() -> Self {
        Self {
            lossless: false,
            distance: 1.0,
            effort: 3,
        }
    }
}

/// Supported image encoding formats.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EncodingFormat {
    /// JPG/JPEG encoder.
    #[cfg(feature = "jpeg")]
    Jpg,
    /// PNG encoder (default).
    #[default]
    Png,
    /// PPM encoder.
    #[cfg(feature = "pnm")]
    Ppm,
    /// QOI encoder.
    #[cfg(feature = "qoi")]
    Qoi,
    /// WebP encoder.
    #[cfg(feature = "webp")]
    Webp,
    /// AVIF encoder. Requires the `avif` Cargo feature.
    #[cfg(feature = "avif")]
    Avif,
    /// JPEG-XL encoder. Requires the `jxl` (jxl-encoder) or `jxl-libjxl` (libjxl) Cargo feature.
    #[cfg(any(feature = "jxl", feature = "jxl-libjxl"))]
    Jxl,
}

impl EncodingFormat {
    /// Every format this build encodes, by its name.
    pub const ALL: &'static [Self] = &[
        #[cfg(feature = "jpeg")]
        Self::Jpg,
        Self::Png,
        #[cfg(feature = "pnm")]
        Self::Ppm,
        #[cfg(feature = "qoi")]
        Self::Qoi,
        #[cfg(feature = "webp")]
        Self::Webp,
        #[cfg(feature = "avif")]
        Self::Avif,
        #[cfg(any(feature = "jxl", feature = "jxl-libjxl"))]
        Self::Jxl,
    ];

    /// The format's name, also its file extension.
    pub fn as_str(self) -> &'static str {
        self.into()
    }
}

impl From<EncodingFormat> for image::ImageFormat {
    fn from(format: EncodingFormat) -> Self {
        match format {
            #[cfg(feature = "jpeg")]
            EncodingFormat::Jpg => image::ImageFormat::Jpeg,
            EncodingFormat::Png => image::ImageFormat::Png,
            #[cfg(feature = "pnm")]
            EncodingFormat::Ppm => image::ImageFormat::Pnm,
            #[cfg(feature = "qoi")]
            EncodingFormat::Qoi => image::ImageFormat::Qoi,
            #[cfg(feature = "webp")]
            EncodingFormat::Webp => image::ImageFormat::WebP,
            #[cfg(feature = "avif")]
            EncodingFormat::Avif => image::ImageFormat::Avif,
            // JXL is handled via encode_image; this fallback should never be reached.
            #[cfg(any(feature = "jxl", feature = "jxl-libjxl"))]
            EncodingFormat::Jxl => image::ImageFormat::Png,
        }
    }
}

impl TryFrom<&PathBuf> for EncodingFormat {
    type Error = String;

    fn try_from(value: &PathBuf) -> Result<Self, Self::Error> {
        let ext = value.extension().ok_or_else(|| {
            format!(
                "no extension in {} to deduce encoding format",
                value.display()
            )
        })?;
        let ext_str = ext
            .to_str()
            .ok_or_else(|| format!("extension in {} is not valid unicode", value.display()))?;
        ext_str.parse()
    }
}

impl Display for EncodingFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", Into::<&str>::into(*self))
    }
}

impl From<EncodingFormat> for &str {
    fn from(format: EncodingFormat) -> Self {
        match format {
            #[cfg(feature = "jpeg")]
            EncodingFormat::Jpg => "jpg",
            EncodingFormat::Png => "png",
            #[cfg(feature = "pnm")]
            EncodingFormat::Ppm => "ppm",
            #[cfg(feature = "qoi")]
            EncodingFormat::Qoi => "qoi",
            #[cfg(feature = "webp")]
            EncodingFormat::Webp => "webp",
            #[cfg(feature = "avif")]
            EncodingFormat::Avif => "avif",
            #[cfg(any(feature = "jxl", feature = "jxl-libjxl"))]
            EncodingFormat::Jxl => "jxl",
        }
    }
}

impl FromStr for EncodingFormat {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            #[cfg(feature = "jpeg")]
            "jpg" | "jpeg" => Ok(Self::Jpg),
            "png" => Ok(Self::Png),
            #[cfg(feature = "pnm")]
            "ppm" => Ok(Self::Ppm),
            #[cfg(feature = "qoi")]
            "qoi" => Ok(Self::Qoi),
            #[cfg(feature = "webp")]
            "webp" => Ok(Self::Webp),
            #[cfg(feature = "avif")]
            "avif" => Ok(Self::Avif),
            #[cfg(any(feature = "jxl", feature = "jxl-libjxl"))]
            "jxl" => Ok(Self::Jxl),
            _ => Err(format!("unsupported extension '{s}'")),
        }
    }
}

/// Encode `image` to raw bytes using the given format and per-format settings.
///
/// This is the single encoding path used for file output and stdout.
pub fn encode_image(
    image: &DynamicImage,
    encoding: EncodingFormat,
    jxl: &JxlSettings,
    png: &PngSettings,
) -> Result<Vec<u8>, EncodeError> {
    #[cfg(not(any(feature = "jxl", feature = "jxl-libjxl")))]
    let _ = jxl;

    match encoding {
        #[cfg(any(feature = "jxl", feature = "jxl-libjxl"))]
        EncodingFormat::Jxl => encode_to_jxl_bytes(image, jxl.lossless, jxl.distance, jxl.effort),
        EncodingFormat::Png => {
            encode_to_png_bytes(image, png.compression.into(), png.filter.into())
        }
        #[cfg(feature = "pnm")]
        EncodingFormat::Ppm => encode_to_ppm_bytes(image),
        #[cfg(any(feature = "jpeg", feature = "qoi", feature = "webp", feature = "avif"))]
        _ => {
            let mut buf = Cursor::new(Vec::new());
            image
                .write_to(&mut buf, encoding.into())
                .map_err(|e| EncodeError(e.to_string()))?;
            Ok(buf.into_inner())
        }
    }
}

/// JPEG XL through jxl-encoder (`jxl`), used when `jxl-libjxl` (libjxl) is off.
#[cfg(all(feature = "jxl", not(feature = "jxl-libjxl")))]
fn encode_to_jxl_bytes(
    image: &DynamicImage,
    lossless: bool,
    distance: f32,
    effort: u8,
) -> Result<Vec<u8>, EncodeError> {
    let pixels_rgb8 = image.to_rgb8();
    let pixels = pixels_rgb8.as_raw();
    let w = image.width();
    let h = image.height();
    let encoded = if lossless {
        LosslessConfig::new()
            .with_effort(effort)
            .encode(pixels, w, h, PixelLayout::Rgb8)
    } else {
        LossyConfig::new(distance)
            .with_effort(effort)
            .encode(pixels, w, h, PixelLayout::Rgb8)
    };
    encoded.map_err(|e| EncodeError(e.to_string()))
}

/// The libjxl speed tier for an effort of 1 (fastest) to 10 (slowest).
#[cfg(feature = "jxl-libjxl")]
fn libjxl_speed(effort: u8) -> jpegxl_rs::encode::EncoderSpeed {
    use jpegxl_rs::encode::EncoderSpeed;
    match effort {
        0 | 1 => EncoderSpeed::Lightning,
        2 => EncoderSpeed::Thunder,
        3 => EncoderSpeed::Falcon,
        4 => EncoderSpeed::Cheetah,
        5 => EncoderSpeed::Hare,
        6 => EncoderSpeed::Wombat,
        7 => EncoderSpeed::Squirrel,
        8 => EncoderSpeed::Kitten,
        9 => EncoderSpeed::Tortoise,
        _ => EncoderSpeed::Glacier,
    }
}

/// JPEG XL through the system libjxl (`jxl-libjxl`), the default; used whenever it is on.
#[cfg(feature = "jxl-libjxl")]
fn encode_to_jxl_bytes(
    image: &DynamicImage,
    lossless: bool,
    distance: f32,
    effort: u8,
) -> Result<Vec<u8>, EncodeError> {
    let encode_error = |e: jpegxl_rs::EncodeError| EncodeError(e.to_string());
    let runner = jpegxl_rs::ThreadsRunner::new(None, None)
        .ok_or_else(|| EncodeError("libjxl could not start its threads".to_string()))?;
    let mut encoder = jpegxl_rs::encoder_builder()
        .lossless(lossless)
        .uses_original_profile(lossless)
        .speed(libjxl_speed(effort))
        .quality(distance)
        .parallel_runner(&runner)
        .build()
        .map_err(encode_error)?;
    let pixels = image.to_rgb8();
    encoder
        .encode::<u8>(pixels.as_raw(), image.width(), image.height())
        .map_err(encode_error)
}

/// A binary PPM (P6). `image` writes an RGBA image as PAM (P7), which most
/// PPM readers (PIL, many viewers) reject; PPM has no alpha, so it is
/// dropped (transparent gaps between outputs come out black).
#[cfg(feature = "pnm")]
fn encode_to_ppm_bytes(image: &DynamicImage) -> Result<Vec<u8>, EncodeError> {
    use image::codecs::pnm::{PnmEncoder, PnmSubtype, SampleEncoding};
    let mut buf = Vec::new();
    let encoder =
        PnmEncoder::new(&mut buf).with_subtype(PnmSubtype::Pixmap(SampleEncoding::Binary));
    let rgb = match image {
        DynamicImage::ImageRgb8(rgb) => Cow::Borrowed(rgb),
        _ => Cow::Owned(image.to_rgb8()),
    };
    rgb.write_with_encoder(encoder)
        .map_err(|e| EncodeError(e.to_string()))?;
    Ok(buf)
}

fn encode_to_png_bytes(
    image: &DynamicImage,
    compression: CompressionType,
    filter: FilterType,
) -> Result<Vec<u8>, EncodeError> {
    let mut buf = Cursor::new(Vec::new());
    let image = without_opaque_alpha(image);
    image
        .write_with_encoder(PngEncoder::new_with_quality(&mut buf, compression, filter))
        .map_err(|e| EncodeError(e.to_string()))?;
    Ok(buf.into_inner())
}

/// Screens are opaque, but captures are RGBA. When every pixel is opaque
/// the alpha channel carries nothing, and dropping it makes PNG encoding
/// about 30 % faster and the file 13 % smaller. A capture with transparent
/// parts (the gaps of a layout that isn't a rectangle) keeps it.
pub fn without_opaque_alpha(image: &DynamicImage) -> Cow<'_, DynamicImage> {
    match image {
        DynamicImage::ImageRgba8(rgba) => match strip_opaque_alpha(rgba.as_raw()) {
            Some(rgb_bytes) => {
                let rgb = RgbImage::from_raw(rgba.width(), rgba.height(), rgb_bytes)
                    .expect("strip_opaque_alpha preserves pixel count");
                Cow::Owned(DynamicImage::ImageRgb8(rgb))
            }
            None => Cow::Borrowed(image),
        },
        _ => Cow::Borrowed(image),
    }
}

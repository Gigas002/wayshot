//! wayshot's domain: encoding formats and their codecs, without IO.

pub mod encoding;

pub use encoding::{
    EncodeError, EncodingFormat, JxlSettings, PngCompressionType, PngFilterType, PngSettings,
    encode_image,
};

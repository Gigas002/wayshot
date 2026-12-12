//! wayshot's domain: encoding formats and their codecs, and file name formats, without IO.

pub mod encoding;
pub mod file_name;
pub mod port;

pub use encoding::{
    EncodeError, EncodingFormat, JxlSettings, PngCompressionType, PngFilterType, PngSettings,
    encode_image,
};
pub use file_name::{DEFAULT_FILE_NAME_FORMAT, FileNameError, file_name};
pub use port::{Backend, Target, Toplevel};

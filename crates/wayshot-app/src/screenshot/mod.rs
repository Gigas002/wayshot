//! The screenshot use case and its port.

use std::io::Write;

use wayshot_core::{Backend, EncodingFormat, JxlSettings, PngSettings, Target, encode_image};

use crate::Error;

#[cfg(test)]
mod tests;

/// A screenshot to take: what, and how to encode it.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    /// What to capture.
    pub target: Target,
    /// Whether the cursor is drawn in.
    pub cursor: bool,
    /// The format to encode in.
    pub encoding: EncodingFormat,
    /// PNG's settings, when `encoding` is PNG.
    pub png: PngSettings,
    /// JPEG XL's settings, when `encoding` is JPEG XL.
    pub jxl: JxlSettings,
}

/// Takes the screenshot `request` describes and encodes it.
pub fn screenshot<B>(backend: &mut B, request: &Request) -> Result<Vec<u8>, Error>
where
    B: Backend,
    Error: From<B::Error>,
{
    let image = backend.capture(&request.target, request.cursor)?;
    Ok(encode_image(
        &image,
        request.encoding,
        &request.jxl,
        &request.png,
    )?)
}

/// Takes the screenshot `request` describes and writes it, encoded, to `out`.
pub fn write_screenshot<B>(
    backend: &mut B,
    request: &Request,
    out: &mut impl Write,
) -> Result<(), Error>
where
    B: Backend,
    Error: From<B::Error>,
{
    let bytes = screenshot(backend, request)?;
    out.write_all(&bytes)
        .and_then(|()| out.flush())
        .map_err(Error::Write)
}

//! The screenshot use case and its port.

use std::io::Write;

use image::DynamicImage;
use waycapture_core::{LogicalRegion, OutputInfo};
use wayshot_core::{EncodingFormat, JxlSettings, PngSettings, encode_image};

use crate::Error;

#[cfg(test)]
mod tests;

/// What to capture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A region of the layout, across every output it touches.
    Region(LogicalRegion),
    /// The output with this name.
    Output(String),
    /// The open window with this identifier.
    Toplevel(String),
    /// Every output.
    All,
}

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

/// An open window that can be captured.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toplevel {
    /// Window title.
    pub title: String,
    /// Application ID.
    pub app_id: String,
    /// The compositor's identifier, what [`Target::Toplevel`] names.
    pub identifier: String,
}

/// The compositor, as the use case sees it.
pub trait Backend {
    /// The outputs, in the compositor's order.
    fn outputs(&self) -> Vec<OutputInfo>;
    /// The open windows.
    fn toplevels(&self) -> Vec<Toplevel>;
    /// `target` as one image.
    fn capture(&mut self, target: &Target, cursor: bool) -> Result<DynamicImage, Error>;
}

/// Takes the screenshot `request` describes and encodes it.
pub fn screenshot(backend: &mut impl Backend, request: &Request) -> Result<Vec<u8>, Error> {
    let image = backend.capture(&request.target, request.cursor)?;
    Ok(encode_image(
        &image,
        request.encoding,
        &request.jxl,
        &request.png,
    )?)
}

/// Takes the screenshot `request` describes and writes it, encoded, to `out`.
pub fn write_screenshot(
    backend: &mut impl Backend,
    request: &Request,
    out: &mut impl Write,
) -> Result<(), Error> {
    let bytes = screenshot(backend, request)?;
    out.write_all(&bytes)
        .and_then(|()| out.flush())
        .map_err(Error::Write)
}

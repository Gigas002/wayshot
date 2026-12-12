//! KWin's ScreenShot2 client: one call per screenshot, the image read from a pipe KWin
//! writes it to while (or after) it answers.

use std::collections::HashMap;
use std::io::Read;
use std::os::fd::OwnedFd;

use waycapture_core::{Frame, LogicalRegion, PixelFormat, Region, Size, Transform};
use zbus::blocking::Connection;
use zbus::zvariant::{Fd, OwnedValue, Value};

use crate::Error;
use crate::format::pixel_format;

#[cfg(test)]
mod tests;

const DESTINATION: &str = "org.kde.KWin";
const PATH: &str = "/org/kde/KWin/ScreenShot2";
const INTERFACE: &str = "org.kde.KWin.ScreenShot2";

/// What to take a screenshot of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The output with this name (`DP-1`).
    Screen(String),
    /// A part of the layout, in logical pixels.
    Area(Region),
    /// The focused window.
    ActiveWindow,
    /// The window with this handle (KWin's internal id).
    Window(String),
    /// Every output, as one image.
    Workspace,
}

/// A screenshot as KWin sent it: rows of `stride` bytes in `format`.
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    /// The pixel format.
    pub format: PixelFormat,
    /// The size in pixels.
    pub size: Size,
    /// Bytes a row.
    pub stride: usize,
    /// Pixels a logical pixel (the highest scale of the outputs shown).
    pub scale: f64,
    /// The pixels.
    pub data: Vec<u8>,
}

impl Shot {
    /// The shot as a frame of `logical_region` (upright: KWin turns outputs itself).
    pub fn into_frame(self, logical_region: LogicalRegion) -> Frame<Vec<u8>> {
        Frame {
            format: self.format,
            size: self.size,
            stride: self.stride,
            transform: Transform::Normal,
            logical_region,
            crop: None,
            data: self.data,
        }
    }
}

/// A connection to KWin's ScreenShot2.
#[derive(Debug, Clone)]
pub struct KWin {
    conn: Connection,
}

/// The reply's `key` as a `T`.
fn value<T: TryFrom<OwnedValue>>(
    reply: &HashMap<String, OwnedValue>,
    key: &'static str,
) -> Result<T, Error> {
    reply
        .get(key)
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| T::try_from(v).ok())
        .ok_or(Error::Reply(key))
}

/// The shot a reply describes, over the bytes read from the pipe.
pub(crate) fn shot(reply: &HashMap<String, OwnedValue>, data: Vec<u8>) -> Result<Shot, Error> {
    let kind: String = value(reply, "type")?;
    if kind != "raw" {
        return Err(Error::Reply("raw image type"));
    }
    let width: u32 = value(reply, "width")?;
    let height: u32 = value(reply, "height")?;
    let stride: u32 = value(reply, "stride")?;
    let format = pixel_format(value(reply, "format")?)?;
    let scale: f64 = value(reply, "scale").unwrap_or(1.0);
    let expected = stride as usize * height as usize;
    if data.len() < expected || (stride as usize) < width as usize * 4 {
        return Err(Error::Short {
            got: data.len(),
            expected,
        });
    }
    Ok(Shot {
        format,
        size: Size { width, height },
        stride: stride as usize,
        scale,
        data,
    })
}

/// Calls `method` with `body` on `conn`: the reply's values.
macro_rules! call {
    ($conn:expr, $method:literal, $body:expr $(,)?) => {
        $conn
            .call_method(Some(DESTINATION), PATH, Some(INTERFACE), $method, $body)
            .and_then(|reply| reply.body().deserialize::<HashMap<String, OwnedValue>>())
            .map_err(|e| e.to_string())
    };
}

impl KWin {
    /// KWin on the session bus.
    ///
    /// # Errors
    ///
    /// [`Error::Bus`] without a session bus.
    pub fn connect() -> Result<Self, Error> {
        Connection::session()
            .map(Self::with_connection)
            .map_err(|e| Error::Bus(e.to_string()))
    }

    /// KWin on the bus `conn` is connected to.
    pub fn with_connection(conn: Connection) -> Self {
        Self { conn }
    }

    /// A screenshot of `target`, with the cursor when `cursor`, at the outputs' own
    /// resolution.
    ///
    /// # Errors
    ///
    /// [`Error::Call`] when KWin refuses or doesn't run; [`Error::Reply`],
    /// [`Error::Format`] or [`Error::Short`] when what it sent can't be read;
    /// [`Error::Pipe`].
    pub fn capture(&self, target: &Target, cursor: bool) -> Result<Shot, Error> {
        let (mut read, write) = std::io::pipe().map_err(|e| Error::Pipe(e.to_string()))?;
        // Read while KWin writes: a big image doesn't fit the pipe.
        let reader = std::thread::spawn(move || {
            let mut data = Vec::new();
            read.read_to_end(&mut data).map(|_| data)
        });
        let write: OwnedFd = write.into();
        let mut options: HashMap<&str, Value<'_>> = HashMap::new();
        options.insert("include-cursor", Value::from(cursor));
        options.insert("native-resolution", Value::from(true));
        let pipe = Fd::from(&write);
        let (method, reply) = match target {
            Target::Screen(name) => (
                "CaptureScreen",
                call!(self.conn, "CaptureScreen", &(name, &options, pipe)),
            ),
            Target::Area(region) => (
                "CaptureArea",
                call!(
                    self.conn,
                    "CaptureArea",
                    &(
                        region.position.x,
                        region.position.y,
                        region.size.width,
                        region.size.height,
                        &options,
                        pipe,
                    ),
                ),
            ),
            Target::ActiveWindow => (
                "CaptureActiveWindow",
                call!(self.conn, "CaptureActiveWindow", &(&options, pipe)),
            ),
            Target::Window(handle) => (
                "CaptureWindow",
                call!(self.conn, "CaptureWindow", &(handle, &options, pipe)),
            ),
            Target::Workspace => (
                "CaptureWorkspace",
                call!(self.conn, "CaptureWorkspace", &(&options, pipe)),
            ),
        };
        // KWin has its own copy of the pipe: ours goes, so the reader sees its end.
        drop(write);
        let data = reader
            .join()
            .map_err(|_| Error::Pipe("the reader panicked".to_string()))?
            .map_err(|e| Error::Pipe(e.to_string()));
        let reply = reply.map_err(|error| Error::Call { method, error })?;
        shot(&reply, data?)
    }
}

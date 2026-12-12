//! What goes wrong asking KWin for a screenshot.

/// A screenshot KWin didn't give.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The session bus couldn't be reached.
    #[error("cannot reach the D-Bus session bus: {0}")]
    Bus(String),
    /// KWin answered with an error, or doesn't run (`org.kde.KWin` not on the bus).
    #[error("KWin's ScreenShot2 {method} failed: {error}")]
    Call {
        /// The method.
        method: &'static str,
        /// The D-Bus error.
        error: String,
    },
    /// KWin's reply lacks a value or has it of another type.
    #[error("KWin's reply has no {0}")]
    Reply(&'static str),
    /// An image format KWin sent that isn't read (a `QImage::Format`).
    #[error("KWin sent an image in QImage format {0}, which isn't read")]
    Format(u32),
    /// The pipe broke before the whole image came.
    #[error("the image from KWin is {got} bytes, {expected} expected")]
    Short {
        /// Bytes read.
        got: usize,
        /// Bytes the reply's size and stride make.
        expected: usize,
    },
    /// The pipe couldn't be made or read.
    #[error("the pipe from KWin: {0}")]
    Pipe(String),
}

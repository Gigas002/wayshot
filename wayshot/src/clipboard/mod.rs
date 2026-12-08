//! Wayland clipboard integration via `wl-clipboard-rs`.

use std::os::fd::AsRawFd;

use wl_clipboard_rs::copy::{MimeType, Options, Source};

use crate::encoding::EncodingFormat;
use crate::error::AppError;

#[cfg(test)]
mod tests;

/// Determines the explicit MIME type for `encoding`.
///
/// `wl-clipboard-rs`'s `MimeType::Autodetect` only handles JPEG and PNG reliably;
/// explicit MIME types ensure WebP, AVIF, JXL, QOI, and PPM are advertised accurately.
pub(crate) fn mime_type_for_encoding(encoding: EncodingFormat) -> MimeType {
    let mime_str = match encoding {
        #[cfg(feature = "jpeg")]
        EncodingFormat::Jpg => "image/jpeg",
        EncodingFormat::Png => "image/png",
        #[cfg(feature = "pnm")]
        EncodingFormat::Ppm => "image/x-portable-pixmap",
        #[cfg(feature = "qoi")]
        EncodingFormat::Qoi => "image/qoi",
        #[cfg(feature = "webp")]
        EncodingFormat::Webp => "image/webp",
        #[cfg(feature = "avif")]
        EncodingFormat::Avif => "image/avif",
        #[cfg(feature = "jxl")]
        EncodingFormat::Jxl => "image/jxl",
    };
    MimeType::Specific(mime_str.to_string())
}

/// Copies `data` to the Wayland clipboard, forking a background child process so the
/// clipboard offer persists after `wayshot` exits.
pub(crate) fn copy_to_clipboard(data: Vec<u8>, encoding: EncodingFormat) -> Result<(), AppError> {
    let mime = mime_type_for_encoding(encoding);
    let mut opts = Options::new();
    #[allow(unsafe_code)]
    // SAFETY: `wayshot` is single-threaded at this point (all scoped capture threads in
    // `libwayshot` have already joined), so `fork()` cannot inherit locked allocator/stdio
    // mutexes from sibling threads. The child immediately redirects stdio and runs `opts.copy`
    // before exiting.
    let pid = unsafe { libc::fork() };
    match pid {
        -1 => {
            let e = std::io::Error::last_os_error();
            tracing::warn!(
                "Fork failed ({e}): image will only be available on the clipboard \
                 until wayshot exits. Use a clipboard manager to persist it."
            );
            opts.copy(Source::Bytes(data.into()), mime)
                .map_err(|e| AppError::Clipboard(e.to_string()))?;
        }
        0 => {
            if let Ok(devnull) = std::fs::File::open("/dev/null") {
                let fd = devnull.as_raw_fd();
                #[allow(unsafe_code)]
                // SAFETY: `fd` is a valid open file descriptor to `/dev/null`; redirecting
                // standard descriptors in the forked child releases any caller pipes.
                unsafe {
                    libc::dup2(fd, libc::STDIN_FILENO);
                    libc::dup2(fd, libc::STDOUT_FILENO);
                    libc::dup2(fd, libc::STDERR_FILENO);
                }
            }
            opts.foreground(true);
            let result = opts.copy(Source::Bytes(data.into()), mime);
            std::process::exit(if result.is_ok() { 0 } else { 1 });
        }
        _ => {}
    }
    Ok(())
}

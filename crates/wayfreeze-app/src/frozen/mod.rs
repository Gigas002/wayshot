//! The frozen screen, and running a command over it.

use std::ffi::OsStr;
use std::process::{Command, ExitStatus};

use waycapture_wayland::{CapturedBuffer, Output, WayshotConnection};
use wayfreeze_wayland::{Freeze, freeze};

use crate::Error;

/// Every output frozen on its own capture. Dropping it unfreezes.
#[derive(Debug)]
pub struct Frozen {
    // Fields drop in order: the overlays go before the buffers they show.
    freeze: Freeze,
    held: Held,
}

/// What the overlays show, kept until they are gone.
#[derive(Debug)]
enum Held {
    /// Captured buffers, before the connection they live on (held, never read; boxed: the
    /// larger by far).
    Buffers {
        buffers: Vec<(Output, CapturedBuffer)>,
        _conn: Box<WayshotConnection>,
    },
    /// KWin's images, uploaded: the `Freeze` holds them; how many outputs.
    #[cfg(feature = "kwin")]
    Images(usize),
}

/// `output` in a buffer: a dmabuf when the connection has a device and the compositor
/// offers a dmabuf format, else shm.
fn capture(conn: &WayshotConnection, output: &Output) -> Result<CapturedBuffer, Error> {
    #[cfg(feature = "dmabuf")]
    match conn.capture_output_buffer_dmabuf(output, false) {
        Ok(buffer) => return Ok(buffer),
        Err(
            waycapture_wayland::Error::NoDMAStateError
            | waycapture_wayland::Error::NoSupportedBufferFormat,
        ) => {}
        Err(e) => return Err(e.into()),
    }
    Ok(conn.capture_output_buffer_shm(output, false)?)
}

impl Frozen {
    /// Connects to the compositor of `WAYLAND_DISPLAY` and freezes every output; with
    /// `kwin`, through KWin's ScreenShot2 when the compositor lacks ext-image-copy-capture.
    ///
    /// # Errors
    ///
    /// The Wayland error when neither capture works.
    pub fn connect() -> Result<Self, Error> {
        match WayshotConnection::new() {
            Ok(conn) => Self::freeze(conn),
            #[cfg(feature = "kwin")]
            Err(waycapture_wayland::Error::ProtocolNotFound(name)) => {
                match waycapture_kwin::KWin::connect() {
                    Ok(kwin) => Self::freeze_kwin(&kwin),
                    Err(_) => Err(waycapture_wayland::Error::ProtocolNotFound(name).into()),
                }
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Freezes every output of the compositor of `WAYLAND_DISPLAY` on `kwin`'s screenshot
    /// of it, uploaded into shared memory.
    ///
    /// # Errors
    ///
    /// When the compositor or KWin can't be reached, or KWin sends no image.
    #[cfg(feature = "kwin")]
    pub fn freeze_kwin(kwin: &waycapture_kwin::KWin) -> Result<Self, Error> {
        let conn = waycapture_wayland::connect(None).map_err(waycapture_wayland::Error::from)?;
        let outputs = waycapture_wayland::list_outputs(&conn)?;
        let shots = outputs
            .iter()
            .map(|output| {
                kwin.capture(
                    &waycapture_kwin::Target::Screen(output.info.name.clone()),
                    false,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        let images: Vec<_> = outputs
            .into_iter()
            .zip(&shots)
            .map(|(output, shot)| {
                (
                    output,
                    waycapture_wayland::shm::Image {
                        format: shot.format,
                        width: shot.size.width,
                        height: shot.size.height,
                        stride: shot.stride,
                        data: &shot.data,
                    },
                )
            })
            .collect();
        let freeze = wayfreeze_wayland::freeze_images(&conn, &images)?;
        Ok(Self {
            freeze,
            held: Held::Images(images.len()),
        })
    }

    /// Freezes every output of `conn`'s compositor with its own capture, without the cursor.
    pub fn freeze(
        #[cfg_attr(not(feature = "dmabuf"), allow(unused_mut))] mut conn: WayshotConnection,
    ) -> Result<Self, Error> {
        #[cfg(feature = "dmabuf")]
        conn.use_compositor_dmabuf()?;
        let buffers = conn
            .get_all_outputs()
            .iter()
            .map(|output| Ok((output.clone(), capture(&conn, output)?)))
            .collect::<Result<Vec<_>, Error>>()?;
        let freeze = freeze(&conn, &buffers)?;
        Ok(Self {
            freeze,
            held: Held::Buffers {
                buffers,
                _conn: Box::new(conn),
            },
        })
    }

    /// How many outputs are frozen, and how many of them on GPU buffers.
    pub fn outputs(&self) -> (usize, usize) {
        match &self.held {
            Held::Buffers { buffers, .. } => (
                buffers.len(),
                buffers
                    .iter()
                    .filter(|(_, buffer)| buffer.is_dmabuf())
                    .count(),
            ),
            #[cfg(feature = "kwin")]
            Held::Images(count) => (*count, 0),
        }
    }

    /// Takes the overlays away and waits until the compositor has.
    pub fn unfreeze(self) -> Result<(), Error> {
        let Self { freeze, held } = self;
        freeze.unfreeze()?;
        drop(held);
        Ok(())
    }
}

/// Freezes the screen, runs `program` with `args` (stdin, stdout and stderr inherited), and
/// unfreezes once it exits; its exit status.
pub fn run_frozen(
    program: &OsStr,
    args: impl IntoIterator<Item = impl AsRef<OsStr>>,
) -> Result<ExitStatus, Error> {
    let frozen = Frozen::connect()?;
    let status = Command::new(program).args(args).status();
    frozen.unfreeze()?;
    status.map_err(|source| Error::Spawn {
        command: program.to_os_string(),
        source,
    })
}

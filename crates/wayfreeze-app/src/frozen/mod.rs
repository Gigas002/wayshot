//! The frozen screen, and running a command over it.

use std::ffi::OsStr;
use std::process::{Command, ExitStatus};

use waycapture_wayland::{CapturedBuffer, Output, WayshotConnection};
use wayfreeze_wayland::{Freeze, freeze};

use crate::Error;

/// Every output frozen on its own capture. Dropping it unfreezes.
#[derive(Debug)]
pub struct Frozen {
    // Fields drop in order: the overlays go before the buffers they show, and those
    // before the connection they live on.
    freeze: Freeze,
    buffers: Vec<(Output, CapturedBuffer)>,
    conn: WayshotConnection,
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
    /// Connects to the compositor of `WAYLAND_DISPLAY` and freezes every output.
    pub fn connect() -> Result<Self, Error> {
        Self::freeze(WayshotConnection::new()?)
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
            buffers,
            conn,
        })
    }

    /// How many outputs are frozen, and how many of them on GPU buffers.
    pub fn outputs(&self) -> (usize, usize) {
        let dmabuf = self
            .buffers
            .iter()
            .filter(|(_, buffer)| buffer.is_dmabuf())
            .count();
        (self.buffers.len(), dmabuf)
    }

    /// Takes the overlays away and waits until the compositor has.
    pub fn unfreeze(self) -> Result<(), Error> {
        let Self {
            freeze,
            buffers,
            conn,
        } = self;
        freeze.unfreeze()?;
        drop(buffers);
        drop(conn);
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
